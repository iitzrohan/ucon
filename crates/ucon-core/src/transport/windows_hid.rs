//! Native Windows Win32 HID transport (`hid.dll` + `setupapi.dll` + `kernel32.dll`).
//!
//! Opens USB and Bluetooth controllers non-exclusively (`FILE_SHARE_READ | FILE_SHARE_WRITE`),
//! including GameSir vendor `0xFFF0` Interface 1, Sony DualShock 4, DualSense, 8BitDo, and
//! generic HID gamepads — with zero Zadig/WinUSB driver replacement required.

#![cfg(target_os = "windows")]

use crate::driver::{ConnectionBus, ControllerCapabilities, ControllerMode};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError};
use std::ffi::c_void;
use std::ptr;
use std::time::Duration;

type Handle = *mut c_void;
type HDevInfo = *mut c_void;
const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;
const DIGCF_PRESENT: u32 = 0x0000_0002;
const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const ERROR_IO_PENDING: u32 = 997;

#[repr(C)]
#[derive(Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct SpDeviceInterfaceData {
    cb_size: u32,
    interface_class_guid: Guid,
    flags: u32,
    reserved: usize,
}

#[repr(C)]
struct HiddAttributes {
    size: u32,
    vendor_id: u16,
    product_id: u16,
    version_number: u16,
}

#[repr(C)]
#[derive(Default)]
struct HidpCaps {
    usage: u16,
    usage_page: u16,
    input_report_byte_length: u16,
    output_report_byte_length: u16,
    feature_report_byte_length: u16,
    reserved: [u16; 17],
    number_link_collection_nodes: u16,
    number_input_button_caps: u16,
    number_input_value_caps: u16,
    number_input_data_indices: u16,
    number_output_button_caps: u16,
    number_output_value_caps: u16,
    number_output_data_indices: u16,
    number_feature_button_caps: u16,
    number_feature_value_caps: u16,
    number_feature_data_indices: u16,
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    h_event: Handle,
}

