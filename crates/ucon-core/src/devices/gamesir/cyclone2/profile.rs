//! 680-byte Cyclone 2 Game Profile codec (banks `1..=4` and Shift layer `5`).

use crate::constants::GAME_PROFILE_SIZE;
use serde::{Deserialize, Serialize};

pub const NAME_SIZE: usize = 32;
pub const FUN_RESERVED_SIZE: usize = 17;
pub const MACRO_STEP_COUNT: usize = 30;
pub const CURVE_POINT_COUNT: usize = 5;

pub const MAPPED_BUTTON_NAMES: [&str; 16] = [
    "Up", "Down", "Left", "Right", "LB", "RB", "LS", "RS", "A", "B", "X", "Y", "Home", "View",
    "Menu", "Capture",
];

pub const MOTOR_LEVELS: [u8; 5] = [0, 25, 50, 75, 100];

pub mod report_rate {
    pub const HZ_250: u8 = 0;
    pub const HZ_500: u8 = 1;
    pub const HZ_1000: u8 = 2;

    pub fn label(v: u8) -> &'static str {
        match v {
            HZ_250 => "250 Hz",
            HZ_500 => "500 Hz",
            HZ_1000 => "1000 Hz",
            _ => "Unknown",
        }
    }
}

pub mod curve_type {
    pub const LINEAR: u8 = 0;
    pub const CURVED: u8 = 1;
    pub const S_CURVE: u8 = 2;
    pub const CUSTOM: u8 = 3;

    pub fn label(v: u8) -> &'static str {
        match v {
            LINEAR => "Linear",
            CURVED => "Curved",
            S_CURVE => "S-Curve",
            CUSTOM => "Custom",
            _ => "Custom",
        }
    }
}

pub mod stick_output {
    pub const LEFT_STICK: u8 = 1;
    pub const RIGHT_STICK: u8 = 2;
    pub const KEYS: u8 = 3;
    pub const MOUSE: u8 = 4;

    pub fn label(v: u8) -> &'static str {
        match v {
            LEFT_STICK => "Left Stick",
            RIGHT_STICK => "Right Stick",
            KEYS => "Keyboard Keys",
            MOUSE => "Mouse",
            _ => "Default",
        }
    }
}

pub mod motion_activation {
    pub const OFF: u8 = 0;
    pub const HOLD: u8 = 1;
    pub const TOGGLE: u8 = 2;
    pub const ALWAYS: u8 = 3;

    pub fn label(v: u8) -> &'static str {
        match v {
            OFF => "Off",
            HOLD => "Hold Key",
            TOGGLE => "Toggle Key",
            ALWAYS => "Always On",
            _ => "Off",
        }
    }
}

pub mod hair_trigger_mode {
    pub const RAPID: u8 = 1;
    pub const FIXED: u8 = 2;

