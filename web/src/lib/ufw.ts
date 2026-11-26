// Pure-browser JieLi AC695X / BR23 `.ufw` decryptor, CRC-16 verifier,
// chipkey detector, `isd_config.ini` parser, and JLFS partition inspector.
// Byte-exact mirror of `crates/ucon-core/src/firmware/{cipher,ufw}.rs`.

import type { JlfsEntry, UfwEntry, UfwImage } from './types';

const ENC_DEFAULT_KEY = 0xffff;
const HEADER_LEN = 0x40;
const ENTRY_LEN = 0x50;
const ISD_CONFIG_KIND = 0x34;
const FLASH_MAIN_KIND = 0x00;

function lfsrStep(value: number): number {
  const shifted = (value << 1) & 0xffff;
  return (value & 0x8000) === 0 ? shifted : (shifted ^ 0x1021) & 0xffff;
}

export function crc16(data: Uint8Array, init = 0): number {
  let crc = init & 0xffff;
  for (let i = 0; i < data.length; i++) {
    crc ^= data[i] << 8;
    for (let b = 0; b < 8; b++) {
      crc = lfsrStep(crc);
    }
  }
  return crc;
}

export function enc(data: Uint8Array, key = ENC_DEFAULT_KEY): Uint8Array {
  const out = new Uint8Array(data.length);
  let state = key & 0xffff;
  for (let i = 0; i < data.length; i++) {
    out[i] = data[i] ^ (state & 0xff);
    state = lfsrStep(state);
  }
  return out;
}

export function sfc(data: Uint8Array, key: number, base: number): Uint8Array {
  const out = new Uint8Array(data.length);
  for (let off = 0; off < data.length; off += 32) {
    const end = Math.min(off + 32, data.length);
    const blockKey = (key ^ (((base + off) >>> 2) & 0xffff)) & 0xffff;
    const dec = enc(data.subarray(off, end), blockKey);
    out.set(dec, off);
  }
  return out;
}

function u16le(b: Uint8Array, o: number): number {
  return b[o] | (b[o + 1] << 8);
}

function u32le(b: Uint8Array, o: number): number {
  return (b[o] | (b[o + 1] << 8) | (b[o + 2] << 16) | (b[o + 3] << 24)) >>> 0;
}

function asciiNul(b: Uint8Array): string {
  let end = b.indexOf(0);
  if (end < 0) end = b.length;
  let s = '';
  for (let i = 0; i < end; i++) {
    const ch = b[i];
    if (ch >= 0x20 && ch <= 0x7e) s += String.fromCharCode(ch);
  }
  return s.trim();
}

function isPlausibleIni(text: string): boolean {
  return (
    text.includes('[EXTRA_CFG_PARAM]') ||
    (text.includes('PID=') && text.includes('CHIP_NAME='))
  );
}

function recoverIsdConfig(body: Uint8Array, fileOffset: number): { key: number; text: string } | null {
  const td = new TextDecoder('utf-8', { fatal: false });
  const tryKey = (key: number): string | null => {
    const dec = sfc(body, key, fileOffset);
    const text = td.decode(dec);
    return isPlausibleIni(text) ? text : null;
  };
  for (const k of [0x4317, 0xffff]) {
    const hit = tryKey(k);
    if (hit) return { key: k, text: hit };
  }
  // Fast probe on first 32 bytes for `#\r\n#` or `####`
  const probe = body.subarray(0, Math.min(32, body.length));
  for (let k = 0; k <= 0xffff; k++) {
    const p = sfc(probe, k, fileOffset);
    if (p[0] === 0x23 && (p[1] === 0x23 || p[1] === 0x0d || p[1] === 0x0a)) {
      const hit = tryKey(k);
      if (hit) return { key: k, text: hit };
    }
  }
  return null;
}

function parseIniKv(text: string): Record<string, string> {
  const map: Record<string, string> = {};
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith(';') || trimmed.startsWith('[')) {
      continue;
    }
    const clean = trimmed.split('//')[0].trim().replace(/;+$/, '');
    const eq = clean.indexOf('=');
    if (eq > 0) {
      map[clean.slice(0, eq).trim()] = clean.slice(eq + 1).trim();
    }
  }
  return map;
}

function parseJlfs(flashBin: Uint8Array, chipkey: number): JlfsEntry[] {
  const entries: JlfsEntry[] = [];
  const headEnc = flashBin.subarray(0x20, 0x40);
  if (headEnc.length < 0x20) return entries;
  const head = enc(headEnc, chipkey);
  const count = u16le(head, 12);
  if (count === 0 || count > 32) return entries;
  for (let i = 0; i < count; i++) {
    const off = 0x40 + i * 0x20;
    if (off + 0x20 > flashBin.length) break;
    const e = enc(flashBin.subarray(off, off + 0x20), chipkey);
    entries.push({
      attr: e[2],
      offset: u32le(e, 4),
      size: u32le(e, 8),
      index: u16le(e, 12),
      name: asciiNul(e.subarray(16, 32)),
    });
  }
  return entries;
}