unsafe extern "system" {
    fn HidD_GetHidGuid(hid_guid: *mut Guid);
    fn HidD_GetAttributes(hid_device_object: Handle, attributes: *mut HiddAttributes) -> i32;
    fn HidD_GetPreparsedData(hid_device_object: Handle, preparsed_data: *mut *mut c_void) -> i32;
    fn HidD_FreePreparsedData(preparsed_data: *mut c_void) -> i32;
    fn HidP_GetCaps(preparsed_data: *mut c_void, capabilities: *mut HidpCaps) -> i32;
    fn HidD_GetProductString(hid_device_object: Handle, buffer: *mut c_void, len: u32) -> i32;
    fn HidD_GetManufacturerString(hid_device_object: Handle, buffer: *mut c_void, len: u32) -> i32;
    fn HidD_GetSerialNumberString(hid_device_object: Handle, buffer: *mut c_void, len: u32) -> i32;

    fn SetupDiGetClassDevsW(
        class_guid: *const Guid,
        enumerator: *const u16,
        hwnd_parent: Handle,
        flags: u32,
    ) -> HDevInfo;
    fn SetupDiEnumDeviceInterfaces(
        dev_info_set: HDevInfo,
        dev_info_data: *mut c_void,
        interface_class_guid: *const Guid,
        member_index: u32,
        device_interface_data: *mut SpDeviceInterfaceData,
    ) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(
        dev_info_set: HDevInfo,
        device_interface_data: *const SpDeviceInterfaceData,
        device_interface_detail_data: *mut u8,
        detail_size: u32,
        required_size: *mut u32,
        device_info_data: *mut c_void,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(dev_info_set: HDevInfo) -> i32;

    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: Handle,
    ) -> Handle;
    fn CloseHandle(h_object: Handle) -> i32;
    fn CreateEventW(attrs: *mut c_void, manual_reset: i32, initial_state: i32, name: *const u16) -> Handle;
    fn ReadFile(
        h_file: Handle,
        buf: *mut u8,
        len: u32,
        read: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    fn WriteFile(
        h_file: Handle,
        buf: *const u8,
        len: u32,
        written: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    fn GetOverlappedResult(
        h_file: Handle,
        overlapped: *const Overlapped,
        transferred: *mut u32,
        wait: i32,
    ) -> i32;
    fn CancelIo(h_file: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn GetLastError() -> u32;
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

fn hash_path_id(path: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("win-hid-{h:012x}")
}

pub fn list_windows_hid_devices() -> Vec<DiscoveredDevice> {
    let mut out = Vec::new();
    let mut guid = Guid::default();
    unsafe { HidD_GetHidGuid(&mut guid) };

    let dev_info = unsafe {
        SetupDiGetClassDevsW(
            &guid,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if dev_info == INVALID_HANDLE_VALUE || dev_info.is_null() {
        return out;
    }

    let mut idx = 0u32;
    loop {
        let mut iface = SpDeviceInterfaceData {
            cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
            interface_class_guid: Guid::default(),
            flags: 0,
            reserved: 0,
        };
        let ok = unsafe {
            SetupDiEnumDeviceInterfaces(dev_info, ptr::null_mut(), &guid, idx, &mut iface)
        };
        if ok == 0 {
            break;
        }
        idx += 1;

        let mut req_size = 0u32;
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface,
                ptr::null_mut(),
                0,
                &mut req_size,
                ptr::null_mut(),
            );
        }
        if req_size < 8 {
            continue;
        }
        let mut detail_buf = vec![0u8; req_size as usize];
        let cb_detail: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
        detail_buf[0..4].copy_from_slice(&cb_detail.to_le_bytes());

        let ok = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface,
                detail_buf.as_mut_ptr(),
                req_size,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            continue;
        }

        let wide_slice: Vec<u16> = detail_buf[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let path_str = wide_to_string(&wide_slice);

        let handle = unsafe {
            CreateFileW(
                wide_slice.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            continue;
        }

        let mut attrs = HiddAttributes {
            size: std::mem::size_of::<HiddAttributes>() as u32,
            vendor_id: 0,
            product_id: 0,
            version_number: 0,
        };
        let mut caps = HidpCaps::default();
        let mut prod_w = [0u16; 128];
        let mut mfg_w = [0u16; 128];
        let mut ser_w = [0u16; 128];

        let got_attrs = unsafe { HidD_GetAttributes(handle, &mut attrs) } != 0;
        let mut ppd: *mut c_void = ptr::null_mut();
        if unsafe { HidD_GetPreparsedData(handle, &mut ppd) } != 0 && !ppd.is_null() {
            unsafe {
                let _ = HidP_GetCaps(ppd, &mut caps);
                HidD_FreePreparsedData(ppd);
            }
        }
        unsafe {
            HidD_GetProductString(handle, prod_w.as_mut_ptr().cast(), (prod_w.len() * 2) as u32);
            HidD_GetManufacturerString(handle, mfg_w.as_mut_ptr().cast(), (mfg_w.len() * 2) as u32);
            HidD_GetSerialNumberString(handle, ser_w.as_mut_ptr().cast(), (ser_w.len() * 2) as u32);
            CloseHandle(handle);
        }

        if !got_attrs {
            continue;
        }
        let is_gamepad = caps.usage_page == 0x0001 && matches!(caps.usage, 0x04 | 0x05 | 0x08);
        let has_fff0 = caps.usage_page == 0xFFF0;
        if !is_gamepad && !has_fff0 {
            continue;
        }

        let vid = attrs.vendor_id;
        let pid = attrs.product_id;
        let mfg = wide_to_string(&mfg_w);
        let product = wide_to_string(&prod_w);
        let serial = wide_to_string(&ser_w);
        let is_bt = path_str.to_ascii_lowercase().contains("bthenum")
            || path_str.to_ascii_lowercase().contains("00001124");
        let is_gs_mfg = mfg.contains("Chicken Run") || mfg.to_ascii_lowercase().contains("gamesir");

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
        let bus_label = if is_bt { "Bluetooth" } else { "USB" };
        let desc = if is_gs_mfg && vid == 0x054C {
            format!("Cyclone 2 ({bus_label} · DS4)")
        } else if !product.is_empty() {
            format!("{product} ({bus_label})")
        } else {
            format!("{vid:04X}:{pid:04X} ({bus_label})")
        };

        out.push(DiscoveredDevice {
            id: hash_path_id(&path_str),
            transport_path: path_str,
            vid,
            pid,
            bcd_device: attrs.version_number,
            product,
            serial,
            description: desc,
            is_uboot: false,
            is_idle_dongle: vid == 0x3537 && pid == 0x0575,
            hid_interfaces: Vec::new(),
            bus,
            mode,
            usage_pages: vec![caps.usage_page],
            location_id: 0,
            driver_id: None,
            vendor_name: if is_gs_mfg || vid == 0x3537 {
                Some("GameSir".to_string())
            } else {
                None
            },
            configurable: true,
            capabilities: Some(ControllerCapabilities::default()),
        });
    }

    unsafe { SetupDiDestroyDeviceInfoList(dev_info) };
    out
}

pub struct WindowsHidTransport {
    info: DiscoveredDevice,
    handle: Handle,
    input_len: usize,
    output_len: usize,
    report_filter: Option<Vec<u8>>,
}

unsafe impl Send for WindowsHidTransport {}
unsafe impl Sync for WindowsHidTransport {}

impl WindowsHidTransport {
    pub fn open(device: &DiscoveredDevice, report_filter: Option<&[u8]>) -> Result<Self, TransportError> {
        let mut wide: Vec<u16> = device.transport_path.encode_utf16().collect();
        wide.push(0);
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(TransportError::Interface(format!(
                "CreateFileW failed (err={})",
                unsafe { GetLastError() }
            )));
        }
        let mut caps = HidpCaps::default();
        let mut ppd: *mut c_void = ptr::null_mut();
        if unsafe { HidD_GetPreparsedData(handle, &mut ppd) } != 0 && !ppd.is_null() {
            unsafe {
                let _ = HidP_GetCaps(ppd, &mut caps);
                HidD_FreePreparsedData(ppd);
            }
        }
        Ok(Self {
            info: device.clone(),
            handle,
            input_len: usize::from(caps.input_report_byte_length).max(64),
            output_len: usize::from(caps.output_report_byte_length).max(data_min(64)),
            report_filter: report_filter.map(|s| s.to_vec()),
        })
    }
}

fn data_min(v: usize) -> usize {
    v
}

impl HidTransport for WindowsHidTransport {
    fn info(&self) -> &DiscoveredDevice {
        &self.info
    }

    fn write(&self, data: &[u8]) -> Result<usize, TransportError> {
        let mut padded = vec![0u8; self.output_len.max(data.len())];
        padded[..data.len()].copy_from_slice(data);
        let ev = unsafe { CreateEventW(ptr::null_mut(), 1, 0, ptr::null()) };
        let mut ov = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: ev,
        };
        let mut written = 0u32;
        let ok = unsafe {
            WriteFile(
                self.handle,
                padded.as_ptr(),
                padded.len() as u32,
                &mut written,
                &mut ov,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_IO_PENDING {
                let w = unsafe { WaitForSingleObject(ev, 500) };
                if w == WAIT_OBJECT_0 {
                    let _ = unsafe { GetOverlappedResult(self.handle, &ov, &mut written, 0) };
                } else {
                    unsafe {
                        CancelIo(self.handle);
                        CloseHandle(ev);
                    }
                    return Err(TransportError::Timeout);
                }
            } else {
                unsafe { CloseHandle(ev) };
                return Err(TransportError::Disconnected(format!("WriteFile err={err}")));
            }
        }
        unsafe { CloseHandle(ev) };
        Ok(written as usize)
    }

    fn read_timeout(&self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let rem = deadline.saturating_duration_since(std::time::Instant::now());
            if rem.is_zero() {
                return Err(TransportError::Timeout);
            }
            let ev = unsafe { CreateEventW(ptr::null_mut(), 1, 0, ptr::null()) };
            let mut ov = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                h_event: ev,
            };
            let mut buf = vec![0u8; self.input_len];
            let mut read = 0u32;
            let ok = unsafe {
                ReadFile(
                    self.handle,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut read,
                    &mut ov,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                if err == ERROR_IO_PENDING {
                    let ms = rem.as_millis().min(u32::MAX as u128) as u32;
                    let w = unsafe { WaitForSingleObject(ev, ms) };
                    if w == WAIT_OBJECT_0 {
                        let got = unsafe { GetOverlappedResult(self.handle, &ov, &mut read, 0) };
                        unsafe { CloseHandle(ev) };
                        if got == 0 {
                            return Err(TransportError::Disconnected("ReadFile failed".into()));
                        }
                    } else {
                        unsafe {
                            CancelIo(self.handle);
                            CloseHandle(ev);
                        }
                        if w == WAIT_TIMEOUT {
                            return Err(TransportError::Timeout);
                        }
                        return Err(TransportError::Disconnected("WaitForSingleObject failed".into()));
                    }
                } else {
                    unsafe { CloseHandle(ev) };
                    return Err(TransportError::Disconnected(format!("ReadFile err={err}")));
                }
            } else {
                unsafe { CloseHandle(ev) };
            }
            buf.truncate(read as usize);
            if buf.is_empty() {
                continue;
            }
            if let Some(filter) = &self.report_filter
                && !filter.contains(&buf[0])
            {
                continue;
            }
            return Ok(buf);
        }
    }
}

impl Drop for WindowsHidTransport {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.handle) };
        }
    }
}