    pub fn label(v: u8) -> &'static str {
        match v {
            RAPID => "Rapid (Dynamic)",
            FIXED => "Fixed Point",
            _ => "Fixed Point",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMapping {
    pub turbo_enabled: bool,
    /// 0..=30 Hz.
    pub turbo_speed: u8,
    pub map_enabled: bool,
    /// Up to 3 simultaneous target KeyCodes (0 = empty).
    pub map_to: [u8; 3],
    pub toggle: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub key: u8,
    pub hold_ms: u16,
    /// Delay from start of this step to start of the next step (ms).
    pub delay_ms: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub enabled: bool,
    /// True = Long Press (plays while held), False = Single Press (tap starts/stops).
    pub hold_to_trigger: bool,
    pub loop_enabled: bool,
    pub loop_ms: u16,
    pub steps: Vec<MacroStep>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackButton {
    pub mapping: KeyMapping,
    pub macro_cfg: Macro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deadzone {
    pub enabled: bool,
    pub start: u8,
    pub end: u8,
    pub anti_start: u8,
    pub anti_end: u8,
}

impl Default for Deadzone {
    fn default() -> Self {
        Self {
            enabled: true,
            start: 10,
            end: 100,
            anti_start: 0,
            anti_end: 100,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Curve {
    pub enabled: bool,
    pub curve_type: u8,
    pub curvature: u8,
    /// 5 (input, output) control points in 0..=255.
    pub points: [[u8; 2]; CURVE_POINT_COUNT],
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            enabled: false,
            curve_type: curve_type::LINEAR,
            curvature: 100,
            points: [[0, 0], [64, 64], [128, 128], [192, 192], [255, 255]],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HairTrigger {
    pub enabled: bool,
    /// 1 = Rapid, 2 = Fixed.
    pub mode: u8,
    pub start: u8,
    pub end: u8,
}

impl Default for HairTrigger {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: hair_trigger_mode::RAPID,
            start: 1,
            end: 100,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerConfig {
    pub mapping: KeyMapping,
    pub deadzone: Deadzone,
    pub hair_trigger: HairTrigger,
    pub curve: Curve,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            mapping: KeyMapping::default(),
            deadzone: Deadzone {
                enabled: true,
                start: 5,
                end: 95,
                anti_start: 0,
                anti_end: 100,
            },
            hair_trigger: HairTrigger::default(),
            curve: Curve::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisMapping {
    pub enabled: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    pub axis_ratio: u8,
    pub mouse_dpi: u8,
    pub output: u8,
    pub cross: u8,
    pub up: u8,
    pub down: u8,
    pub left: u8,
    pub right: u8,
    pub outline: u8,
}

impl AxisMapping {
    pub fn for_output(output: u8) -> Self {
        Self {
            enabled: false,
            flip_x: false,
            flip_y: false,
            axis_ratio: 50,
            mouse_dpi: 50,
            output,
            cross: 0,
            up: 0,
            down: 0,
            left: 0,
            right: 0,
            outline: 0,
        }
    }
}

impl Default for AxisMapping {
    fn default() -> Self {
        Self::for_output(stick_output::LEFT_STICK)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickConfig {
    pub enabled: bool,
    /// 0 = Radial, non-zero = Raw (square).
    pub square: u8,
    pub deadzone: Deadzone,
    pub curve: Curve,
    pub map: AxisMapping,
}

impl StickConfig {
    pub fn for_output(output: u8) -> Self {
        Self {
            enabled: true,
            square: 0,
            deadzone: Deadzone::default(),
            curve: Curve::default(),
            map: AxisMapping::for_output(output),
        }
    }
}

impl Default for StickConfig {
    fn default() -> Self {
        Self::for_output(stick_output::LEFT_STICK)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotionConfig {
    pub activation: u8,
    pub activation_key: u8,
    /// bit 0 = Roll, bit 1 = Yaw.
    pub active_axis: u8,
    pub deadzone: Deadzone,
    pub curve: Curve,
    pub map: AxisMapping,
}

impl MotionConfig {
    pub fn for_output(output: u8) -> Self {
        Self {
            activation: motion_activation::OFF,
            activation_key: 0,
            active_axis: 2,
            deadzone: Deadzone::default(),
            curve: Curve::default(),
            map: AxisMapping::for_output(output),
        }
    }
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self::for_output(stick_output::RIGHT_STICK)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotorsConfig {
    pub left: u8,
    pub right: u8,
    pub left_trigger: u8,
    pub right_trigger: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioConfig {
    pub enabled: bool,
    pub volume: u8,
    pub mixer: u8,
    pub mic_mute: u8,
    pub mic_sensitivity: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftConfig {
    pub enabled: bool,
    pub value: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunData {
    pub motors: MotorsConfig,
    pub audio: AudioConfig,
    pub shift: ShiftConfig,
    pub dpad_diagonal_lock: bool,
    pub xinput_abxy_swap: bool,
    pub switch_abxy_swap: bool,
    pub report_rate: u8,
    pub reserved: [u8; FUN_RESERVED_SIZE],
}

impl Default for FunData {
    fn default() -> Self {
        Self {
            motors: MotorsConfig {
                left: 75,
                right: 75,
                left_trigger: 75,
                right_trigger: 75,
            },
            audio: AudioConfig::default(),
            shift: ShiftConfig::default(),
            dpad_diagonal_lock: false,
            xinput_abxy_swap: false,
            switch_abxy_swap: false,
            report_rate: report_rate::HZ_1000,
            reserved: [0u8; FUN_RESERVED_SIZE],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProfile {
    pub name: String,
    pub fun: FunData,
    /// Order matches `MAPPED_BUTTON_NAMES`.
    pub buttons: [KeyMapping; 16],
    pub l4: BackButton,
    pub r4: BackButton,
    pub lt: TriggerConfig,
    pub rt: TriggerConfig,
    pub left_stick: StickConfig,
    pub right_stick: StickConfig,
    pub gyro_aim: MotionConfig,
    pub gyro_tilt: MotionConfig,
}

/// Section selector for resetting part or all of a [`GameProfile`] to factory defaults,
/// matching official GameSir Connect's per-page and full-profile reset behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileResetSection {
    #[default]
    All,
    General,
    Mapping,
    Sticks,
    Triggers,
    Motion,
}

impl ProfileResetSection {
    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "all" => Some(Self::All),
            "general" | "motors" | "basicinfo" => Some(Self::General),
            "mapping" | "buttons" | "macros" => Some(Self::Mapping),
            "sticks" => Some(Self::Sticks),
            "triggers" => Some(Self::Triggers),
            "motion" | "gyro" => Some(Self::Motion),
            _ => None,
        }
    }
}

impl GameProfile {
    /// Clean Cyclone 2 factory defaults matching official GameSir Connect (`proxyC2`).
    pub fn factory_default() -> Self {
        Self {
            name: String::new(),
            fun: FunData::default(),
            buttons: std::array::from_fn(|_| KeyMapping::default()),
            l4: BackButton::default(),
            r4: BackButton::default(),
            lt: TriggerConfig::default(),
            rt: TriggerConfig::default(),
            left_stick: StickConfig::for_output(stick_output::LEFT_STICK),
            right_stick: StickConfig::for_output(stick_output::RIGHT_STICK),
            gyro_aim: MotionConfig::for_output(stick_output::LEFT_STICK),
            gyro_tilt: MotionConfig::for_output(stick_output::RIGHT_STICK),
        }
    }

    /// Reset either a single page/section or the entire profile to factory defaults.
    pub fn reset_section(&mut self, section: ProfileResetSection) {
        let def = Self::factory_default();
        match section {
            ProfileResetSection::All => *self = def,
            ProfileResetSection::General => {
                self.fun = def.fun;
            }
            ProfileResetSection::Mapping => {
                self.buttons = def.buttons;
                self.l4 = def.l4;
                self.r4 = def.r4;
                self.lt.mapping = def.lt.mapping;
                self.rt.mapping = def.rt.mapping;
            }
            ProfileResetSection::Sticks => {
                self.left_stick = def.left_stick;
                self.right_stick = def.right_stick;
            }
            ProfileResetSection::Triggers => {
                self.lt.deadzone = def.lt.deadzone;
                self.lt.hair_trigger = def.lt.hair_trigger;
                self.lt.curve = def.lt.curve;
                self.rt.deadzone = def.rt.deadzone;
                self.rt.hair_trigger = def.rt.hair_trigger;
                self.rt.curve = def.rt.curve;
            }
            ProfileResetSection::Motion => {
                self.gyro_aim = def.gyro_aim;
                self.gyro_tilt = def.gyro_tilt;
            }
        }
    }
}

impl Default for GameProfile {
    fn default() -> Self {
        Self::factory_default()
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn u8(&mut self) -> u8 {
        let v = self.buf[self.pos];
        self.pos += 1;
        v
    }
    fn flag(&mut self) -> bool {
        (self.u8() & 1) != 0
    }
    fn u16be(&mut self) -> u16 {
        let hi = self.u8();
        let lo = self.u8();
        u16::from_be_bytes([hi, lo])
    }
    fn slice(&mut self, n: usize) -> &'a [u8] {
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        s
    }
}

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(GAME_PROFILE_SIZE),
        }
    }
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    fn flag(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }
    fn u16be(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }
    fn bytes_padded(&mut self, data: &[u8], len: usize) {
        let n = data.len().min(len);
        self.buf.extend_from_slice(&data[..n]);
        self.buf.resize(self.buf.len() + (len - n), 0);
    }
}

const MACRO_FLAG_ENABLED: u8 = 1;
const MACRO_FLAG_HOLD: u8 = 2;
const MACRO_FLAG_LOOP: u8 = 4;
const HAIR_TRIGGER_ON: u8 = 0x80;
const HAIR_TRIGGER_MODE_MASK: u8 = 0x03;

fn read_key_mapping(r: &mut Reader<'_>) -> KeyMapping {
    let turbo_enabled = r.flag();
    let turbo_speed = r.u8();
    let map_enabled = r.flag();
    let map_to = [r.u8(), r.u8(), r.u8()];
    let toggle = r.flag();
    KeyMapping {
        turbo_enabled,
        turbo_speed,
        map_enabled,
        map_to,
        toggle,
    }
}

fn write_key_mapping(w: &mut Writer, k: &KeyMapping) {
    w.flag(k.turbo_enabled);
    w.u8(k.turbo_speed.min(30));
    w.flag(k.map_enabled);
    w.bytes_padded(&k.map_to, 3);
    w.flag(k.toggle);
}

fn read_macro(r: &mut Reader<'_>) -> Macro {
    let flags = r.u8();
    let loop_ms = r.u16be();
    let step_count = (r.u8() as usize).min(MACRO_STEP_COUNT);
    let mut steps = Vec::with_capacity(step_count);
    for i in 0..MACRO_STEP_COUNT {
        let key = r.u8();
        let hold_ms = r.u16be();
        let delay_ms = if i < MACRO_STEP_COUNT - 1 {
            r.u16be()
        } else {
            0
        };
        if i < step_count {
            steps.push(MacroStep {
                key,
                hold_ms,
                delay_ms,
            });
        }
    }
    Macro {
        enabled: (flags & MACRO_FLAG_ENABLED) != 0,
        hold_to_trigger: (flags & MACRO_FLAG_HOLD) != 0,
        loop_enabled: (flags & MACRO_FLAG_LOOP) != 0,
        loop_ms,
        steps,
    }
}

fn write_macro(w: &mut Writer, m: &Macro) {
    let flags = (if m.enabled { MACRO_FLAG_ENABLED } else { 0 })
        | (if m.hold_to_trigger { MACRO_FLAG_HOLD } else { 0 })
        | (if m.loop_enabled { MACRO_FLAG_LOOP } else { 0 });
    let count = m.steps.len().min(MACRO_STEP_COUNT);
    w.u8(flags);
    w.u16be(m.loop_ms);
    w.u8(count as u8);
    for i in 0..MACRO_STEP_COUNT {
        let step = m.steps.get(i).copied().unwrap_or_default();
        w.u8(step.key);
        w.u16be(step.hold_ms);
        if i < MACRO_STEP_COUNT - 1 {
            w.u16be(step.delay_ms);
        }
    }
}

fn read_deadzone(r: &mut Reader<'_>) -> Deadzone {
    Deadzone {
        enabled: r.flag(),
        start: r.u8(),
        end: r.u8(),
        anti_start: r.u8(),
        anti_end: r.u8(),
    }
}

fn write_deadzone(w: &mut Writer, d: &Deadzone) {
    w.flag(d.enabled);
    w.u8(d.start.min(100));
    w.u8(d.end.min(100));
    w.u8(d.anti_start.min(100));
    w.u8(d.anti_end.min(100));
}

fn read_curve(r: &mut Reader<'_>) -> Curve {
    let enabled = r.flag();
    let curve_type = r.u8();
    let curvature = r.u8();
    let points = std::array::from_fn(|_| [r.u8(), r.u8()]);
    Curve {
        enabled,
        curve_type,
        curvature,
        points,
    }
}

fn write_curve(w: &mut Writer, c: &Curve) {
    w.flag(c.enabled);
    w.u8(c.curve_type);
    w.u8(c.curvature.min(100));
    for pt in c.points {
        w.u8(pt[0]);
        w.u8(pt[1]);
    }
}

fn read_trigger(r: &mut Reader<'_>) -> TriggerConfig {
    let turbo_enabled = r.flag();
    let turbo_speed = r.u8();
    let deadzone = read_deadzone(r);
    let map_enabled = r.flag();
    let map_to = [r.u8(), r.u8(), r.u8()];
    let toggle = r.flag();
    let status = r.u8();
    let hair_trigger = HairTrigger {
        enabled: (status & HAIR_TRIGGER_ON) != 0,
        mode: status & HAIR_TRIGGER_MODE_MASK,
        start: r.u8(),
        end: r.u8(),
    };
    let curve = read_curve(r);
    TriggerConfig {
        mapping: KeyMapping {
            turbo_enabled,
            turbo_speed,
            map_enabled,
            map_to,
            toggle,
        },
        deadzone,
        hair_trigger,
        curve,
    }
}

fn write_trigger(w: &mut Writer, t: &TriggerConfig) {
    w.flag(t.mapping.turbo_enabled);
    w.u8(t.mapping.turbo_speed.min(30));
    write_deadzone(w, &t.deadzone);
    w.flag(t.mapping.map_enabled);
    w.bytes_padded(&t.mapping.map_to, 3);
    w.flag(t.mapping.toggle);
    let status = (if t.hair_trigger.enabled {
        HAIR_TRIGGER_ON
    } else {
        0
    }) | (t.hair_trigger.mode & HAIR_TRIGGER_MODE_MASK);
    w.u8(status);
    w.u8(t.hair_trigger.start.clamp(1, 100));
    w.u8(t.hair_trigger.end.clamp(1, 100));
    write_curve(w, &t.curve);
}

fn read_axis_mapping(r: &mut Reader<'_>) -> AxisMapping {
    AxisMapping {
        enabled: r.flag(),
        flip_x: r.flag(),
        flip_y: r.flag(),
        axis_ratio: r.u8(),
        mouse_dpi: r.u8(),
        output: r.u8(),
        cross: r.u8(),
        up: r.u8(),
        down: r.u8(),
        left: r.u8(),
        right: r.u8(),
        outline: r.u8(),
    }
}

fn write_axis_mapping(w: &mut Writer, m: &AxisMapping) {
    w.flag(m.enabled);
    w.flag(m.flip_x);
    w.flag(m.flip_y);
    w.u8(m.axis_ratio);
    w.u8(m.mouse_dpi);
    w.u8(m.output);
    w.u8(m.cross);
    w.u8(m.up);
    w.u8(m.down);
    w.u8(m.left);
    w.u8(m.right);
    w.u8(m.outline);
}

fn read_stick(r: &mut Reader<'_>) -> StickConfig {
    StickConfig {
        enabled: r.flag(),
        square: r.u8(),
        deadzone: read_deadzone(r),
        curve: read_curve(r),
        map: read_axis_mapping(r),
    }
}

fn write_stick(w: &mut Writer, s: &StickConfig) {
    w.flag(s.enabled);
    w.u8(s.square);
    write_deadzone(w, &s.deadzone);
    write_curve(w, &s.curve);
    write_axis_mapping(w, &s.map);
}

fn read_motion(r: &mut Reader<'_>) -> MotionConfig {
    MotionConfig {
        activation: r.u8(),
        activation_key: r.u8(),
        active_axis: r.u8(),
        deadzone: read_deadzone(r),
        curve: read_curve(r),
        map: read_axis_mapping(r),
    }
}

fn write_motion(w: &mut Writer, m: &MotionConfig) {
    w.u8(m.activation);
    w.u8(m.activation_key);
    w.u8(m.active_axis);
    write_deadzone(w, &m.deadzone);
    write_curve(w, &m.curve);
    write_axis_mapping(w, &m.map);
}

pub fn decode_game_profile(bytes: &[u8]) -> Result<GameProfile, String> {
    if bytes.len() != GAME_PROFILE_SIZE {
        return Err(format!(
            "game profile must be {GAME_PROFILE_SIZE} bytes, got {}",
            bytes.len()
        ));
    }
    let mut r = Reader::new(bytes);

    let name_raw = r.slice(NAME_SIZE);
    let name_end = name_raw.iter().position(|&b| b == 0).unwrap_or(NAME_SIZE);
    let name = String::from_utf8_lossy(&name_raw[..name_end])
        .trim()
        .to_string();

    let motors = MotorsConfig {
        left: r.u8(),
        right: r.u8(),
        left_trigger: r.u8(),
        right_trigger: r.u8(),
    };
    let audio = AudioConfig {
        enabled: r.flag(),
        volume: r.u8(),
        mixer: r.u8(),
        mic_mute: r.u8(),
        mic_sensitivity: r.u8(),
    };
    let shift = ShiftConfig {
        enabled: r.flag(),
        value: r.u8(),
    };
    let dpad_diagonal_lock = r.flag();
    let xinput_abxy_swap = r.flag();
    let switch_abxy_swap = r.flag();
    let report_rate = r.u8();
    let mut reserved = [0u8; FUN_RESERVED_SIZE];
    reserved.copy_from_slice(r.slice(FUN_RESERVED_SIZE));

    let fun = FunData {
        motors,
        audio,
        shift,
        dpad_diagonal_lock,
        xinput_abxy_swap,
        switch_abxy_swap,
        report_rate,
        reserved,
    };

    let buttons = std::array::from_fn(|_| read_key_mapping(&mut r));
    let l4 = BackButton {
        mapping: read_key_mapping(&mut r),
        macro_cfg: read_macro(&mut r),
    };
    let r4 = BackButton {
        mapping: read_key_mapping(&mut r),
        macro_cfg: read_macro(&mut r),
    };
    let lt = read_trigger(&mut r);
    let rt = read_trigger(&mut r);
    let left_stick = read_stick(&mut r);
    let right_stick = read_stick(&mut r);
    let gyro_aim = read_motion(&mut r);
    let gyro_tilt = read_motion(&mut r);

    debug_assert_eq!(r.pos, GAME_PROFILE_SIZE);

    Ok(GameProfile {
        name,
        fun,
        buttons,
        l4,
        r4,
        lt,
        rt,
        left_stick,
        right_stick,
        gyro_aim,
        gyro_tilt,
    })
}

pub fn encode_game_profile(p: &GameProfile) -> [u8; GAME_PROFILE_SIZE] {
    let mut w = Writer::new();

    let name_bytes = p.name.as_bytes();
    let clamped_len = name_bytes.len().min(NAME_SIZE - 1);
    w.bytes_padded(&name_bytes[..clamped_len], NAME_SIZE);

    w.u8(p.fun.motors.left);
    w.u8(p.fun.motors.right);
    w.u8(p.fun.motors.left_trigger);
    w.u8(p.fun.motors.right_trigger);
    w.flag(p.fun.audio.enabled);
    w.u8(p.fun.audio.volume);
    w.u8(p.fun.audio.mixer);
    w.u8(p.fun.audio.mic_mute);
    w.u8(p.fun.audio.mic_sensitivity);
    w.flag(p.fun.shift.enabled);
    w.u8(p.fun.shift.value);
    w.flag(p.fun.dpad_diagonal_lock);
    w.flag(p.fun.xinput_abxy_swap);
    w.flag(p.fun.switch_abxy_swap);
    w.u8(p.fun.report_rate);
    w.bytes_padded(&p.fun.reserved, FUN_RESERVED_SIZE);

    for b in &p.buttons {
        write_key_mapping(&mut w, b);
    }
    write_key_mapping(&mut w, &p.l4.mapping);
    write_macro(&mut w, &p.l4.macro_cfg);
    write_key_mapping(&mut w, &p.r4.mapping);
    write_macro(&mut w, &p.r4.macro_cfg);
    write_trigger(&mut w, &p.lt);
    write_trigger(&mut w, &p.rt);
    write_stick(&mut w, &p.left_stick);
    write_stick(&mut w, &p.right_stick);
    write_motion(&mut w, &p.gyro_aim);
    write_motion(&mut w, &p.gyro_tilt);

    assert_eq!(w.buf.len(), GAME_PROFILE_SIZE);
    let mut out = [0u8; GAME_PROFILE_SIZE];
    out.copy_from_slice(&w.buf);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_game_profile() {
        let mut p = GameProfile {
            name: "FPS Pro".into(),
            ..Default::default()
        };
        p.fun.report_rate = report_rate::HZ_1000;
        p.fun.xinput_abxy_swap = true;
        p.buttons[8].map_enabled = true;
        p.buttons[8].map_to = [10, 0, 0];
        p.l4.macro_cfg.enabled = true;
        p.l4.macro_cfg.hold_to_trigger = true;
        p.l4.macro_cfg.steps = vec![
            MacroStep { key: 9, hold_ms: 40, delay_ms: 80 },
            MacroStep { key: 10, hold_ms: 50, delay_ms: 0 },
        ];
        p.lt.hair_trigger = HairTrigger {
            enabled: true,
            mode: hair_trigger_mode::RAPID,
            start: 15,
            end: 20,
        };
        let encoded = encode_game_profile(&p);
        assert_eq!(encoded.len(), GAME_PROFILE_SIZE);
        let decoded = decode_game_profile(&encoded).expect("decode");
        assert_eq!(p, decoded);
    }

    #[test]
    fn factory_default_and_section_reset_preserve_other_sections() {
        let mut p = GameProfile::factory_default();
        assert!(p.left_stick.enabled);
        assert!(p.right_stick.enabled);
        assert_eq!(p.left_stick.map.output, stick_output::LEFT_STICK);
        assert_eq!(p.right_stick.map.output, stick_output::RIGHT_STICK);
        assert_eq!(p.lt.deadzone.start, 5);
        assert_eq!(p.lt.deadzone.end, 95);
        assert_eq!(p.fun.motors.left, 75);

        p.fun.xinput_abxy_swap = true;
        p.left_stick.deadzone.start = 25;
        p.buttons[8].map_enabled = true;
        p.buttons[8].map_to = [10, 0, 0];

        p.reset_section(ProfileResetSection::Sticks);
        assert_eq!(p.left_stick.deadzone.start, 10);
        assert!(p.fun.xinput_abxy_swap);
        assert!(p.buttons[8].map_enabled);

        p.reset_section(ProfileResetSection::All);
        assert!(!p.fun.xinput_abxy_swap);
        assert!(!p.buttons[8].map_enabled);
        assert!(p.left_stick.enabled);
    }
}
