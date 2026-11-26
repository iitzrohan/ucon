//! Live telemetry report (`0x12`) parser for the GameSir Cyclone 2.

use crate::constants::STATE_REPORT_ID;
use crate::lighting::Rgb;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hat {
    #[default]
    Neutral,
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
}

impl Hat {
    pub fn from_nibble(n: u8) -> Self {
        match n & 0x0F {
            0 => Self::Up,
            1 => Self::UpRight,
            2 => Self::Right,
            3 => Self::DownRight,
            4 => Self::Down,
            5 => Self::DownLeft,
            6 => Self::Left,
            7 => Self::UpLeft,
            _ => Self::Neutral,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "—",
            Self::Up => "↑",
            Self::UpRight => "↗",
            Self::Right => "→",
            Self::DownRight => "↘",
            Self::Down => "↓",
            Self::DownLeft => "↙",
            Self::Left => "←",
            Self::UpLeft => "↖",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StickPos {
    /// Raw byte (0..=255, center 128).
    pub raw_x: u8,
    pub raw_y: u8,
    /// Normalized -1.0..=1.0.
    pub x: f32,
    pub y: f32,
}

impl StickPos {
    pub fn from_raw(raw_x: u8, raw_y: u8) -> Self {
        Self {
            raw_x,
            raw_y,
            x: normalize_axis(raw_x),
            y: normalize_axis(raw_y),
        }
    }
}

fn normalize_axis(v: u8) -> f32 {
    let delta = v as i16 - 128;
    let denom = if delta > 0 { 127.0 } else { 128.0 };
    (delta as f32 / denom).clamp(-1.0, 1.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buttons {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub lt: bool,
    pub rt: bool,
    pub view: bool,
    pub menu: bool,
    pub ls: bool,
    pub rs: bool,
    pub home: bool,
    pub capture: bool,
    pub l4: bool,
    pub r4: bool,
    pub m: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imu {
    pub counter: u8,
    pub gyro: Vec3,
    pub accel: Vec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub left_stick: StickPos,
    pub right_stick: StickPos,
    pub hat: Hat,
    pub buttons: Buttons,
    pub left_trigger: u8,
    pub right_trigger: u8,
}

/// Live LED colors as reported in `0x12` (order: Home, LowerLeft, LowerRight, UpperLeft, UpperRight).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveLeds {
    pub home: Rgb,
    pub lower_left: Rgb,
    pub lower_right: Rgb,
    pub upper_left: Rgb,
    pub upper_right: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroRecordTarget {
    L4,
    R4,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cyclone2State {
    /// Post-mapping (virtual) inputs.
    pub mapped: Inputs,
    /// Raw physical inputs before profile remapping.
    pub physical: Inputs,
    pub imu: Imu,
    pub charge_state: u8,
    pub battery_level: u8,
    pub light_config_index: u8,
    pub leds: LiveLeds,
    pub macro_recording: bool,
    pub macro_record_target: Option<MacroRecordTarget>,
}

pub type ControllerState = Cyclone2State;

const MIN_STATE_LEN: usize = 63;

fn bit(byte: u8, n: u8) -> bool {
    (byte & (1 << n)) != 0
}

fn parse_inputs(d: &[u8], base: usize) -> Inputs {
    let face = d[base + 4];
    let shoulders = d[base + 5];
    let system = d[base + 6];
    let back = d[60];
    Inputs {
        left_stick: StickPos::from_raw(d[base], d[base + 1]),
        right_stick: StickPos::from_raw(d[base + 2], d[base + 3]),
        hat: Hat::from_nibble(face),
        buttons: Buttons {
            x: bit(face, 4),
            a: bit(face, 5),
            b: bit(face, 6),
            y: bit(face, 7),
            lb: bit(shoulders, 0),
            rb: bit(shoulders, 1),
            lt: bit(shoulders, 2),
            rt: bit(shoulders, 3),
            view: bit(shoulders, 4),
            menu: bit(shoulders, 5),
            ls: bit(shoulders, 6),
            rs: bit(shoulders, 7),
            home: bit(system, 0),
            capture: bit(system, 1),
            l4: bit(back, 3),
            r4: bit(back, 4),
            m: bit(back, 5),
        },
        left_trigger: d[base + 7],
        right_trigger: d[base + 8],
    }
}

pub fn parse_state(d: &[u8]) -> Option<Cyclone2State> {
    if d.len() < MIN_STATE_LEN || d[0] != STATE_REPORT_ID {
        return None;
    }
    let vec3 = |off: usize| Vec3 {
        x: i16::from_le_bytes([d[off], d[off + 1]]),
        y: i16::from_le_bytes([d[off + 2], d[off + 3]]),
        z: i16::from_le_bytes([d[off + 4], d[off + 5]]),
    };
    let rgb = |off: usize| Rgb::new(d[off], d[off + 1], d[off + 2]);
    let macro_byte = d[53];
    let macro_record_target = if bit(macro_byte, 4) {
        Some(MacroRecordTarget::L4)
    } else if bit(macro_byte, 5) {
        Some(MacroRecordTarget::R4)
    } else {
        None
    };

    Some(Cyclone2State {
        mapped: parse_inputs(d, 1),
        physical: parse_inputs(d, 54),
        imu: Imu {
            counter: d[11],
            gyro: vec3(13),
            accel: vec3(19),
        },
        charge_state: d[35],
        battery_level: d[36],
        light_config_index: d[37],
        leds: LiveLeds {
            home: rgb(38),
            lower_left: rgb(41),
            lower_right: rgb(44),
            upper_left: rgb(47),
            upper_right: rgb(50),
        },
        macro_recording: bit(macro_byte, 0) || bit(macro_byte, 1),
        macro_record_target,
    })
}
