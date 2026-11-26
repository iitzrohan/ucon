//! JieLi AC695X / BR23 ciphers and checksums:
//! - CRC-16/XMODEM (poly 0x1021, init 0)
//! - ENC LFSR keystream cipher
//! - SFC 32-byte block cipher
//! - MengLi `jl_crc_cipher` (used by BR23 UBOOT `chip_key` & loader encryption)

pub const ENC_DEFAULT_KEY: u16 = 0xFFFF;
const POLY: u16 = 0x1021;
const TOP_BIT: u16 = 0x8000;
const SFC_BLOCK: usize = 32;

/// GB2312 bytes of `"孟黎我爱你，玉林"` used by JieLi's `jl_crc_cipher`.
const MENGLI_MAGIC: [u8; 16] = [
    0xC3, 0xCF, 0xC0, 0xE8, 0xCE, 0xD2, 0xB0, 0xAE, 0xC4, 0xE3, 0xA3, 0xAC, 0xD3, 0xF1, 0xC1, 0xD6,
];

#[inline]
const fn lfsr_step(value: u16) -> u16 {
    let shifted = value.wrapping_shl(1);
    if value & TOP_BIT == 0 {
        shifted
    } else {
        shifted ^ POLY
    }
}

/// CRC-16/XMODEM with configurable initial value.
pub fn crc16_init(data: &[u8], init: u16) -> u16 {
    data.iter().fold(init, |crc, &b| {
        (0..8).fold(crc ^ (u16::from(b) << 8), |c, _| lfsr_step(c))
    })
}

/// CRC-16/XMODEM (init 0).
pub fn crc16(data: &[u8]) -> u16 {
    crc16_init(data, 0)
}

/// JieLi ENC keystream cipher (symmetric XOR).
pub fn enc(data: &[u8], key: u16) -> Vec<u8> {
    let mut state = key;
    data.iter()
        .map(|&b| {
            let out = b ^ (state & 0xFF) as u8;
            state = lfsr_step(state);
            out
        })
        .collect()
}

/// JieLi SFC cipher: 32-byte ENC blocks keyed with `key ^ ((base + offset) >> 2)`.
pub fn sfc(data: &[u8], key: u16, base: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut off = 0usize;
    while off < data.len() {
        let end = (off + SFC_BLOCK).min(data.len());
        let block_key = key ^ (((base.wrapping_add(off)) >> 2) & 0xFFFF) as u16;
        out.extend_from_slice(&enc(&data[off..end], block_key));
        off = end;
    }
    out
}

/// JieLi MengLi `jl_crc_cipher` (symmetric XOR, default key `0xFFFF_FFFF`).
pub fn mengli_cipher(data: &[u8], key: u32) -> Vec<u8> {
    let hi = ((key >> 16) as u16).to_le_bytes();
    let mut crc = crc16_init(&hi, (key & 0xFFFF) as u16);
    let mut out = Vec::with_capacity(data.len());
    for (i, &b) in data.iter().enumerate() {
        let m = MENGLI_MAGIC[i % MENGLI_MAGIC.len()];
        crc = crc16_init(&[m], crc);
        out.push(b ^ (crc & 0xFF) as u8);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enc_and_sfc_are_self_inverse() {
        let sample = b"GameSir Cyclone 2 pure Rust test payload 0123456789!";
        assert_eq!(enc(&enc(sample, 0x4317), 0x4317), sample);
        assert_eq!(sfc(&sfc(sample, 0x4317, 0x77400), 0x4317, 0x77400), sample);
        assert_eq!(
            mengli_cipher(&mengli_cipher(sample, 0xFFFF_FFFF), 0xFFFF_FFFF),
            sample
        );
    }
}
