//! Native Linux `/dev/hidraw*` USB & Bluetooth HID transport (zero external crates).
//!
//! Scans `/sys/class/hidraw/hidraw*` for GamePads, Joysticks, and Vendor Config (`0xFFF0`)
//! devices, assigning each attached physical controller its unique `/dev/hidrawN` path.

#![cfg(target_os = "linux")]

use crate::driver::{ConnectionBus, ControllerCapabilities, ControllerMode};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

fn scan_descriptor_usages(desc: &[u8]) -> (Vec<u16>, bool) {
    let mut pages = Vec::new();
    let mut is_gamepad = false;
    let mut cur_page = 0u16;
    let mut i = 0;
    while i < desc.len() {
        let b = desc[i];
        if b == 0xFE {
            if i + 1 >= desc.len() {
                break;
            }
            i += 3 + desc[i + 1] as usize;
            continue;
        }
        let size = match b & 0x03 {
            3 => 4,
            s => s as usize,
        };
        let tag = b & 0xFC;
        if i + 1 + size > desc.len() {
            break;
        }
        let val = match size {
            1 => u32::from(desc[i + 1]),
            2 => u32::from(u16::from_le_bytes([desc[i + 1], desc[i + 2]])),
            4 => u32::from_le_bytes([desc[i + 1], desc[i + 2], desc[i + 3], desc[i + 4]]),
            _ => 0,
        };
        if tag == 0x04 {
            cur_page = val as u16;
            if !pages.contains(&cur_page) {
                pages.push(cur_page);
            }
        } else if tag == 0x08 && cur_page == 0x0001 && matches!(val, 0x04 | 0x05 | 0x08) {
            is_gamepad = true;
        }
        i += 1 + size;
    }
    (pages, is_gamepad)
}

pub fn list_hidraw_devices() -> Vec<DiscoveredDevice> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("hidraw") {
            continue;
        }
        let dev_dir = entry.path().join("device");
        let Ok(uevent) = fs::read_to_string(dev_dir.join("uevent")) else {
            continue;
        };
        let mut bus_type = 0u16;
        let mut vid = 0u16;
        let mut pid = 0u16;
        let mut product = String::new();
        let mut serial = String::new();
        for line in uevent.lines() {
            if let Some(v) = line.strip_prefix("HID_ID=") {
                let parts: Vec<&str> = v.split(':').collect();
                if parts.len() == 3 {
                    bus_type = u16::from_str_radix(parts[0], 16).unwrap_or(0);
                    vid = u16::from_str_radix(parts[1], 16).unwrap_or(0);
                    pid = u16::from_str_radix(parts[2], 16).unwrap_or(0);
                }
            } else if let Some(v) = line.strip_prefix("HID_NAME=") {
                product = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("HID_UNIQ=") {
                serial = v.trim().to_string();
            }
        }

        let rdesc = fs::read(dev_dir.join("report_descriptor")).unwrap_or_default();
        let (usage_pages, is_gamepad) = scan_descriptor_usages(&rdesc);
        let has_fff0 = usage_pages.contains(&0xFFF0);
        if !is_gamepad && !has_fff0 && vid != 0x3537 && vid != 0x054C && vid != 0x2DC8 {
            continue;
        }

        let is_bt = bus_type == 0x0005;
        let bus = if is_bt {
            ConnectionBus::Bluetooth
        } else if vid == 0x3537 && matches!(pid, 0x100B | 0x102A | 0x0575) {
            ConnectionBus::Dongle24G
        } else {
            ConnectionBus::UsbHid
        };
        let mode = match (vid, pid) {
            (0x054C, 0x09CC) | (0x054C, 0x05C4) => ControllerMode::DualShock4,
            (0x054C, 0x0CE6) | (0x054C, 0x0DF2) => ControllerMode::DualSense,
            (0x057E, 0x2009) => ControllerMode::SwitchPro,
            (0x3537, 0x1053) | (0x3537, 0x101D) | (0x3537, 0x100B) | (0x3537, 0x102A) => {
                ControllerMode::XInput
            }
            _ => ControllerMode::DirectInput,
        };
        let dev_path = format!("/dev/{name}");
        let bus_label = if is_bt { "Bluetooth" } else { "USB" };
        let desc = if product.is_empty() {
            format!("{vid:04X}:{pid:04X} ({bus_label})")
        } else {
            format!("{product} ({bus_label})")
        };

        out.push(DiscoveredDevice {
            id: format!("linux-{name}"),
            transport_path: dev_path,
            vid,
            pid,
            bcd_device: 0,
            product,
            serial,
            description: desc,
            is_uboot: false,
            is_idle_dongle: vid == 0x3537 && pid == 0x0575,
            hid_interfaces: Vec::new(),
            bus,
            mode,
            usage_pages,
            location_id: 0,
            driver_id: None,
            vendor_name: None,
            configurable: true,
            capabilities: Some(ControllerCapabilities::default()),
        });
    }
    out
}

pub struct LinuxHidrawTransport {
    info: DiscoveredDevice,
    file: Mutex<File>,
    report_filter: Option<Vec<u8>>,
}

impl LinuxHidrawTransport {
    pub fn open(device: &DiscoveredDevice, report_filter: Option<&[u8]>) -> Result<Self, TransportError> {
        let path = Path::new(&device.transport_path);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
            .map_err(|e| {
                TransportError::Interface(format!(
                    "open {} failed (check udev permissions): {e}",
                    path.display()
                ))
            })?;
        Ok(Self {
            info: device.clone(),
            file: Mutex::new(file),
            report_filter: report_filter.map(|s| s.to_vec()),
        })
    }
}

impl HidTransport for LinuxHidrawTransport {
    fn info(&self) -> &DiscoveredDevice {
        &self.info
    }

    fn write(&self, data: &[u8]) -> Result<usize, TransportError> {
        let mut f = self.file.lock().unwrap();
        f.write(data)
            .map_err(|e| TransportError::Disconnected(format!("hidraw write: {e}")))
    }

    fn read_timeout(&self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err(TransportError::Timeout);
            }
            let f = self.file.lock().unwrap();
            let mut pfd = libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let ms = remaining.as_millis().min(i32::MAX as u128) as libc::c_int;
            let rc = unsafe { libc::poll(&mut pfd, 1, ms) };
            if rc == 0 {
                return Err(TransportError::Timeout);
            }
            if rc < 0 {
                return Err(TransportError::Disconnected("hidraw poll failed".into()));
            }
            if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0 {
                return Err(TransportError::Disconnected("hidraw device removed".into()));
            }
            let mut buf = vec![0u8; 256];
            let mut f_ref = &*f;
            match f_ref.read(&mut buf) {
                Ok(n) if n > 0 => {
                    buf.truncate(n);
                    if let Some(filter) = &self.report_filter
                        && !filter.contains(&buf[0])
                    {
                        continue;
                    }
                    return Ok(buf);
                }
                Ok(_) => return Err(TransportError::Disconnected("hidraw EOF".into())),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) => return Err(TransportError::Disconnected(format!("hidraw read: {e}"))),
            }
        }
    }
}
