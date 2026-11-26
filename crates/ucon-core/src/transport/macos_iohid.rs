//! Native macOS `IOHIDManager` backend supporting multiple simultaneous USB & Bluetooth
//! HID controllers non-exclusively, addressed by unique kernel `IORegistryEntryID`.

use crate::driver::{ConnectionBus, ControllerCapabilities, ControllerMode};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::time::Duration;

const UCON_HID_OK: c_int = 0;
const UCON_HID_TIMEOUT: c_int = -1;
const UCON_HID_DISCONNECT: c_int = -2;
const UCON_HID_NOT_FOUND: c_int = -3;

#[repr(C)]
#[derive(Clone)]
struct UconMacosHidInfo {
    registry_id: u64,
    vid: u16,
    pid: u16,
    bcd_device: u16,
    primary_usage_page: u16,
    primary_usage: u16,
    location_id: u32,
    has_vendor_fff0: u8,
    is_bluetooth: u8,
    transport: [c_char; 32],
    product: [c_char; 128],
    manufacturer: [c_char; 128],
    serial: [c_char; 128],
}

impl Default for UconMacosHidInfo {
    fn default() -> Self {
        Self {
            registry_id: 0,
            vid: 0,
            pid: 0,
            bcd_device: 0,
            primary_usage_page: 0,
            primary_usage: 0,
            location_id: 0,
            has_vendor_fff0: 0,
            is_bluetooth: 0,
            transport: [0; 32],
            product: [0; 128],
            manufacturer: [0; 128],
            serial: [0; 128],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosGamepadSnapshot {
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub lt: u8,
    pub rt: u8,
    pub hat: u8,
    pub disconnected: u8,
    pub buttons: u32,
    pub seq: u64,
}

unsafe extern "C" {
    fn ucon_macos_hid_enumerate(out_list: *mut UconMacosHidInfo, max_count: usize) -> c_int;
    fn ucon_macos_hid_open(
        target_usage_page: u16,
        match_vid: u16,
        match_pid: u16,
        match_registry_id: u64,
        filter_ids: *const u8,
        filter_count: usize,
        out_handle: *mut *mut c_void,
        out_info: *mut UconMacosHidInfo,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn ucon_macos_hid_open_elements(
        match_vid: u16,
        match_pid: u16,
        match_registry_id: u64,
        out_handle: *mut *mut c_void,
        out_info: *mut UconMacosHidInfo,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn ucon_macos_hid_snapshot(handle: *mut c_void, out_snap: *mut MacosGamepadSnapshot);
    fn ucon_macos_hid_write(
        handle: *mut c_void,
        data: *const u8,
        len: usize,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn ucon_macos_hid_read_timeout(
        handle: *mut c_void,
        out_data: *mut u8,
        max_len: usize,
        timeout_ms: u32,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn ucon_macos_hid_close(handle: *mut c_void);
}

fn c_str(buf: &[c_char]) -> String {
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .trim()
        .to_string()
}

pub fn make_registry_device_id(registry_id: u64, vid: u16, pid: u16, location_id: u32) -> String {
    if registry_id != 0 {
        format!("mac-hid-{registry_id:x}")
    } else {
        format!("mac-hid-{vid:04x}-{pid:04x}-{location_id:x}")
    }
}

pub fn parse_registry_id_from_path(path: &str) -> u64 {
    path.strip_prefix("mac-hid-")
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
        .unwrap_or(0)
}

fn classify_hid_info(raw: &UconMacosHidInfo) -> DiscoveredDevice {
    let raw_product = c_str(&raw.product);
    let manufacturer = c_str(&raw.manufacturer);
    let serial = c_str(&raw.serial);
    let is_bt = raw.is_bluetooth != 0;
    let has_fff0 = raw.has_vendor_fff0 != 0;
    let is_gs_mfg = manufacturer.contains("Chicken Run")
        || manufacturer.to_ascii_lowercase().contains("gamesir");

    let is_ds4 = raw.vid == 0x054C && matches!(raw.pid, 0x09CC | 0x05C4);
    let is_dualsense = raw.vid == 0x054C && matches!(raw.pid, 0x0CE6 | 0x0DF2);

    let (mode, desc_mode) = match (raw.vid, raw.pid) {
        (0x054C, 0x09CC) | (0x054C, 0x05C4) => (ControllerMode::DualShock4, "DS4"),
        (0x054C, 0x0CE6) | (0x054C, 0x0DF2) => (ControllerMode::DualSense, "DualSense"),
        (0x057E, 0x2009) => (ControllerMode::SwitchPro, "Switch Pro"),
        (0x3537, 0x1053) | (0x3537, 0x101D) | (0x3537, 0x100B) | (0x3537, 0x102A) => {
            (ControllerMode::XInput, "XInput")
        }
        (0x3537, _) => (ControllerMode::DirectInput, "HID"),
        (0x045E, _) => (ControllerMode::XInput, "Xbox"),
        _ if has_fff0 => (ControllerMode::DirectInput, "HID"),
        _ => (ControllerMode::DirectInput, "Gamepad"),
    };

    let bus = if is_bt {
        ConnectionBus::Bluetooth
    } else if raw.vid == 0x3537 && matches!(raw.pid, 0x100B | 0x102A | 0x0575) {
        ConnectionBus::Dongle24G
    } else {
        ConnectionBus::UsbHid
    };

    let bus_label = match bus {
        ConnectionBus::Bluetooth => "Bluetooth",
        ConnectionBus::Dongle24G => "2.4G",
        _ => "USB",
    };

    let product = if is_ds4 && is_gs_mfg {
        "GameSir Cyclone 2".to_string()
    } else if is_dualsense && raw_product.is_empty() {
        "Sony DualSense".to_string()
    } else if is_ds4 && raw_product.is_empty() {
        "Sony DualShock 4".to_string()
    } else if !raw_product.is_empty() {
        raw_product
    } else {
        format!("Controller {:04X}:{:04X}", raw.vid, raw.pid)
    };

    let display_name = if has_fff0 || raw.vid == 0x3537 || (is_ds4 && is_gs_mfg) {
        format!("Cyclone 2 ({bus_label} · {desc_mode})")
    } else if is_dualsense {
        format!("DualSense ({bus_label})")
    } else if is_ds4 {
        format!("DualShock 4 ({bus_label})")
    } else {
        format!("{product} ({bus_label})")
    };

    let mut usage_pages = Vec::new();
    if raw.primary_usage_page != 0 {
        usage_pages.push(raw.primary_usage_page);
    }
    if has_fff0 && !usage_pages.contains(&0xFFF0) {
        usage_pages.push(0xFFF0);
    }

    let vendor_name = if is_gs_mfg || raw.vid == 0x3537 {
        Some("GameSir".to_string())
    } else if raw.vid == 0x054C {
        Some("Sony".to_string())
    } else if raw.vid == 0x2DC8 {
        Some("8BitDo".to_string())
    } else if raw.vid == 0x057E {
        Some("Nintendo".to_string())
    } else if raw.vid == 0x045E {
        Some("Microsoft".to_string())
    } else {
        Some("Generic".to_string())
    };

    let capabilities = if has_fff0 {
        Some(ControllerCapabilities {
            profiles: true,
            lighting: true,
            rumble: true,
            gyro: true,
            macros: true,
            calibration: true,
            firmware_update: !is_bt,
            back_buttons_telemetry: true,
        })
    } else if is_ds4 || is_dualsense {
        Some(ControllerCapabilities {
            profiles: false,
            lighting: true,
            rumble: true,
            gyro: true,
            macros: false,
            calibration: false,
            firmware_update: false,
            back_buttons_telemetry: false,
        })
    } else {
        Some(ControllerCapabilities::default())
    };

    let id = make_registry_device_id(raw.registry_id, raw.vid, raw.pid, raw.location_id);

    DiscoveredDevice {
        id: id.clone(),
        transport_path: id,
        vid: raw.vid,
        pid: raw.pid,
        bcd_device: raw.bcd_device,
        product,
        serial,
        description: display_name,
        is_uboot: false,
        is_idle_dongle: raw.vid == 0x3537 && raw.pid == 0x0575,
        hid_interfaces: Vec::new(),
        bus,
        mode,
        usage_pages,
        location_id: raw.location_id,
        driver_id: None,
        vendor_name,
        configurable: true,
        capabilities,
    }
}

pub fn list_iohid_devices() -> Vec<DiscoveredDevice> {
    let mut raw = vec![UconMacosHidInfo::default(); 64];
    let n = unsafe { ucon_macos_hid_enumerate(raw.as_mut_ptr(), raw.len()) };
    if n <= 0 {
        return Vec::new();
    }
    raw.into_iter()
        .take(n as usize)
        .map(|r| classify_hid_info(&r))
        .collect()
}

pub struct MacosIoHidTransport {
    info: DiscoveredDevice,
    handle: *mut c_void,
}

unsafe impl Send for MacosIoHidTransport {}
unsafe impl Sync for MacosIoHidTransport {}

impl MacosIoHidTransport {
    pub fn open_exact(
        usage_page: u16,
        vid: Option<u16>,
        pid: Option<u16>,
        registry_id: u64,
        report_filter: Option<&[u8]>,
    ) -> Result<Self, TransportError> {
        let mut handle: *mut c_void = std::ptr::null_mut();
        let mut raw_info = UconMacosHidInfo::default();
        let mut err_buf = [0 as c_char; 512];

        let (f_ptr, f_len) = match report_filter {
            Some(ids) if !ids.is_empty() => (ids.as_ptr(), ids.len()),
            _ => (std::ptr::null(), 0),
        };

        let rc = unsafe {
            ucon_macos_hid_open(
                usage_page,
                vid.unwrap_or(0),
                pid.unwrap_or(0),
                registry_id,
                f_ptr,
                f_len,
                &mut handle,
                &mut raw_info,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };

        match rc {
            UCON_HID_OK if !handle.is_null() => Ok(Self {
                info: classify_hid_info(&raw_info),
                handle,
            }),
            UCON_HID_NOT_FOUND => Err(TransportError::NotFound),
            _ => Err(TransportError::Interface(c_str(&err_buf))),
        }
    }

    pub fn open_by_usage_page(
        usage_page: u16,
        vid: Option<u16>,
        pid: Option<u16>,
        report_filter: Option<&[u8]>,
    ) -> Result<Self, TransportError> {
        Self::open_exact(usage_page, vid, pid, 0, report_filter)
    }
}

impl HidTransport for MacosIoHidTransport {
    fn info(&self) -> &DiscoveredDevice {
        &self.info
    }

    fn write(&self, data: &[u8]) -> Result<usize, TransportError> {
        let mut err_buf = [0 as c_char; 512];
        let rc = unsafe {
            ucon_macos_hid_write(
                self.handle,
                data.as_ptr(),
                data.len(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        match rc {
            n if n >= 0 => Ok(n as usize),
            UCON_HID_DISCONNECT => Err(TransportError::Disconnected(c_str(&err_buf))),
            _ => Err(TransportError::Interface(c_str(&err_buf))),
        }
    }

    fn read_timeout(&self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let mut buf = vec![0u8; 256];
        let mut err_buf = [0 as c_char; 512];
        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let rc = unsafe {
            ucon_macos_hid_read_timeout(
                self.handle,
                buf.as_mut_ptr(),
                buf.len(),
                timeout_ms,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        match rc {
            n if n > 0 => {
                buf.truncate(n as usize);
                Ok(buf)
            }
            UCON_HID_TIMEOUT => Err(TransportError::Timeout),
            UCON_HID_DISCONNECT => Err(TransportError::Disconnected(c_str(&err_buf))),
            _ => Err(TransportError::Interface(c_str(&err_buf))),
        }
    }
}

impl Drop for MacosIoHidTransport {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                ucon_macos_hid_close(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}

/// Apple IOKit parsed HID element reader used by the Generic HID Gamepad driver
/// (supports 8BitDo, Xbox, Switch Pro, Logitech, and any standard HID gamepad).
pub struct MacosGamepadElementReader {
    info: DiscoveredDevice,
    handle: *mut c_void,
}

unsafe impl Send for MacosGamepadElementReader {}
unsafe impl Sync for MacosGamepadElementReader {}

impl MacosGamepadElementReader {
    pub fn open(vid: u16, pid: u16, registry_id: u64) -> Result<Self, TransportError> {
        let mut handle: *mut c_void = std::ptr::null_mut();
        let mut raw_info = UconMacosHidInfo::default();
        let mut err_buf = [0 as c_char; 512];
        let rc = unsafe {
            ucon_macos_hid_open_elements(
                vid,
                pid,
                registry_id,
                &mut handle,
                &mut raw_info,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        match rc {
            UCON_HID_OK if !handle.is_null() => Ok(Self {
                info: classify_hid_info(&raw_info),
                handle,
            }),
            UCON_HID_NOT_FOUND => Err(TransportError::NotFound),
            _ => Err(TransportError::Interface(c_str(&err_buf))),
        }
    }

    pub fn info(&self) -> &DiscoveredDevice {
        &self.info
    }

    pub fn snapshot(&self) -> MacosGamepadSnapshot {
        let mut snap = MacosGamepadSnapshot::default();
        unsafe {
            ucon_macos_hid_snapshot(self.handle, &mut snap);
        }
        snap
    }
}

impl Drop for MacosGamepadElementReader {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                ucon_macos_hid_close(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}
