//! GameSir Cyclone 2 driver (Wired XInput, 2.4 GHz Dongle, DualShock 4 USB/BT, DirectInput USB/BT).

pub mod constants;
pub mod controller;
pub mod keycodes;
pub mod lighting;
pub mod profile;
pub mod protocol;
pub mod state;

use crate::controller::{ControllerError, Cyclone2, FullBackup};
use crate::driver::{
    ActiveController, ConnectionBus, ControllerCapabilities, ControllerDescriptor,
    ControllerDriver, ControllerVendor,
};
use crate::lighting::LightProfile;
use crate::profile::{GameProfile, ProfileResetSection};
use crate::protocol::{FirmwareVersion, MacroRecordState, MacroTarget, ProfileChange};
use crate::state::ControllerState;
use crate::transport::DiscoveredDevice;
use constants::{CONFIG_USAGE_PAGE, CYCLONE2_CONFIG_PIDS, GAMESIR_VID};
use std::sync::Arc;
use std::time::Duration;

pub struct Cyclone2Driver;

impl ControllerDriver for Cyclone2Driver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "gamesir.cyclone2",
            vendor: ControllerVendor::GameSir,
            model_name: "GameSir Cyclone 2",
            config_usage_page: Some(CONFIG_USAGE_PAGE),
            capabilities: ControllerCapabilities {
                profiles: true,
                lighting: true,
                rumble: true,
                gyro: true,
                macros: true,
                calibration: true,
                firmware_update: true,
                back_buttons_telemetry: true,
            },
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        if device.vid == GAMESIR_VID && CYCLONE2_CONFIG_PIDS.contains(&device.pid) {
            return true;
        }
        if device.usage_pages.contains(&CONFIG_USAGE_PAGE) {
            return device.vid == GAMESIR_VID
                || (device.vid == 0x054C && device.pid == 0x09CC)
                || device.product.to_ascii_lowercase().contains("cyclone");
        }
        false
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(Cyclone2::connect_device(device)?))
    }
}

impl ActiveController for Cyclone2 {
    fn driver_id(&self) -> &'static str {
        "gamesir.cyclone2"
    }

    fn capabilities(&self) -> ControllerCapabilities {
        let wired = matches!(
            self.device_info().bus,
            ConnectionBus::UsbDirect | ConnectionBus::UsbHid
        );
        ControllerCapabilities {
            profiles: true,
            lighting: true,
            rumble: true,
            gyro: true,
            macros: true,
            calibration: true,
            firmware_update: wired,
            back_buttons_telemetry: true,
        }
    }

    fn device_info(&self) -> &DiscoveredDevice {
        Cyclone2::device_info(self)
    }

    fn is_connected(&self) -> bool {
        Cyclone2::is_connected(self)
    }

    fn last_error(&self) -> Option<String> {
        Cyclone2::last_error(self)
    }

    fn latest_state(&self) -> Option<ControllerState> {
        Cyclone2::latest_state(self)
    }

    fn wait_for_state(&self, timeout: Duration) -> Option<ControllerState> {
        Cyclone2::wait_for_state(self, timeout)
    }

    fn state_packet_count(&self) -> u64 {
        Cyclone2::state_packet_count(self)
    }

    fn take_profile_changes(&self) -> Vec<ProfileChange> {
        Cyclone2::take_profile_changes(self)
    }

    fn read_firmware_version(&self) -> Result<FirmwareVersion, ControllerError> {
        Cyclone2::read_firmware_version(self)
    }

    fn read_current_profile(&self) -> Result<u8, ControllerError> {
        Cyclone2::read_current_profile(self)
    }

    fn switch_profile(&self, num: u8) -> Result<(), ControllerError> {
        Cyclone2::switch_profile(self, num)
    }

    fn read_game_profile(&self, num: u8) -> Result<GameProfile, ControllerError> {
        Cyclone2::read_game_profile(self, num)
    }

    fn write_game_profile(&self, num: u8, profile: &GameProfile) -> Result<bool, ControllerError> {
        Cyclone2::write_game_profile(self, num, profile)
    }

    fn reset_game_profile(
        &self,
        num: u8,
        section: ProfileResetSection,
    ) -> Result<GameProfile, ControllerError> {
        Cyclone2::reset_game_profile(self, num, section)
    }

    fn read_light_profile(&self) -> Result<LightProfile, ControllerError> {
        Cyclone2::read_light_profile(self)
    }

    fn write_light_profile(&self, profile: &LightProfile) -> Result<bool, ControllerError> {
        Cyclone2::write_light_profile(self, profile)
    }

    fn reset_light_profile(&self) -> Result<LightProfile, ControllerError> {
        Cyclone2::reset_light_profile(self)
    }

    fn play_lights(&self) -> Result<(), ControllerError> {
        Cyclone2::play_lights(self)
    }

    fn show_light_frame(&self, frame_index: u8) -> Result<(), ControllerError> {
        Cyclone2::show_light_frame(self, frame_index)
    }

    fn vibrate(&self, left: u8, right: u8) -> Result<(), ControllerError> {
        Cyclone2::vibrate(self, left, right)
    }

    fn vibrate_pulse(&self, left: u8, right: u8, duration_ms: u64) -> Result<(), ControllerError> {
        Cyclone2::vibrate_pulse(self, left, right, duration_ms)
    }

    fn set_test_mode(&self, enabled: bool) -> Result<(), ControllerError> {
        Cyclone2::set_test_mode(self, enabled)
    }

    fn set_macro_recording(
        &self,
        target: MacroTarget,
        state: MacroRecordState,
    ) -> Result<(), ControllerError> {
        Cyclone2::set_macro_recording(self, target, state)
    }

    fn set_calibration_state(&self, state: u8) -> Result<(), ControllerError> {
        Cyclone2::set_calibration_state(self, state)
    }

    fn export_backup(&self) -> Result<FullBackup, ControllerError> {
        Cyclone2::export_backup(self)
    }

    fn restore_backup(&self, backup: &FullBackup) -> Result<(), ControllerError> {
        Cyclone2::restore_backup(self, backup)
    }

    fn reboot_into_uboot(&self) -> Result<(), ControllerError> {
        Cyclone2::reboot_into_uboot(self)
    }
}
