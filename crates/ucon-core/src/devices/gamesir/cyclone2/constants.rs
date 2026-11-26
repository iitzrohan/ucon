//! USB identifiers, HID report IDs, command opcodes, and profile bank constants
//! for the GameSir Cyclone 2 controller.

pub const GAMESIR_VID: u16 = 0x3537;
pub const JIELI_UBOOT_VID: u16 = 0x4C4A;
pub const JIELI_BR23_UBOOT_PID: u16 = 0x2342;

/// USB Product IDs used by the GameSir Cyclone 2 across connection modes.
pub const PID_WIRED_FW3: u16 = 0x1053;
pub const PID_WIRED_FW1: u16 = 0x101D;
pub const PID_DONGLE_CONNECTED: u16 = 0x100B;
pub const PID_WIRELESS_ALT: u16 = 0x102A;
pub const PID_DONGLE_IDLE: u16 = 0x0575;

pub const CYCLONE2_CONFIG_PIDS: &[u16] = &[
    PID_WIRED_FW3,
    PID_WIRED_FW1,
    PID_DONGLE_CONNECTED,
    PID_WIRELESS_ALT,
];

pub const CONFIG_USAGE_PAGE: u16 = 0xFFF0;

/// HID report IDs on the vendor configuration interface.
pub const OUTPUT_REPORT_ID: u8 = 0x0F;
pub const RESPONSE_REPORT_ID: u8 = 0x10;
pub const STATE_REPORT_ID: u8 = 0x12;

pub const PACKET_SIZE: usize = 64;
/// Maximum payload bytes per profile read/write chunk (64 - 6 header bytes).
pub const CHUNK_SIZE: usize = 58;

pub const GAME_PROFILE_SIZE: usize = 680;
pub const LIGHT_PROFILE_SIZE: usize = 635;

/// Profile bank numbers.
pub mod profile_id {
    pub const P1: u8 = 1;
    pub const P2: u8 = 2;
    pub const P3: u8 = 3;
    pub const P4: u8 = 4;
    pub const SHIFT: u8 = 5;
    pub const LIGHT: u8 = 32;
    pub const CURRENT_NOTIFY: u8 = 48;
}

/// Command opcodes carried in byte 1 of `0x0F` / `0x10` reports.
pub mod cmd {
    pub const ENTER_PROFILE_CONFIG: u8 = 0x01;
    pub const EXIT_PROFILE_CONFIG: u8 = 0x02;
    pub const WRITE_PROFILE: u8 = 0x03;
    pub const READ_PROFILE: u8 = 0x04;
    pub const READ_PROFILE_ACK: u8 = 0x05;
    pub const ACK: u8 = 0x06;
    pub const SWITCH_PROFILE: u8 = 0x07;
    pub const WRITE_PROFILE_TO_EEPROM: u8 = 0x08;
    pub const READ_FW_VERSION: u8 = 0x09;
    pub const READ_FW_VERSION_ACK: u8 = 0x0A;
    pub const READ_CURRENT_PROFILE: u8 = 0x0B;
    pub const READ_CURRENT_PROFILE_ACK: u8 = 0x0C;
    pub const LIGHT_STATUS: u8 = 0x0D;
    pub const READ_RGB_ACK: u8 = 0x0E;
    pub const PROFILE_CHANGED: u8 = 0x0F;
    pub const REFRESH_PROFILE: u8 = 0x10;
    pub const REFRESH_PROFILE_ACK: u8 = 0x11;
    pub const WRITE_EEPROM: u8 = 0x12;
    pub const WRITE_EEPROM_ACK: u8 = 0x13;
    pub const READ_EEPROM: u8 = 0x14;
    pub const READ_EEPROM_ACK: u8 = 0x15;
    pub const MACRO_RECORD: u8 = 0x16;
    pub const QUICK_UPDATE: u8 = 0x17;
    pub const VIBRATE: u8 = 0x20;
    pub const DOWNLOAD: u8 = 0xF0;
    pub const DOWNLOAD_ACK: u8 = 0xF1;
    pub const HEARTBEAT: u8 = 0xF2;
    pub const READ_KEY_STATUS: u8 = 0xF3;
    pub const READ_KEY_STATUS_ACK: u8 = 0xF4;
    pub const REQUEST_UPGRADE: u8 = 0xFC;
    pub const CALIBRATION: u8 = 0xFD;
}

pub fn cmd_name(op: u8) -> &'static str {
    match op {
        cmd::ENTER_PROFILE_CONFIG => "EnterProfileConfig",
        cmd::EXIT_PROFILE_CONFIG => "ExitProfileConfig",
        cmd::WRITE_PROFILE => "WriteProfile",
        cmd::READ_PROFILE => "ReadProfile",
        cmd::READ_PROFILE_ACK => "ReadProfileAck",
        cmd::ACK => "Ack",
        cmd::SWITCH_PROFILE => "SwitchProfile",
        cmd::WRITE_PROFILE_TO_EEPROM => "WriteProfileToEeprom",
        cmd::READ_FW_VERSION => "ReadFwVersion",
        cmd::READ_FW_VERSION_ACK => "ReadFwVersionAck",
        cmd::READ_CURRENT_PROFILE => "ReadCurrentProfile",
        cmd::READ_CURRENT_PROFILE_ACK => "ReadCurrentProfileAck",
        cmd::LIGHT_STATUS => "LightStatus",
        cmd::READ_RGB_ACK => "ReadRgbAck",
        cmd::PROFILE_CHANGED => "ProfileChanged",
        cmd::REFRESH_PROFILE => "RefreshProfile",
        cmd::REFRESH_PROFILE_ACK => "RefreshProfileAck",
        cmd::WRITE_EEPROM => "WriteEeprom",
        cmd::WRITE_EEPROM_ACK => "WriteEepromAck",
        cmd::READ_EEPROM => "ReadEeprom",
        cmd::READ_EEPROM_ACK => "ReadEepromAck",
        cmd::MACRO_RECORD => "MacroRecord",
        cmd::QUICK_UPDATE => "QuickUpdate",
        cmd::VIBRATE => "Vibrate",
        cmd::DOWNLOAD => "Download",
        cmd::DOWNLOAD_ACK => "DownloadAck",
        cmd::HEARTBEAT => "Heartbeat",
        cmd::READ_KEY_STATUS => "ReadKeyStatus",
        cmd::READ_KEY_STATUS_ACK => "ReadKeyStatusAck",
        cmd::REQUEST_UPGRADE => "RequestUpgrade",
        cmd::CALIBRATION => "Calibration",
        _ => "Unknown",
    }
}

pub fn pid_description(pid: u16) -> &'static str {
    match pid {
        PID_WIRED_FW3 => "Cyclone 2 (Wired USB, FW 3.x)",
        PID_WIRED_FW1 => "Cyclone 2 (Wired USB, FW 1.x)",
        PID_DONGLE_CONNECTED => "Cyclone 2 (2.4GHz Dongle, Connected)",
        PID_WIRELESS_ALT => "Cyclone 2 (Wireless)",
        PID_DONGLE_IDLE => "Cyclone 2 (2.4GHz Dongle, Pad Asleep)",
        _ => "Unknown GameSir Device",
    }
}
