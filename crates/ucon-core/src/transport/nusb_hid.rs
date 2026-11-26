//! Direct USB interrupt HID transport powered by `nusb` (cross-platform: macOS, Linux, Windows).
//!
//! Primarily used for direct USB vendor configuration interfaces such as the
//! GameSir Cyclone 2 wired XInput (`3537:1053`) and 2.4 GHz dongle (`3537:100B`),
//! addressed uniquely by USB bus number + device address so multiple identical
//! controllers can be opened simultaneously.

use crate::constants::{
    CYCLONE2_CONFIG_PIDS, GAMESIR_VID, JIELI_BR23_UBOOT_PID, JIELI_UBOOT_VID, PACKET_SIZE,
    PID_DONGLE_CONNECTED, PID_DONGLE_IDLE, PID_WIRELESS_ALT, pid_description,
};
use crate::driver::{ConnectionBus, ControllerCapabilities, ControllerMode};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError};
use futures_lite::future;
use nusb::transfer::{Direction, EndpointType, Queue, RequestBuffer};
use std::sync::Mutex;
use std::time::Duration;

fn nusb_device_id(info: &nusb::DeviceInfo) -> String {
    format!(
        "usb-{}-{}-{:04x}:{:04x}",
        info.bus_number(),
        info.device_address(),
        info.vendor_id(),
        info.product_id()
    )
}

/// Enumerate USB devices relevant to registered controller drivers via `nusb`.
pub fn list_nusb_devices() -> Result<Vec<DiscoveredDevice>, TransportError> {
    let iter = nusb::list_devices().map_err(|e| TransportError::Usb(e.to_string()))?;
    let mut out = Vec::new();
    for info in iter {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let is_gamesir = vid == GAMESIR_VID;
        let is_uboot = vid == JIELI_UBOOT_VID && pid == JIELI_BR23_UBOOT_PID;
        let is_sony = vid == 0x054C && matches!(pid, 0x09CC | 0x05C4 | 0x0CE6 | 0x0DF2);
        let is_switch_pro = vid == 0x057E && pid == 0x2009;
        let is_8bitdo = vid == 0x2DC8;
        let is_xbox = vid == 0x045E && matches!(pid, 0x028E | 0x02D1 | 0x02DD | 0x02EA | 0x0B12);
        if !is_gamesir && !is_uboot && !is_sony && !is_switch_pro && !is_8bitdo && !is_xbox {
            continue;
        }
        let hid_interfaces = info
            .interfaces()
            .filter(|i| i.class() == 0x03)
            .map(|i| i.interface_number())
            .collect::<Vec<_>>();

        let mfg = info.manufacturer_string().unwrap_or("");
        let is_gs_mfg = mfg.contains("Chicken Run") || mfg.to_ascii_lowercase().contains("gamesir");

        let (bus, mode, description, configurable) = if is_uboot {
            (
                ConnectionBus::Bootloader,
                ControllerMode::Bootloader,
                "BR23 Bootloader (4c4a:2342)".to_string(),
                false,
            )
        } else if is_gamesir {
            let bus = if matches!(pid, PID_DONGLE_CONNECTED | PID_WIRELESS_ALT | PID_DONGLE_IDLE) {
                ConnectionBus::Dongle24G
            } else {
                ConnectionBus::UsbDirect
            };
            let mode = if CYCLONE2_CONFIG_PIDS.contains(&pid) {
                ControllerMode::XInput
            } else if pid == PID_DONGLE_IDLE {
                ControllerMode::Unknown
            } else {
                ControllerMode::DirectInput
            };
            (
                bus,
                mode,
                pid_description(pid).to_string(),
                CYCLONE2_CONFIG_PIDS.contains(&pid),
            )
        } else if is_sony {
            if matches!(pid, 0x0CE6 | 0x0DF2) {
                (
                    ConnectionBus::UsbHid,
                    ControllerMode::DualSense,
                    "DualSense (USB)".to_string(),
                    true,
                )
            } else {
                (
                    ConnectionBus::UsbHid,
                    ControllerMode::DualShock4,
                    if is_gs_mfg {
                        "Cyclone 2 (USB · DS4)".to_string()
                    } else {
                        "DualShock 4 (USB)".to_string()
                    },
                    true,
                )
            }
        } else if is_switch_pro {
            (
                ConnectionBus::UsbHid,
                ControllerMode::SwitchPro,
                "Switch Pro Controller (USB)".to_string(),
                true,
            )
        } else {
            (
                ConnectionBus::UsbHid,
                if is_xbox {
                    ControllerMode::XInput
                } else {
                    ControllerMode::DirectInput
                },
                info.product_string()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("USB Controller")
                    .to_string(),
                true,
            )
        };

        let usage_pages = if is_gamesir && CYCLONE2_CONFIG_PIDS.contains(&pid) {
            vec![0xFFF0]
        } else {
            Vec::new()
        };

        let id = nusb_device_id(&info);
        out.push(DiscoveredDevice {
            id: id.clone(),
            transport_path: id,
            vid,
            pid,
            bcd_device: info.device_version(),
            product: if (is_gamesir
                && (CYCLONE2_CONFIG_PIDS.contains(&pid) || pid == PID_DONGLE_IDLE))
                || (is_sony && is_gs_mfg)
            {
                "GameSir Cyclone 2".to_string()
            } else {
                info.product_string().unwrap_or("").to_string()
            },
            serial: info.serial_number().unwrap_or("").to_string(),
            description,
            is_uboot,
            is_idle_dongle: is_gamesir && pid == PID_DONGLE_IDLE,
            hid_interfaces,
            bus,
            mode,
            usage_pages,
            location_id: (u32::from(info.bus_number()) << 16) | u32::from(info.device_address()),
            driver_id: None,
            vendor_name: if is_gs_mfg || is_gamesir {
                Some("GameSir".to_string())
            } else {
                None
            },
            configurable,
            capabilities: None,
        });
    }
    Ok(out)
}

