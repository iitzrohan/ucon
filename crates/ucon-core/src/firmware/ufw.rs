//! Pure-Rust `.ufw` firmware image parser, chipkey detector, `isd_config.ini`
//! decoder, and JLFS/identity verifier for JieLi AC695X / BR23 GameSir images.

use super::cipher::{ENC_DEFAULT_KEY, crc16, enc, sfc};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use thiserror::Error;

const HEADER_LEN: usize = 0x40;
const ENTRY_LEN: usize = 0x50;
const ISD_CONFIG_KIND: u16 = 0x34;
const FLASH_MAIN_KIND: u16 = 0x00;

#[derive(Debug, Error)]
pub enum UfwError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid UFW image: {0}")]
    Invalid(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UfwEntry {
    pub kind: u16,
    pub index: u16,
    pub crc: u16,
    pub offset: u32,
    pub size: u32,
    pub padded: u32,
    pub name: String,
    pub crc_ok: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JlfsEntry {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    pub attr: u8,
    pub index: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UfwImage {
    pub file_name: String,
    pub file_size: usize,
    pub md5_hex: String,
    pub chip: String,
    pub header_crc_ok: bool,
    pub list_crc_ok: bool,
    pub chipkey: Option<u16>,
    pub product_id: String,
    pub version: String,
    pub flash_size_str: String,
    pub eoffset: u8,
    pub flash_bin_offset: Option<usize>,
    pub flash_bin_size: Option<usize>,
    pub flash_header_pid: String,
    pub flash_header_version: String,
    pub jlfs_entries: Vec<JlfsEntry>,
    pub entries: Vec<UfwEntry>,
    #[serde(skip)]
    pub raw_data: Vec<u8>,
}

impl UfwImage {
    pub fn load_file(path: &Path) -> Result<Self, UfwError> {
        let data = fs::read(path)?;
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "firmware.ufw".to_string());
        Self::parse(name, data)
    }

    pub fn parse(file_name: String, data: Vec<u8>) -> Result<Self, UfwError> {
        if data.len() < HEADER_LEN {
            return Err(UfwError::Invalid("file shorter than 64-byte header".into()));
        }

        let mut hasher = Md5::new();
        hasher.update(&data);
        let md5_hex = format!("{:x}", hasher.finalize());

        let head = enc(&data[..HEADER_LEN], ENC_DEFAULT_KEY);
        let hdr_crc = u16::from_le_bytes([head[0], head[1]]);
        let list_crc = u16::from_le_bytes([head[2], head[3]]);
        let declared_size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let count = u16::from_le_bytes([head[8], head[9]]) as usize;
        let chip = ascii_nul(&head[0x10..0x40]);

        let header_crc_ok = crc16(&head[2..]) == hdr_crc && declared_size == data.len();
        let table_end = HEADER_LEN + count * ENTRY_LEN;
        if table_end > data.len() {
            return Err(UfwError::Invalid("entry table extends past EOF".into()));
        }
        let table_raw = &data[HEADER_LEN..table_end];
        let list_crc_ok = crc16(table_raw) == list_crc;

        let mut raw_entries = Vec::with_capacity(count);
        for chunk in table_raw.as_chunks::<ENTRY_LEN>().0 {
            let plain = enc(chunk, ENC_DEFAULT_KEY);
            let kind = u16::from_le_bytes([plain[0], plain[1]]);
            let index = u16::from_le_bytes([plain[2], plain[3]]);
            let crc = u16::from_le_bytes([plain[4], plain[5]]);
            let offset = u32::from_le_bytes([plain[8], plain[9], plain[10], plain[11]]);
            let size = u32::from_le_bytes([plain[12], plain[13], plain[14], plain[15]]);
            let padded = u32::from_le_bytes([plain[16], plain[17], plain[18], plain[19]]);
            let name = ascii_nul(&plain[0x40..0x50]);
            raw_entries.push((kind, index, crc, offset, size, padded, name));
        }

        // Recover chipkey from `isd_config.ini` (try known keys 0x4317 & 0xFFFF first, then brute force).
        let isd_meta = raw_entries
            .iter()
            .find(|e| e.0 == ISD_CONFIG_KIND || e.6 == "isd_config.ini");
        let mut chipkey = None;
        let mut ini_text = String::new();
        if let Some(&(_, _, _, off, sz, _, _)) = isd_meta {
            let start = off as usize;
            let end = (start + sz as usize).min(data.len());
            let body = &data[start..end];
            if let Some((key, text)) = recover_isd_config(body, start) {
                chipkey = Some(key);
                ini_text = text;
            }
        }

        let ini_map = parse_ini_kv(&ini_text);
        let product_id = ini_map.get("PID").cloned().unwrap_or_default();
        let version = ini_map.get("VID").cloned().unwrap_or_default();
        let flash_size_str = ini_map.get("FLASH_SIZE").cloned().unwrap_or_default();
        let eoffset = ini_map
            .get("EOFFSET")
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(1);

        let mut entries = Vec::with_capacity(raw_entries.len());
        let mut flash_bin_offset = None;
        let mut flash_bin_size = None;
        let mut flash_header_pid = String::new();
        let mut flash_header_version = String::new();
        let mut jlfs_entries = Vec::new();

        for (kind, index, crc, offset, size, padded, name) in raw_entries {
            let start = offset as usize;
            let end = (start + size as usize).min(data.len());
            let body = if start <= data.len() {
                &data[start..end]
            } else {
                &[]
            };
            let is_flash = matches!(kind, 0x00 | 0x20..=0x24);
            let crc_ok = if crc16(body) == crc {
                true
            } else if !is_flash
                && let Some(key) = chipkey
            {
                crc16(&sfc(body, key, start)) == crc
            } else {
                false
            };

            if kind == FLASH_MAIN_KIND && flash_bin_offset.is_none() && body.len() >= 0x40 {
                flash_bin_offset = Some(start);
                flash_bin_size = Some(body.len());
                flash_header_version = ascii_printable(&body[0x04..0x08]);
                flash_header_pid = ascii_printable(&body[0x10..0x20]);
                jlfs_entries = parse_jlfs_top_table(body);
            }

            entries.push(UfwEntry {
                kind,
                index,
                crc,
                offset,
                size,
                padded,
                name,
                crc_ok,
            });
        }

        Ok(Self {
            file_name,
            file_size: data.len(),
            md5_hex,
            chip,
            header_crc_ok,
            list_crc_ok,
            chipkey,
            product_id,
            version,
            flash_size_str,
            eoffset,
            flash_bin_offset,
            flash_bin_size,
            flash_header_pid,
            flash_header_version,
            jlfs_entries,
            entries,
            raw_data: data,
        })
    }

    pub fn flash_bin(&self) -> Option<&[u8]> {
        let off = self.flash_bin_offset?;
        let sz = self.flash_bin_size?;
        self.raw_data.get(off..off + sz)
    }

    pub fn eoffset_bytes(&self) -> u32 {
        u32::from(self.eoffset) * 0x1000
    }

    pub fn is_valid(&self) -> bool {
        self.header_crc_ok
            && self.list_crc_ok
            && self.flash_bin().is_some()
            && self.entries.iter().all(|e| e.crc_ok)
    }
}

fn ascii_nul(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

fn ascii_printable(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| (0x20..=0x7E).contains(&b))
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}

fn looks_like_isd_ini(plain: &[u8]) -> bool {
    let s = String::from_utf8_lossy(plain);
    s.contains("[EXTRA_CFG_PARAM]") || (s.contains("PID=") && s.contains("CHIP_NAME="))
}

fn recover_isd_config(body: &[u8], file_offset: usize) -> Option<(u16, String)> {
    // Fast path: GameSir Key (0x4317) and No_Key (0xFFFF).
    for key in [0x4317u16, 0xFFFFu16] {
        let dec = sfc(body, key, file_offset);
        if looks_like_isd_ini(&dec) {
            return Some((key, String::from_utf8_lossy(&dec).into_owned()));
        }
    }
    // Fallback: brute-force 16-bit block 0 key if header starts with `#`.
    if body.len() >= 32 {
        let first = &body[..32];
        let shift = ((file_offset >> 2) & 0xFFFF) as u16;
        for b0_key in 0..=u16::MAX {
            let dec32 = enc(first, b0_key);
            if dec32.starts_with(b"####") || dec32.starts_with(b"#\r\n#") {
                let candidate_key = b0_key ^ shift;
                let full = sfc(body, candidate_key, file_offset);
                if looks_like_isd_ini(&full) {
                    return Some((candidate_key, String::from_utf8_lossy(&full).into_owned()));
                }
            }
        }
    }
    None
}

fn parse_ini_kv(ini: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in ini.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with('[') {
            continue;
        }
        // Strip trailing comments after `//` or `;`.
        let clean = trimmed
            .split("//")
            .next()
            .unwrap_or(trimmed)
            .split(';')
            .next()
            .unwrap_or(trimmed)
            .trim();
        if let Some((k, v)) = clean.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn parse_jlfs_top_table(flash_bin: &[u8]) -> Vec<JlfsEntry> {
    let mut entries = Vec::new();
    let mut off = 0x20usize;
    while off + 0x20 <= flash_bin.len() && entries.len() < 32 {
        let plain = enc(&flash_bin[off..off + 0x20], ENC_DEFAULT_KEY);
        let hcrc = u16::from_le_bytes([plain[0], plain[1]]);
        if crc16(&plain[2..0x20]) != hcrc {
            break;
        }
        let eoff = u32::from_le_bytes([plain[4], plain[5], plain[6], plain[7]]);
        let esz = u32::from_le_bytes([plain[8], plain[9], plain[10], plain[11]]);
        let attr = plain[12];
        let index = u16::from_le_bytes([plain[14], plain[15]]);
        let name = ascii_nul(&plain[16..32]);
        entries.push(JlfsEntry {
            name,
            offset: eoff,
            size: esz,
            attr,
            index,
        });
        off += 0x20;
    }
    entries
}
