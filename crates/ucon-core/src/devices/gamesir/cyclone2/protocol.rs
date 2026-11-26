//! Wire-level 64-byte packet builders and response parsers for the GameSir
//! Cyclone 2 vendor HID configuration channel (`0x0F` out / `0x10` in).

use crate::constants::{CHUNK_SIZE, OUTPUT_REPORT_ID, PACKET_SIZE, STATE_REPORT_ID, cmd};
use serde::{Deserialize, Serialize};

const VIBRATE_MAGIC: [u8; 2] = [0x66, 0x55];
const QUICK_UPDATE_MAGIC: [u8; 2] = [0x55, 0x88];

pub type Packet = [u8; PACKET_SIZE];

pub fn build_packet(command: u8, args: &[u8]) -> Packet {
    let mut out = [0u8; PACKET_SIZE];
    out[0] = OUTPUT_REPORT_ID;
    out[1] = command;
    let copy_len = args.len().min(PACKET_SIZE - 2);
    out[2..2 + copy_len].copy_from_slice(&args[..copy_len]);
    out
}

pub fn heartbeat(test_mode: bool) -> Packet {
    build_packet(cmd::HEARTBEAT, &[u8::from(test_mode)])
}

pub fn read_fw_version() -> Packet {
    build_packet(cmd::READ_FW_VERSION, &[])
}

pub fn read_current_profile() -> Packet {
    build_packet(cmd::READ_CURRENT_PROFILE, &[])
}

pub fn switch_profile(profile_num: u8) -> Packet {
    build_packet(cmd::SWITCH_PROFILE, &[profile_num])
}

pub fn read_profile_packets(profile_num: u8, profile_size: usize) -> Vec<Packet> {
    let mut packets = Vec::new();
    let mut offset = 0usize;
    while offset < profile_size {
        let size = CHUNK_SIZE.min(profile_size - offset);
        packets.push(build_packet(
            cmd::READ_PROFILE,
            &[
                profile_num,
                (offset >> 8) as u8,
                (offset & 0xFF) as u8,
                size as u8,
            ],
        ));
        offset += size;
    }
    packets
}

pub fn write_profile_packets(profile_num: u8, offset: usize, data: &[u8]) -> Vec<Packet> {
    let mut packets = Vec::new();
    let mut idx = 0usize;
    while idx < data.len() {
        let size = CHUNK_SIZE.min(data.len() - idx);
        let cur_off = offset + idx;
        let mut args = Vec::with_capacity(4 + size);
        args.push(profile_num);
        args.push((cur_off >> 8) as u8);
        args.push((cur_off & 0xFF) as u8);
        args.push(size as u8);
        args.extend_from_slice(&data[idx..idx + size]);
        packets.push(build_packet(cmd::WRITE_PROFILE, &args));
        idx += size;
    }
    packets
}

/// Set lighting animation playback state (`playing=true` resumes, `playing=false` freezes on 1-based `frame_index`).
pub fn set_light_status(playing: bool, frame_index: u8) -> Packet {
    build_packet(cmd::LIGHT_STATUS, &[u8::from(playing), frame_index])
}