pub struct NusbHidTransport {
    info: DiscoveredDevice,
    interface: nusb::Interface,
    in_queue: Mutex<Queue<RequestBuffer>>,
    interface_num: u8,
    ep_out: Option<u8>,
    max_in_packet: usize,
}

impl NusbHidTransport {
    /// Open a specific USB controller instance identified by `target_id` (or first matching VID/PID if `None`).
    pub fn open_matching(
        vid: u16,
        pids: &[u16],
        target_id: Option<&str>,
    ) -> Result<Self, TransportError> {
        let iter = nusb::list_devices().map_err(|e| TransportError::Usb(e.to_string()))?;
        let mut candidates = Vec::new();
        for dev_info in iter {
            if dev_info.vendor_id() == vid && pids.contains(&dev_info.product_id()) {
                if let Some(tid) = target_id
                    && !tid.is_empty()
                    && tid.starts_with("usb-")
                    && nusb_device_id(&dev_info) != tid
                {
                    continue;
                }
                candidates.push(dev_info);
            }
        }
        if candidates.is_empty() {
            return Err(TransportError::NotFound);
        }

        let mut last_err = TransportError::NotFound;
        for dev_info in candidates {
            match Self::open_device_info(dev_info) {
                Ok(t) => return Ok(t),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    fn open_device_info(dev_info: nusb::DeviceInfo) -> Result<Self, TransportError> {
        let id = nusb_device_id(&dev_info);
        let vid = dev_info.vendor_id();
        let pid = dev_info.product_id();
        let bcd_device = dev_info.device_version();
        let product = dev_info.product_string().unwrap_or("").to_string();
        let serial = dev_info.serial_number().unwrap_or("").to_string();
        let location_id =
            (u32::from(dev_info.bus_number()) << 16) | u32::from(dev_info.device_address());

        let device = dev_info
            .open()
            .map_err(|e| TransportError::Usb(format!("failed to open {vid:04x}:{pid:04x}: {e}")))?;

        let cfg = device
            .active_configuration()
            .map_err(|e| TransportError::Interface(format!("active config: {e}")))?;

        let mut hid_candidates = Vec::new();
        for intf_group in cfg.interfaces() {
            let num = intf_group.interface_number();
            for alt in intf_group.alt_settings() {
                if alt.class() != 0x03 {
                    continue;
                }
                let mut ep_in = None;
                let mut ep_out = None;
                let mut max_in = PACKET_SIZE;
                for ep in alt.endpoints() {
                    if ep.transfer_type() == EndpointType::Interrupt {
                        match ep.direction() {
                            Direction::In => {
                                ep_in = Some(ep.address());
                                max_in = ep.max_packet_size().max(PACKET_SIZE);
                            }
                            Direction::Out => {
                                ep_out = Some(ep.address());
                            }
                        }
                    }
                }
                if let Some(in_addr) = ep_in {
                    hid_candidates.push((num, in_addr, ep_out, max_in));
                }
            }
        }

        if hid_candidates.is_empty() {
            return Err(TransportError::Interface(format!(
                "no HID interrupt interface found on {vid:04x}:{pid:04x}"
            )));
        }

        hid_candidates.sort_by_key(|&(num, _, out, _)| (out.is_none(), std::cmp::Reverse(num)));

        let mut last_err = String::new();
        for (num, ep_in, ep_out, max_in_packet) in &hid_candidates {
            let claimed = device
                .detach_and_claim_interface(*num)
                .or_else(|_| device.claim_interface(*num));
            match claimed {
                Ok(interface) => {
                    let bus = if matches!(pid, PID_DONGLE_CONNECTED | PID_WIRELESS_ALT) {
                        ConnectionBus::Dongle24G
                    } else {
                        ConnectionBus::UsbDirect
                    };
                    let info = DiscoveredDevice {
                        id: id.clone(),
                        transport_path: id,
                        vid,
                        pid,
                        bcd_device,
                        product: if (vid == GAMESIR_VID && CYCLONE2_CONFIG_PIDS.contains(&pid))
                            || product.is_empty()
                        {
                            "GameSir Cyclone 2".to_string()
                        } else {
                            product
                        },
                        serial,
                        description: pid_description(pid).to_string(),
                        is_uboot: false,
                        is_idle_dongle: false,
                        hid_interfaces: hid_candidates.iter().map(|c| c.0).collect(),
                        bus,
                        mode: ControllerMode::XInput,
                        usage_pages: vec![0xFFF0],
                        location_id,
                        driver_id: Some("gamesir.cyclone2".to_string()),
                        vendor_name: Some("GameSir".to_string()),
                        configurable: true,
                        capabilities: Some(ControllerCapabilities {
                            profiles: true,
                            lighting: true,
                            rumble: true,
                            gyro: true,
                            macros: true,
                            calibration: true,
                            firmware_update: bus == ConnectionBus::UsbDirect,
                            back_buttons_telemetry: true,
                        }),
                    };
                    let in_queue = interface.interrupt_in_queue(*ep_in);
                    return Ok(Self {
                        info,
                        interface,
                        in_queue: Mutex::new(in_queue),
                        interface_num: *num,
                        ep_out: *ep_out,
                        max_in_packet: *max_in_packet,
                    });
                }
                Err(e) => {
                    last_err = format!("interface {num}: {e}");
                }
            }
        }

        Err(TransportError::Interface(format!(
            "failed to claim HID interface on {vid:04x}:{pid:04x}: {last_err}"
        )))
    }
}

impl HidTransport for NusbHidTransport {
    fn info(&self) -> &DiscoveredDevice {
        &self.info
    }

    fn write(&self, data: &[u8]) -> Result<usize, TransportError> {
        if let Some(ep_out) = self.ep_out {
            let mut queue = self.interface.interrupt_out_queue(ep_out);
            queue.submit(data.to_vec());
            let completion = future::block_on(queue.next_complete());
            completion
                .status
                .map_err(|e| TransportError::Disconnected(format!("interrupt OUT: {e}")))?;
            return Ok(data.len());
        }

        let report_id = *data.first().unwrap_or(&0) as u16;
        let ctrl = nusb::transfer::ControlOut {
            control_type: nusb::transfer::ControlType::Class,
            recipient: nusb::transfer::Recipient::Interface,
            request: 0x09,
            value: 0x0200 | report_id,
            index: u16::from(self.interface_num),
            data,
        };
        future::block_on(self.interface.control_out(ctrl))
            .status
            .map_err(|e| TransportError::Disconnected(format!("SET_REPORT: {e}")))?;
        Ok(data.len())
    }

    fn read_timeout(&self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let mut queue = self.in_queue.lock().unwrap();
        if queue.pending() == 0 {
            queue.submit(RequestBuffer::new(self.max_in_packet));
        }

        let res = future::block_on(future::or(
            async { Some(queue.next_complete().await) },
            async {
                std::thread::sleep(timeout);
                None
            },
        ));

        match res {
            Some(completion) => match completion.status {
                Ok(()) => Ok(completion.data),
                Err(nusb::transfer::TransferError::Cancelled) => Err(TransportError::Timeout),
                Err(e) => Err(TransportError::Disconnected(format!("interrupt IN: {e}"))),
            },
            None => Err(TransportError::Timeout),
        }
    }
}
