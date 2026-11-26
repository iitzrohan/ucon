//! Universal controller driver abstraction, capabilities, active session trait, and registry.
//!
//! Adding any new controller (GameSir, Sony, 8BitDo, Nintendo, Microsoft, Flydigi, etc.)
//! requires only implementing [`ControllerDriver`] + [`ActiveController`] under
//! `devices/<vendor>/` and registering it in `devices::default_registry()`.

use crate::controller::{ControllerError, FullBackup};
use crate::lighting::LightProfile;
use crate::profile::{GameProfile, ProfileResetSection};
use crate::protocol::{FirmwareVersion, MacroRecordState, MacroTarget, ProfileChange};
use crate::state::ControllerState;
use crate::transport::DiscoveredDevice;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerVendor {
    GameSir,
    EightBitDo,
    Sony,
    Nintendo,
    Microsoft,
    Generic,
}

impl ControllerVendor {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::GameSir => "GameSir",
            Self::EightBitDo => "8BitDo",
            Self::Sony => "Sony",
            Self::Nintendo => "Nintendo",
            Self::Microsoft => "Microsoft",
            Self::Generic => "Generic",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionBus {
    UsbDirect,
    UsbHid,
    Dongle24G,
    Bluetooth,
    Bootloader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerMode {
    XInput,
    DualShock4,
    DualSense,
    DirectInput,
    SwitchPro,
    Bootloader,
    Unknown,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ControllerCapabilities {
    pub profiles: bool,
    pub lighting: bool,
    pub rumble: bool,
    pub gyro: bool,
    pub macros: bool,
    pub calibration: bool,
    pub firmware_update: bool,
    /// True when the transport/protocol streams physical back-paddle (`L4`/`R4`) and `M` key telemetry.
    pub back_buttons_telemetry: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControllerDescriptor {
    pub id: &'static str,
    pub vendor: ControllerVendor,
    pub model_name: &'static str,
    pub config_usage_page: Option<u16>,
    pub capabilities: ControllerCapabilities,
}

/// Plugin-style active controller session shared across `DeviceManager`, `ucon-bridge`, and `ucon` CLI.
pub trait ActiveController: Send + Sync {
    fn id(&self) -> &str {
        &self.device_info().id
    }
    fn driver_id(&self) -> &'static str;
    fn capabilities(&self) -> ControllerCapabilities;
    fn device_info(&self) -> &DiscoveredDevice;
    fn is_connected(&self) -> bool;
    fn last_error(&self) -> Option<String>;
    fn latest_state(&self) -> Option<ControllerState>;
    fn state_packet_count(&self) -> u64;

    fn wait_for_state(&self, timeout: Duration) -> Option<ControllerState> {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            if let Some(st) = self.latest_state() {
                return Some(st);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        None
    }

    fn take_profile_changes(&self) -> Vec<ProfileChange> {
        Vec::new()
    }

    fn read_firmware_version(&self) -> Result<FirmwareVersion, ControllerError> {
        Ok(FirmwareVersion {
            controller: self.device_info().bcd_version_string(),
            dongle: String::new(),
        })
    }

    fn read_current_profile(&self) -> Result<u8, ControllerError> {
        Ok(1)
    }

    fn switch_profile(&self, _num: u8) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Onboard profile switching is not supported in this controller mode.".into(),
        ))
    }

    fn read_game_profile(&self, _num: u8) -> Result<GameProfile, ControllerError> {
        Ok(GameProfile::default())
    }

    fn write_game_profile(&self, _num: u8, _profile: &GameProfile) -> Result<bool, ControllerError> {
        Err(ControllerError::Unsupported(
            "Onboard profile editing is not supported in this controller mode.".into(),
        ))
    }

    fn reset_game_profile(
        &self,
        _num: u8,
        _section: ProfileResetSection,
    ) -> Result<GameProfile, ControllerError> {
        Err(ControllerError::Unsupported(
            "Onboard profile reset is not supported in this controller mode.".into(),
        ))
    }

    fn read_light_profile(&self) -> Result<LightProfile, ControllerError> {
        Ok(LightProfile::default())
    }

    fn write_light_profile(&self, _profile: &LightProfile) -> Result<bool, ControllerError> {
        Err(ControllerError::Unsupported(
            "RGB lighting control is not supported by this controller.".into(),
        ))
    }

    fn reset_light_profile(&self) -> Result<LightProfile, ControllerError> {
        Err(ControllerError::Unsupported(
            "RGB lighting reset is not supported by this controller.".into(),
        ))
    }

    fn play_lights(&self) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "RGB lighting preview is not supported by this controller.".into(),
        ))
    }

    fn show_light_frame(&self, _frame_index: u8) -> Result<(), ControllerError> {
        Ok(())
    }

    fn vibrate(&self, _left: u8, _right: u8) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Rumble testing is not supported in this controller mode.".into(),
        ))
    }

    fn vibrate_pulse(&self, left: u8, right: u8, duration_ms: u64) -> Result<(), ControllerError> {
        self.vibrate(left, right)?;
        std::thread::sleep(Duration::from_millis(duration_ms));
        let _ = self.vibrate(0, 0);
        Ok(())
    }

    fn set_test_mode(&self, _enabled: bool) -> Result<(), ControllerError> {
        Ok(())
    }

    fn set_macro_recording(
        &self,
        _target: MacroTarget,
        _state: MacroRecordState,
    ) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Hardware macro recording is not supported in this controller mode.".into(),
        ))
    }

    fn set_calibration_state(&self, _state: u8) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Hardware calibration is not supported in this controller mode.".into(),
        ))
    }

    fn export_backup(&self) -> Result<FullBackup, ControllerError> {
        Err(ControllerError::Unsupported(
            "Profile backup is not supported in this controller mode.".into(),
        ))
    }

    fn restore_backup(&self, _backup: &FullBackup) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Profile restore is not supported in this controller mode.".into(),
        ))
    }

    fn reboot_into_uboot(&self) -> Result<(), ControllerError> {
        Err(ControllerError::Unsupported(
            "Firmware updates require a supported USB-C controller in config mode.".into(),
        ))
    }
}

pub trait ControllerDriver: Send + Sync {
    fn descriptor(&self) -> ControllerDescriptor;
    fn matches(&self, device: &DiscoveredDevice) -> bool;
    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError>;
}

pub struct DriverRegistry {
    drivers: Vec<Box<dyn ControllerDriver>>,
}

impl DriverRegistry {
    pub fn new() -> Self {
        Self {
            drivers: Vec::new(),
        }
    }

    pub fn register<D: ControllerDriver + 'static>(&mut self, driver: D) {
        self.drivers.push(Box::new(driver));
    }

    pub fn identify(&self, device: &DiscoveredDevice) -> Option<ControllerDescriptor> {
        self.drivers
            .iter()
            .find(|d| d.matches(device))
            .map(|d| d.descriptor())
    }

    pub fn open_device(
        &self,
        device: &DiscoveredDevice,
    ) -> Result<Arc<dyn ActiveController>, ControllerError> {
        let driver = self
            .drivers
            .iter()
            .find(|d| d.matches(device))
            .ok_or_else(|| {
                ControllerError::Unsupported(format!(
                    "No compatible driver for {} ({:04x}:{:04x})",
                    device.description, device.vid, device.pid
                ))
            })?;
        driver.open(device)
    }

    pub fn supported_controllers(&self) -> Vec<ControllerDescriptor> {
        self.drivers.iter().map(|d| d.descriptor()).collect()
    }
}

impl Default for DriverRegistry {
    fn default() -> Self {
        crate::devices::default_registry()
    }
}