/// Live motor rumble test (`left` and `right` in 0..=255).
pub fn vibrate(left: u8, right: u8) -> Packet {
    build_packet(cmd::VIBRATE, &[VIBRATE_MAGIC[0], VIBRATE_MAGIC[1], left, right])
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroRecordState {
    Cancel = 0,
    Start = 1,
    Stop = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroTarget {
    L4 = 1,
    R4 = 2,
}

pub fn set_macro_record(target: MacroTarget, state: MacroRecordState) -> Packet {
    build_packet(cmd::MACRO_RECORD, &[target as u8, state as u8])
}

pub fn set_calibration_state(state: u8) -> Packet {
    build_packet(cmd::CALIBRATION, &[state])
}

/// Reboots the Cyclone 2 into the JieLi BR23 UBOOT mass-storage loader (`4c4a:2342`).
pub fn quick_update() -> Packet {
    build_packet(cmd::QUICK_UPDATE, &QUICK_UPDATE_MAGIC)
}

pub fn enter_upgrade_mode() -> Packet {
    build_packet(cmd::REQUEST_UPGRADE, &[])
}

pub fn is_busy_ack(raw: &[u8]) -> bool {
    raw.len() >= 3 && raw[1] == cmd::ACK && raw[2] == 1
}

pub fn is_notification(raw: &[u8]) -> bool {
    raw.len() >= 2 && (raw[1] == cmd::READ_RGB_ACK || raw[1] == cmd::PROFILE_CHANGED)
}

pub fn is_response(raw: &[u8]) -> bool {
    raw.len() >= 2 && raw[0] != STATE_REPORT_ID
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareVersion {
    pub controller: String,
    pub dongle: String,
}

fn decode_utf16le_version(bytes: &[u8]) -> String {
    let mut digits = String::new();
    for pair in bytes.as_chunks::<2>().0 {
        let ch = u16::from_le_bytes([pair[0], pair[1]]);
        if let Some(c) = char::from_u32(u32::from(ch))
            && c.is_ascii_alphanumeric()
        {
            digits.push(c);
        }
    }
    let trimmed = digits.strip_prefix('0').unwrap_or(&digits);
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

pub fn parse_fw_version(raw: &[u8]) -> FirmwareVersion {
    let controller = if raw.len() >= 10 {
        decode_utf16le_version(&raw[2..10])
    } else {
        String::new()
    };
    let dongle = if raw.len() >= 18 {
        decode_utf16le_version(&raw[10..18])
    } else {
        String::new()
    };
    FirmwareVersion { controller, dongle }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileChunk {
    pub profile_num: u8,
    pub offset: usize,
    pub data: Vec<u8>,
}

pub fn parse_profile_chunk(raw: &[u8]) -> Option<ProfileChunk> {
    if raw.len() < 6 {
        return None;
    }
    let profile_num = raw[2];
    let offset = ((raw[3] as usize) << 8) | (raw[4] as usize);
    let len = (raw[5] as usize).min(raw.len().saturating_sub(6));
    Some(ProfileChunk {
        profile_num,
        offset,
        data: raw[6..6 + len].to_vec(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileChange {
    pub profile_num: u8,
    pub offset: usize,
    pub length: usize,
}

pub fn parse_profile_change(raw: &[u8]) -> Option<ProfileChange> {
    if raw.len() < 7 {
        return None;
    }
    Some(ProfileChange {
        profile_num: raw[2],
        offset: ((raw[3] as usize) << 8) | (raw[4] as usize),
        length: ((raw[5] as usize) << 8) | (raw[6] as usize),
    })
}

/// Computes the inclusive `[start, end]` byte range that differs between `before` and `after`.
pub fn diff_range(before: &[u8], after: &[u8]) -> Option<(usize, usize)> {
    let len = before.len().min(after.len());
    let start = (0..len).find(|&i| before[i] != after[i])?;
    let end = (start..len).rev().find(|&i| before[i] != after[i])?;
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf16le_fw_version() {
        let raw = [
            0x10, 0x0A,
            0x30, 0x00, 0x33, 0x00, 0x35, 0x00, 0x32, 0x00,
            0x30, 0x00, 0x31, 0x00, 0x32, 0x00, 0x31, 0x00,
        ];
        let v = parse_fw_version(&raw);
        assert_eq!(v.controller, "3.5.2");
        assert_eq!(v.dongle, "1.2.1");
    }

    #[test]
    fn diff_range_works() {
        assert_eq!(diff_range(&[1, 2, 3, 4], &[1, 2, 3, 4]), None);
        assert_eq!(diff_range(&[1, 2, 3, 4], &[1, 9, 3, 8]), Some((1, 3)));
    }
}
