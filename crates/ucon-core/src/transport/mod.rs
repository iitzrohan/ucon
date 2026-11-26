//! Unified cross-platform controller HID transport layer (macOS, Windows, Linux).
//!
//! - **macOS:** Direct USB (`nusb`) + non-exclusive native `IOHIDManager` (USB & Bluetooth).
//! - **Windows:** Native Win32 `hid.dll` (`FILE_SHARE_READ | FILE_SHARE_WRITE`, USB & Bluetooth, zero Zadig) + `nusb`.
//! - **Linux:** Native `/dev/hidraw*` (USB & Bluetooth) + `nusb`.

#[cfg(target_os = "linux")]
pub mod linux_hidraw;
#[cfg(target_os = "macos")]
pub mod macos_iohid;
pub mod nusb_hid;
#[cfg(target_os = "windows")]
pub mod windows_hid;

use crate::constants::{CONFIG_USAGE_PAGE, CYCLONE2_CONFIG_PIDS, GAMESIR_VID};
use crate::driver::{ConnectionBus, ControllerCapabilities, ControllerMode, DriverRegistry};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("USB enumeration error: {0}")]
    Usb(String),
    #[error("No compatible controller found. Connect via USB, 2.4G dongle, or Bluetooth.")]
    NotFound,
    #[error("HID interface error: {0}")]
    Interface(String),
    #[error("transfer timeout")]
    Timeout,
    #[error("device disconnected: {0}")]
    Disconnected(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscoveredDevice {
    /// Stable per-instance hardware identifier (unique even across identical controllers).
    pub id: String,
    /// Platform-specific device path or registry token used to open this exact instance.
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub transport_path: String,
    pub vid: u16,
    pub pid: u16,
    pub bcd_device: u16,
    pub product: String,
    pub serial: String,
    pub description: String,
    pub is_uboot: bool,
    pub is_idle_dongle: bool,
    pub hid_interfaces: Vec<u8>,
    pub bus: ConnectionBus,
    pub mode: ControllerMode,
    pub usage_pages: Vec<u16>,
    pub location_id: u32,
    pub driver_id: Option<String>,
    pub vendor_name: Option<String>,
    pub configurable: bool,
    pub capabilities: Option<ControllerCapabilities>,
}

impl DiscoveredDevice {
    pub fn bcd_version_string(&self) -> String {
        let major = (self.bcd_device >> 8) & 0x0F;
        let minor = (self.bcd_device >> 4) & 0x0F;
        let patch = self.bcd_device & 0x0F;
        format!("{major}.{minor}.{patch}")
    }
}

/// Platform- and bus-agnostic HID report transport (USB Direct, USB HID, 2.4G Dongle, Bluetooth).
pub trait HidTransport: Send + Sync {
    fn info(&self) -> &DiscoveredDevice;
    fn write(&self, data: &[u8]) -> Result<usize, TransportError>;
    fn read_timeout(&self, timeout: Duration) -> Result<Vec<u8>, TransportError>;
}

/// Enumerate all connected controllers across USB & Bluetooth on the current OS,
/// preserving distinct entries for multiple identical controllers and tagging each
/// with matching driver metadata from `DriverRegistry`.
pub fn list_devices() -> Result<Vec<DiscoveredDevice>, TransportError> {
    let registry = DriverRegistry::default();
    let mut devices = nusb_hid::list_nusb_devices()?;

    #[cfg(target_os = "macos")]
    let os_hid_devices = macos_iohid::list_iohid_devices();
    #[cfg(target_os = "linux")]
    let os_hid_devices = linux_hidraw::list_hidraw_devices();
    #[cfg(target_os = "windows")]
    let os_hid_devices = windows_hid::list_windows_hid_devices();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let os_hid_devices: Vec<DiscoveredDevice> = Vec::new();

    // Merge OS HID entries cleanly without collapsing two distinct physical devices
    // that happen to share the same VID:PID (e.g. two identical Cyclone 2s or DS4s!).
    let mut matched_nusb_indices: Vec<usize> = Vec::new();
    for hid_dev in os_hid_devices {
        if hid_dev.bus != ConnectionBus::Bluetooth {
            // Match at most ONE previously unmatched nusb entry with the same VID/PID
            // (and same serial if both present).
            if let Some((idx, existing)) = devices.iter_mut().enumerate().find(|(i, d)| {
                !matched_nusb_indices.contains(i)
                    && d.vid == hid_dev.vid
                    && d.pid == hid_dev.pid
                    && d.bus != ConnectionBus::Bluetooth
                    && (d.serial.is_empty() || hid_dev.serial.is_empty() || d.serial == hid_dev.serial)
            }) {
                matched_nusb_indices.push(idx);
                for up in &hid_dev.usage_pages {
                    if !existing.usage_pages.contains(up) {
                        existing.usage_pages.push(*up);
                    }
                }
                // For HID-class devices (DS4, DualSense, Switch Pro, 8BitDo, DirectInput),
                // prefer the OS HID id/path so open_hid_for_device targets the exact instance!
                if existing.bus != ConnectionBus::UsbDirect && existing.bus != ConnectionBus::Dongle24G {
                    existing.id = hid_dev.id.clone();
                    existing.transport_path = hid_dev.transport_path.clone();
                }
                if hid_dev.vendor_name.is_some() {
                    existing.vendor_name = hid_dev.vendor_name.clone();
                    existing.description = hid_dev.description.clone();
                    if !hid_dev.product.is_empty() {
                        existing.product = hid_dev.product.clone();
                    }
                }
                if hid_dev.location_id != 0 {
                    existing.location_id = hid_dev.location_id;
                }
                continue;
            }
        }
        devices.push(hid_dev);
    }

    for dev in &mut devices {
        if let Some(desc) = registry.identify(dev) {
            dev.driver_id = Some(desc.id.to_string());
            if dev.vendor_name.is_none() {
                dev.vendor_name = Some(desc.vendor.display_name().to_string());
            }
            // GameSir Cyclone 2 spoofs "Xbox 360 Controller for Windows" in XInput mode
            // and "Wireless Controller" in DS4 mode so OS drivers bind natively.
            if desc.id == "gamesir.cyclone2"
                && (dev.product.is_empty()
                    || dev.product.to_ascii_lowercase().contains("xbox 360")
                    || dev.product.eq_ignore_ascii_case("wireless controller"))
            {
                dev.product = "GameSir Cyclone 2".to_string();
            }
            if !dev.is_uboot && !dev.is_idle_dongle {
                dev.configurable = true;
            }
            let mut caps = desc.capabilities;
            if dev.bus == ConnectionBus::Bluetooth || dev.bus == ConnectionBus::Dongle24G {
                caps.firmware_update = false;
            }
            dev.capabilities = Some(caps);
        }
    }

    // Deterministic order so multiple controllers stay in stable UI positions.
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(devices)
}

/// Open the exact HID transport for a Cyclone 2 (`0xFFF0` config channel).
pub fn open_cyclone2_transport(
    target: Option<&DiscoveredDevice>,
    report_filter: Option<&[u8]>,
) -> Result<Box<dyn HidTransport>, TransportError> {
    if let Some(dev) = target {
        if dev.vid == GAMESIR_VID
            && CYCLONE2_CONFIG_PIDS.contains(&dev.pid)
            && matches!(dev.bus, ConnectionBus::UsbDirect | ConnectionBus::Dongle24G)
            && let Ok(usb) =
                nusb_hid::NusbHidTransport::open_matching(GAMESIR_VID, &[dev.pid], Some(&dev.id))
        {
            return Ok(Box::new(usb));
        }
        return open_os_hid_transport(dev, Some(CONFIG_USAGE_PAGE), report_filter);
    }

    if let Ok(usb) = nusb_hid::NusbHidTransport::open_matching(GAMESIR_VID, CYCLONE2_CONFIG_PIDS, None)
    {
        return Ok(Box::new(usb));
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(hid) = macos_iohid::MacosIoHidTransport::open_by_usage_page(
            CONFIG_USAGE_PAGE,
            None,
            None,
            report_filter,
        ) {
            return Ok(Box::new(hid));
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        if let Ok(devs) = list_devices()
            && let Some(dev) = devs
                .into_iter()
                .find(|d| d.usage_pages.contains(&CONFIG_USAGE_PAGE))
        {
            return open_os_hid_transport(&dev, Some(CONFIG_USAGE_PAGE), report_filter);
        }
    }

    Err(TransportError::NotFound)
}

/// Open an exact OS HID transport (macOS `IOHIDManager`, Windows `hid.dll`, Linux `hidraw`)
/// for a specific discovered controller instance.
pub fn open_os_hid_transport(
    device: &DiscoveredDevice,
    usage_page: Option<u16>,
    report_filter: Option<&[u8]>,
) -> Result<Box<dyn HidTransport>, TransportError> {
    #[cfg(target_os = "macos")]
    {
        let reg_id = macos_iohid::parse_registry_id_from_path(&device.transport_path);
        let hid = macos_iohid::MacosIoHidTransport::open_exact(
            usage_page.unwrap_or(0),
            Some(device.vid),
            Some(device.pid),
            reg_id,
            report_filter,
        )?;
        Ok(Box::new(hid))
    }

    #[cfg(target_os = "linux")]
    {
        let _ = usage_page;
        let hid = linux_hidraw::LinuxHidrawTransport::open(device, report_filter)?;
        Ok(Box::new(hid))
    }

    #[cfg(target_os = "windows")]
    {
        let _ = usage_page;
        let hid = windows_hid::WindowsHidTransport::open(device, report_filter)?;
        Ok(Box::new(hid))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (device, usage_page, report_filter);
        Err(TransportError::NotFound)
    }
}
