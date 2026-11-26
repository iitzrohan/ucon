//! Sony PlayStation controller drivers (DualShock 4 & DualSense over USB & Bluetooth).

pub mod ds4;
pub mod dualsense;

use crate::driver::DriverRegistry;

pub fn register_all(registry: &mut DriverRegistry) {
    registry.register(ds4::Ds4Driver);
    registry.register(dualsense::DualSenseDriver);
}

/// Standard IEEE 802.3 CRC-32 seeded with Bluetooth HID Output header `0xA2`
/// (required by Sony DualShock 4 & DualSense over Bluetooth).
pub(crate) fn sony_bt_crc32(payload: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in std::iter::once(&0xA2u8).chain(payload.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}