export async function parseUfwBuffer(fileName: string, data: Uint8Array): Promise<UfwImage> {
  if (data.length < HEADER_LEN) {
    throw new Error('File shorter than 64-byte UFW header');
  }

  const head = enc(data.subarray(0, HEADER_LEN), ENC_DEFAULT_KEY);
  const hdrCrc = u16le(head, 0);
  const listCrc = u16le(head, 2);
  const declaredSize = u32le(head, 4);
  const count = u16le(head, 8);
  const chip = asciiNul(head.subarray(0x10, 0x40));

  const header_crc_ok = crc16(head.subarray(2)) === hdrCrc && declaredSize === data.length;
  const tableEnd = HEADER_LEN + count * ENTRY_LEN;
  if (tableEnd > data.length) {
    throw new Error('UFW entry table extends past end of file');
  }
  const tableRaw = data.subarray(HEADER_LEN, tableEnd);
  const list_crc_ok = crc16(tableRaw) === listCrc;

  const entries: UfwEntry[] = [];
  let isdMeta: UfwEntry | null = null;
  let flashMeta: UfwEntry | null = null;

  for (let i = 0; i < count; i++) {
    const chunk = tableRaw.subarray(i * ENTRY_LEN, (i + 1) * ENTRY_LEN);
    const plain = enc(chunk, ENC_DEFAULT_KEY);
    const kind = u16le(plain, 0);
    const index = u16le(plain, 2);
    const crcVal = u16le(plain, 4);
    const offset = u32le(plain, 8);
    const size = u32le(plain, 12);
    const padded = u32le(plain, 16);
    const name = asciiNul(plain.subarray(0x40, 0x50));
    const slice = data.subarray(offset, Math.min(offset + size, data.length));
    const crc_ok = size === 0 ? true : crc16(slice) === crcVal;
    const entry: UfwEntry = { kind, index, crc: crcVal, offset, size, padded, name, crc_ok };
    entries.push(entry);
    if (kind === ISD_CONFIG_KIND || name === 'isd_config.ini') isdMeta = entry;
    if (kind === FLASH_MAIN_KIND || name === 'flash.bin') flashMeta = entry;
  }

  let chipkey: number | null = null;
  let iniText = '';
  if (isdMeta) {
    const body = data.subarray(isdMeta.offset, Math.min(isdMeta.offset + isdMeta.size, data.length));
    const rec = recoverIsdConfig(body, isdMeta.offset);
    if (rec) {
      chipkey = rec.key;
      iniText = rec.text;
    }
  }

  const ini = parseIniKv(iniText);
  const product_id = ini['PID'] ?? '';
  const version = ini['VID'] ?? '';
  const flash_size_str = ini['FLASH_SIZE'] ?? '';
  const eoffset = Number.parseInt(ini['EOFFSET'] ?? '1', 10) || 1;

  let flash_header_pid = '';
  let flash_header_version = '';
  let jlfs_entries: JlfsEntry[] = [];
  if (flashMeta && flashMeta.offset + 0x40 <= data.length) {
    const fb = data.subarray(flashMeta.offset, Math.min(flashMeta.offset + flashMeta.size, data.length));
    flash_header_version = asciiNul(fb.subarray(4, 16)).slice(0, 4);
    flash_header_pid = asciiNul(fb.subarray(16, 32));
    if (chipkey !== null) {
      jlfs_entries = parseJlfs(fb, chipkey);
    }
  }

  // SHA-256 hex digest in WebCrypto (displayed as fingerprint if MD5 unavailable in WebCrypto)
  let digestHex = '';
  try {
    const copy = new Uint8Array(data.length);
    copy.set(data);
    const hashBuf = await crypto.subtle.digest('SHA-256', copy.buffer);
    digestHex = Array.from(new Uint8Array(hashBuf))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('')
      .slice(0, 32);
  } catch {
    digestHex = 'local-buffer';
  }

  return {
    file_name: fileName,
    file_size: data.length,
    md5_hex: digestHex,
    chip,
    header_crc_ok,
    list_crc_ok,
    chipkey,
    product_id,
    version,
    flash_size_str,
    eoffset,
    flash_bin_offset: flashMeta ? flashMeta.offset : null,
    flash_bin_size: flashMeta ? flashMeta.size : null,
    flash_header_pid,
    flash_header_version,
    jlfs_entries,
    entries,
  };
}
