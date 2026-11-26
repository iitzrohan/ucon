//! 635-byte Cyclone 2 lighting & power profile (bank `32` / `0x20`) and official presets.

use crate::constants::LIGHT_PROFILE_SIZE;
use serde::{Deserialize, Serialize};

pub const ANIMATION_COUNT: usize = 5;
pub const USER_ANIMATION_COUNT: usize = 4;
pub const CHARGING_ANIMATION_INDEX: usize = 4;
pub const FRAME_COUNT: usize = 8;
pub const MAX_SPEED: u8 = 20;
pub const MAX_BRIGHTNESS: u8 = 100;
pub const STANDBY_PRESETS_MIN: &[u8] = &[0, 1, 5, 10, 20];

const ANIMATION_HEADER_SIZE: usize = 4;
const ZONE_COUNT: usize = 5;
const FRAME_SIZE: usize = ZONE_COUNT * 3;
const ANIMATION_SIZE: usize = ANIMATION_HEADER_SIZE + FRAME_COUNT * FRAME_SIZE; // 124
const TRAILER_OFFSET: usize = 1 + ANIMATION_COUNT * ANIMATION_SIZE; // 621
const RESERVED_SIZE: usize = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if h.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// One keyframe across all 5 LED slots in the Cyclone 2 hardware frame order:
/// `[LowerLeft, LowerRight, UpperLeft (unused on C2), Home, UpperRight (4-LED profile column)]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightFrame {
    pub lower_left: Rgb,
    pub lower_right: Rgb,
    pub upper_left: Rgb,
    pub home: Rgb,
    pub upper_right: Rgb,
}

impl LightFrame {
    pub const fn solid(c: Rgb) -> Self {
        Self {
            lower_left: c,
            lower_right: c,
            upper_left: c,
            home: c,
            upper_right: c,
        }
    }

    fn as_wire_zones(&self) -> [Rgb; 5] {
        [
            self.lower_left,
            self.lower_right,
            self.upper_left,
            self.home,
            self.upper_right,
        ]
    }

    fn from_wire_zones(z: [Rgb; 5]) -> Self {
        Self {
            lower_left: z[0],
            lower_right: z[1],
            upper_left: z[2],
            home: z[3],
            upper_right: z[4],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightAnimation {
    /// 1..=8 active keyframes.
    pub keyframe_count: u8,
    /// Always 5 on Cyclone 2.
    pub effect_count: u8,
    /// 0..=20 (higher = faster; stored inverted as `20 - speed`).
    pub speed: u8,
    /// 0..=100.
    pub brightness: u8,
    pub frames: [LightFrame; FRAME_COUNT],
}

impl Default for LightAnimation {
    fn default() -> Self {
        Self {
            keyframe_count: 1,
            effect_count: 5,
            speed: 10,
            brightness: 100,
            frames: [LightFrame::default(); FRAME_COUNT],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightProfile {
    /// Active user animation slot (0..=3).
    pub active_animation: u8,
    /// 0..=3 = user slots, 4 = charging animation.
    pub animations: [LightAnimation; ANIMATION_COUNT],
    pub audio_reactive: bool,
    pub user_effect_index: u8,
    pub profile_led: Rgb,
    pub raise_to_wake: bool,
    /// Minutes until auto-sleep; 0 = never sleep.
    pub standby_minutes: u8,
    pub reserved: [u8; RESERVED_SIZE],
}

impl LightProfile {
    /// Factory default Cyclone 2 lighting & power profile matching v3.5.6 ROM defaults.
    pub fn factory_default() -> Self {
        let mut charging = LightAnimation {
            keyframe_count: 2,
            effect_count: 5,
            speed: 1,
            brightness: 100,
            frames: [LightFrame::default(); FRAME_COUNT],
        };
        charging.frames[0] = LightFrame {
            lower_left: Rgb::new(0xCC, 0xA3, 0xA3),
            lower_right: Rgb::new(0xCC, 0xA3, 0xA3),
            upper_left: Rgb::new(0xCC, 0xCC, 0xCC),
            home: Rgb::new(0xCC, 0xCC, 0xCC),
            upper_right: Rgb::new(0xCC, 0xCC, 0xCC),
        };
        charging.frames[1] = LightFrame {
            lower_left: Rgb::new(0x66, 0xCC, 0xCC),
            lower_right: Rgb::new(0x66, 0xCC, 0xCC),
            upper_left: Rgb::new(0xCC, 0xCC, 0xCC),
            home: Rgb::new(0xCC, 0xCC, 0xCC),
            upper_right: Rgb::new(0xCC, 0xCC, 0xCC),
        };
        Self {
            active_animation: 0,
            animations: [
                LightPreset::Flow.apply(100),
                LightPreset::Pulse.apply(100),
                LightPreset::Standoff.apply(100),
                LightPreset::Rainbow.apply(100),
                charging,
            ],
            audio_reactive: false,
            user_effect_index: 0,
            profile_led: Rgb::BLACK,
            raise_to_wake: false,
            standby_minutes: 10,
            reserved: [1, 0, 0, 0, 0, 0, 0],
        }
    }
}

impl Default for LightProfile {
    fn default() -> Self {
        Self::factory_default()
    }
}

pub fn encode_speed(speed: u8) -> u8 {
    MAX_SPEED.saturating_sub(speed.min(MAX_SPEED))
}

pub fn decode_speed(byte: u8) -> u8 {
    MAX_SPEED.saturating_sub(byte.min(MAX_SPEED))
}

pub fn decode_light_profile(bytes: &[u8]) -> Result<LightProfile, String> {
    if bytes.len() != LIGHT_PROFILE_SIZE {
        return Err(format!(
            "light profile must be {LIGHT_PROFILE_SIZE} bytes, got {}",
            bytes.len()
        ));
    }
    let rgb_at = |o: usize| Rgb::new(bytes[o], bytes[o + 1], bytes[o + 2]);
    let animations = std::array::from_fn(|a| {
        let base = 1 + a * ANIMATION_SIZE;
        let frames = std::array::from_fn(|f| {
            let fb = base + ANIMATION_HEADER_SIZE + f * FRAME_SIZE;
            LightFrame::from_wire_zones([
                rgb_at(fb),
                rgb_at(fb + 3),
                rgb_at(fb + 6),
                rgb_at(fb + 9),
                rgb_at(fb + 12),
            ])
        });
        LightAnimation {
            keyframe_count: bytes[base].clamp(1, FRAME_COUNT as u8),
            effect_count: bytes[base + 1],
            speed: decode_speed(bytes[base + 2]),
            brightness: bytes[base + 3].min(MAX_BRIGHTNESS),
            frames,
        }
    });
    let mut reserved = [0u8; RESERVED_SIZE];
    reserved.copy_from_slice(&bytes[TRAILER_OFFSET + 7..TRAILER_OFFSET + 7 + RESERVED_SIZE]);

    Ok(LightProfile {
        active_animation: bytes[0].min(3),
        animations,
        audio_reactive: (bytes[TRAILER_OFFSET] & 1) == 1,
        user_effect_index: bytes[TRAILER_OFFSET + 1],
        profile_led: rgb_at(TRAILER_OFFSET + 2),
        raise_to_wake: (bytes[TRAILER_OFFSET + 5] & 1) == 1,
        standby_minutes: bytes[TRAILER_OFFSET + 6],
        reserved,
    })
}

pub fn encode_light_profile(p: &LightProfile) -> [u8; LIGHT_PROFILE_SIZE] {
    let mut out = [0u8; LIGHT_PROFILE_SIZE];
    let put_rgb = |buf: &mut [u8], o: usize, c: Rgb| {
        buf[o] = c.r;
        buf[o + 1] = c.g;
        buf[o + 2] = c.b;
    };

    out[0] = p.active_animation.min(3);
    for (a_idx, anim) in p.animations.iter().enumerate() {
        let base = 1 + a_idx * ANIMATION_SIZE;
        out[base] = anim.keyframe_count.clamp(1, FRAME_COUNT as u8);
        out[base + 1] = if anim.effect_count == 0 { 5 } else { anim.effect_count };
        out[base + 2] = encode_speed(anim.speed);
        out[base + 3] = anim.brightness.min(MAX_BRIGHTNESS);
        for (f_idx, fr) in anim.frames.iter().enumerate() {
            let fb = base + ANIMATION_HEADER_SIZE + f_idx * FRAME_SIZE;
            for (z_idx, c) in fr.as_wire_zones().into_iter().enumerate() {
                put_rgb(&mut out, fb + z_idx * 3, c);
            }
        }
    }

    out[TRAILER_OFFSET] = u8::from(p.audio_reactive);
    out[TRAILER_OFFSET + 1] = p.user_effect_index;
    put_rgb(&mut out, TRAILER_OFFSET + 2, p.profile_led);
    out[TRAILER_OFFSET + 5] = u8::from(p.raise_to_wake);
    out[TRAILER_OFFSET + 6] = p.standby_minutes;
    out[TRAILER_OFFSET + 7..TRAILER_OFFSET + 7 + RESERVED_SIZE].copy_from_slice(&p.reserved);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightPreset {
    Flow,
    Rainbow,
    Pulse,
    Standoff,
    Alarm,
    Off,
}

impl LightPreset {
    pub const ALL: &'static [Self] = &[
        Self::Flow,
        Self::Rainbow,
        Self::Pulse,
        Self::Standoff,
        Self::Alarm,
        Self::Off,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Flow => "Flow",
            Self::Rainbow => "Rainbow",
            Self::Pulse => "Pulse",
            Self::Standoff => "Standoff",
            Self::Alarm => "Alarm",
            Self::Off => "Off",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "flow" => Some(Self::Flow),
            "rainbow" => Some(Self::Rainbow),
            "pulse" => Some(Self::Pulse),
            "standoff" => Some(Self::Standoff),
            "alarm" => Some(Self::Alarm),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn apply(self, brightness: u8) -> LightAnimation {
        let hx = |s: &str| Rgb::from_hex(s).unwrap_or(Rgb::BLACK);
        let mk = |home: &str, ul: &str, ll: &str, lr: &str, ur: &str| LightFrame {
            home: hx(home),
            upper_left: hx(ul),
            lower_left: hx(ll),
            lower_right: hx(lr),
            upper_right: hx(ur),
        };
        let (speed, src): (u8, Vec<LightFrame>) = match self {
            Self::Flow => (
                17,
                vec![
                    mk("#FF0000", "#0000FF", "#00FF00", "#FFFF00", "#FF0000"),
                    mk("#FF8000", "#FF0000", "#0000FF", "#00FF80", "#FFFF00"),
                    mk("#FFFF00", "#FF80FF", "#800080", "#0000FF", "#00FF00"),
                    mk("#14FF01", "#808000", "#FF0000", "#FF0000", "#0000FF"),
                    mk("#000FFF", "#008000", "#FF0000", "#808000", "#FF0080"),
                ],
            ),
            Self::Rainbow => (
                10,
                [
                    "#FF0000", "#FFA500", "#FFFF00", "#00FF00", "#00FFFF", "#0000FF", "#FF00FF",
                    "#FF0000",
                ]
                .into_iter()
                .map(|c| LightFrame::solid(hx(c)))
                .collect(),
            ),
            Self::Pulse => (
                5,
                vec![
                    mk("#FF00C8", "#FF0000", "#8000FF", "#8000FF", "#FF0000"),
                    mk("#0080FF", "#000000", "#0080FF", "#0080FF", "#000000"),
                ],
            ),
            Self::Standoff => (
                10,
                vec![mk("#FFFFFF", "#00B3FF", "#0040FF", "#FF0500", "#FF0500")],
            ),
            Self::Alarm => (
                18,
                ["#FF0000", "#000000", "#FF0000", "#000000", "#000000", "#000000"]
                    .into_iter()
                    .map(|c| LightFrame::solid(hx(c)))
                    .collect(),
            ),
            Self::Off => (10, vec![LightFrame::solid(Rgb::BLACK)]),
        };

        let mut frames = [LightFrame::default(); FRAME_COUNT];
        for (i, f) in src.iter().enumerate().take(FRAME_COUNT) {
            frames[i] = *f;
        }
        LightAnimation {
            keyframe_count: src.len().clamp(1, FRAME_COUNT) as u8,
            effect_count: 5,
            speed,
            brightness: brightness.min(MAX_BRIGHTNESS),
            frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_light_profile() {
        let mut p = LightProfile {
            active_animation: 2,
            raise_to_wake: true,
            standby_minutes: 5,
            ..Default::default()
        };
        p.animations[0] = LightPreset::Rainbow.apply(80);
        p.animations[2] = LightPreset::Standoff.apply(65);
        let encoded = encode_light_profile(&p);
        let decoded = decode_light_profile(&encoded).expect("decode");
        assert_eq!(p, decoded);
    }
}
