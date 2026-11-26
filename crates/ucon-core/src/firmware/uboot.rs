//! Pure-Rust JieLi BR23 UBOOT USB Mass Storage Bulk-Only Transport (BOT) SCSI
//! flasher & flash dumper for macOS, Linux, and Windows (`4c4a:2342` "BR23UBOOT1.00").
//!
//! Safety guarantees enforced in core:
//! 1. Verifies USB inquiry is a JieLi BR23 UBOOT/Loader device.
//! 2. Reads live chipkey (`FC 09`) and refuses any `.ufw` whose recovered chipkey does not match.
//! 3. Reads live flash identity at `0x1010` (`GS_C2_ADC_DEVICE` vs `GS_C2_Dongle`) and refuses
//!    cross-flashing controller vs dongle images.
//! 4. Automatically saves a full timestamped flash backup to disk before erasing a single sector.
//! 5. Protects the reserved upper flash region (VM / BTIF / `key_mac` at `0x0F0000..0x100000`).
//! 6. Verifies written flash with hardware `FC 13` CRC-16 before rebooting (`FC 0C`).

use super::cipher::{crc16, mengli_cipher};
use super::ufw::UfwImage;
use crate::constants::{JIELI_BR23_UBOOT_PID, JIELI_UBOOT_VID};
#[cfg(not(target_os = "macos"))]
use futures_lite::future;
#[cfg(not(target_os = "macos"))]
use nusb::transfer::{Direction, EndpointType, RequestBuffer};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use thiserror::Error;

#[cfg(not(target_os = "macos"))]
const USB_MSC_CLASS: u8 = 0x08;
#[cfg(not(target_os = "macos"))]
const USB_MSC_SUBCLASS: u8 = 0x06;
#[cfg(not(target_os = "macos"))]
const USB_BOT_PROTOCOL: u8 = 0x50;
const BOT_CBW_SIGNATURE: u32 = 0x4342_5355;
const BOT_CSW_SIGNATURE: u32 = 0x5342_5355;

const BR23_LOADER_ADDR: u32 = 0x12000;
const BR23_LOADER_CHUNK: usize = 512;
/// Argument passed to `FB 08` jump: target=1 (SPI NOR), clkdiv=0 (default), spimode=0.
const BR23_LOADER_ARG_SPI_NOR: u16 = 0x0001;

const FLASH_BLOCK_64K: u32 = 0x10000;
const FLASH_SECTOR_4K: u32 = 0x1000;

#[cfg(target_os = "macos")]
const MACOS_UBOOT_OK: std::ffi::c_int = 0;
#[cfg(target_os = "macos")]
const MACOS_UBOOT_NOT_FOUND: std::ffi::c_int = -1;
#[cfg(target_os = "macos")]
const MACOS_UBOOT_PERM: std::ffi::c_int = -2;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn cyclone_macos_detach_mass_storage(
        vid: u16,
        pid: u16,
        err_buf: *mut std::ffi::c_char,
        err_cap: usize,
    ) -> std::ffi::c_int;
    fn cyclone_macos_uboot_open(
        vid: u16,
        pid: u16,
        out_handle: *mut *mut std::ffi::c_void,
        err_buf: *mut std::ffi::c_char,
        err_cap: usize,
    ) -> std::ffi::c_int;
    fn cyclone_macos_uboot_bulk_write(
        handle: *mut std::ffi::c_void,
        data: *const u8,
        len: usize,
        timeout_ms: u32,
        err_buf: *mut std::ffi::c_char,
        err_cap: usize,
    ) -> std::ffi::c_int;
    fn cyclone_macos_uboot_bulk_read(
        handle: *mut std::ffi::c_void,
        out_data: *mut u8,
        max_len: usize,
        timeout_ms: u32,
        err_buf: *mut std::ffi::c_char,
        err_cap: usize,
    ) -> std::ffi::c_int;
    fn cyclone_macos_uboot_close(handle: *mut std::ffi::c_void);
}

/// Detaches macOS `IOUSBMassStorageDriver` from `4c4a:2342` (requires root privileges)
/// so the interactive GUI app can open the unmatched `IOUSBHostInterface` in its own
/// Aqua session (allowing macOS Removable Volumes TCC checks to succeed).
pub fn detach_macos_mass_storage() -> Result<(), UbootError> {
    #[cfg(target_os = "macos")]
    {
        let mut err_buf = [0 as std::ffi::c_char; 512];
        let rc = unsafe {
            cyclone_macos_detach_mass_storage(
                JIELI_UBOOT_VID,
                JIELI_BR23_UBOOT_PID,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        match rc {
            MACOS_UBOOT_OK => Ok(()),
            MACOS_UBOOT_NOT_FOUND => Err(UbootError::NotFound),
            MACOS_UBOOT_PERM => Err(UbootError::PermissionDenied(c_err_string(&err_buf))),
            _ => Err(UbootError::Usb(c_err_string(&err_buf))),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(())
    }
}

/// Fast read-only USB check for whether a JieLi BR23 UBOOT device (`4c4a:2342`) is attached.
pub fn is_uboot_present() -> bool {
    nusb::list_devices()
        .map(|iter| {
            iter.into_iter()
                .any(|d| d.vendor_id() == JIELI_UBOOT_VID && d.product_id() == JIELI_BR23_UBOOT_PID)
        })
        .unwrap_or(false)
}

#[derive(Debug, Error)]
pub enum UbootError {
    #[error("no JieLi BR23 UBOOT device (4c4a:2342) found on USB")]
    NotFound,
    #[error("USB error: {0}")]
    Usb(String),
    #[error("USB access denied — on macOS, if macOS Mass Storage holds 4c4a:2342, retry with sudo: {0}")]
    PermissionDenied(String),
    #[error("SCSI BOT protocol error: {0}")]
    Scsi(String),
    #[error("safety check failed: {0}")]
    Safety(String),
    #[error("BR23 SRAM loader unavailable: {0}")]
    Loader(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UbootDeviceInfo {
    pub vendor: String,
    pub product: String,
    pub revision: String,
    pub chip_key: u16,
    pub online_dev_type: u8,
    pub flash_jedec_id: u32,
    pub flash_size_bytes: u32,
    pub usb_buf_size: usize,
    pub flash_product_id: String,
    pub flash_version_str: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlashReport {
    pub device: UbootDeviceInfo,
    pub image_pid: String,
    pub image_version: String,
    pub write_addr: u32,
    pub write_len: u32,
    pub backup_path: Option<PathBuf>,
    pub dry_run: bool,
    pub verified_crc16: Option<u16>,
}

#[cfg(target_os = "macos")]
struct MacosUbootHandle(*mut std::ffi::c_void);

#[cfg(target_os = "macos")]
unsafe impl Send for MacosUbootHandle {}

#[cfg(target_os = "macos")]
impl Drop for MacosUbootHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                cyclone_macos_uboot_close(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

#[cfg(target_os = "macos")]
fn c_err_string(buf: &[std::ffi::c_char]) -> String {
    unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

pub struct BotScsiDevice {
    #[cfg(target_os = "macos")]
    macos: MacosUbootHandle,
    #[cfg(not(target_os = "macos"))]
    interface: nusb::Interface,
    #[cfg(not(target_os = "macos"))]
    ep_in: u8,
    #[cfg(not(target_os = "macos"))]
    ep_out: u8,
    next_tag: u32,
}

impl BotScsiDevice {
    /// Open the JieLi BR23 UBOOT Mass Storage device (`4c4a:2342`).
    #[cfg(target_os = "macos")]
    pub fn open() -> Result<Self, UbootError> {
        let mut handle: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut err_buf = [0 as std::ffi::c_char; 512];
        let rc = unsafe {
            cyclone_macos_uboot_open(
                JIELI_UBOOT_VID,
                JIELI_BR23_UBOOT_PID,
                &mut handle,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        match rc {
            MACOS_UBOOT_OK if !handle.is_null() => Ok(Self {
                macos: MacosUbootHandle(handle),
                next_tag: 1,
            }),
            MACOS_UBOOT_NOT_FOUND => Err(UbootError::NotFound),
            MACOS_UBOOT_PERM => Err(UbootError::PermissionDenied(c_err_string(&err_buf))),
            _ => Err(UbootError::Usb(c_err_string(&err_buf))),
        }
    }

    /// Open the JieLi BR23 UBOOT Mass Storage device (`4c4a:2342`).
    #[cfg(not(target_os = "macos"))]
    pub fn open() -> Result<Self, UbootError> {
        let iter = nusb::list_devices().map_err(|e| UbootError::Usb(e.to_string()))?;
        let dev_info = iter
            .into_iter()
            .find(|d| d.vendor_id() == JIELI_UBOOT_VID && d.product_id() == JIELI_BR23_UBOOT_PID)
            .ok_or(UbootError::NotFound)?;

        let device = dev_info.open().map_err(|e| {
            let s = e.to_string();
            if s.to_ascii_lowercase().contains("permission")
                || s.to_ascii_lowercase().contains("access")
                || s.to_ascii_lowercase().contains("privilege")
            {
                UbootError::PermissionDenied(s)
            } else {
                UbootError::Usb(s)
            }
        })?;

        let cfg = device
            .active_configuration()
            .map_err(|e| UbootError::Usb(format!("active config: {e}")))?;

        let mut found = None;
        for group in cfg.interfaces() {
            let num = group.interface_number();
            for alt in group.alt_settings() {
                if alt.class() == USB_MSC_CLASS
                    && alt.subclass() == USB_MSC_SUBCLASS
                    && alt.protocol() == USB_BOT_PROTOCOL
                {
                    let mut ep_in = None;
                    let mut ep_out = None;
                    for ep in alt.endpoints() {
                        if ep.transfer_type() == EndpointType::Bulk {
                            match ep.direction() {
                                Direction::In => ep_in = Some(ep.address()),
                                Direction::Out => ep_out = Some(ep.address()),
                            }
                        }
                    }
                    if let (Some(i), Some(o)) = (ep_in, ep_out) {
                        found = Some((num, i, o));
                        break;
                    }
                }
            }
        }

        let (intf_num, ep_in, ep_out) =
            found.ok_or_else(|| UbootError::Scsi("no Mass Storage Bulk-Only interface".into()))?;

        let interface = device
            .detach_and_claim_interface(intf_num)
            .or_else(|_| device.claim_interface(intf_num))
            .map_err(|e| {
                let s = e.to_string();
                if s.to_ascii_lowercase().contains("access")
                    || s.to_ascii_lowercase().contains("exclusive")
                    || s.to_ascii_lowercase().contains("permission")
                    || s.to_ascii_lowercase().contains("busy")
                {
                    UbootError::PermissionDenied(s)
                } else {
                    UbootError::Usb(format!("claim BOT interface {intf_num}: {s}"))
                }
            })?;

        Ok(Self {
            interface,
            ep_in,
            ep_out,
            next_tag: 1,
        })
    }

    /// Wait up to `timeout` for `4c4a:2342` to enumerate on USB after rebooting from HID.
    pub fn wait_and_open(timeout: Duration) -> Result<Self, UbootError> {
        let deadline = Instant::now() + timeout;
        let mut last_err = UbootError::NotFound;
        while Instant::now() < deadline {
            match Self::open() {
                Ok(dev) => return Ok(dev),
                Err(UbootError::NotFound) => {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(UbootError::PermissionDenied(msg)) => {
                    // Fail fast when macOS Mass Storage holds exclusive access without root,
                    // so the GUI can immediately display the native macOS admin authorization sheet.
                    return Err(UbootError::PermissionDenied(msg));
                }
                Err(e) => {
                    last_err = e;
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
        }
        Err(last_err)
    }

    #[cfg(target_os = "macos")]
    fn bulk_write(&self, data: &[u8], timeout: Duration) -> Result<(), UbootError> {
        let mut err_buf = [0 as std::ffi::c_char; 512];
        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let n = unsafe {
            cyclone_macos_uboot_bulk_write(
                self.macos.0,
                data.as_ptr(),
                data.len(),
                timeout_ms,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if n < 0 {
            return Err(UbootError::Scsi(c_err_string(&err_buf)));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn bulk_read(&self, len: usize, timeout: Duration) -> Result<Vec<u8>, UbootError> {
        let mut out = vec![0u8; len];
        let mut err_buf = [0 as std::ffi::c_char; 512];
        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let n = unsafe {
            cyclone_macos_uboot_bulk_read(
                self.macos.0,
                out.as_mut_ptr(),
                len,
                timeout_ms,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if n < 0 {
            return Err(UbootError::Scsi(c_err_string(&err_buf)));
        }
        out.truncate(n as usize);
        Ok(out)
    }

    #[cfg(not(target_os = "macos"))]
    fn bulk_write(&self, data: &[u8], timeout: Duration) -> Result<(), UbootError> {
        let mut q = self.interface.bulk_out_queue(self.ep_out);
        q.submit(data.to_vec());
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(c) = future::block_on(future::poll_once(q.next_complete())) {
                c.status
                    .map_err(|e| UbootError::Scsi(format!("bulk OUT failed: {e}")))?;
                return Ok(());
            }
            if Instant::now() >= deadline {
                q.cancel_all();
                let _ = future::block_on(q.next_complete());
                return Err(UbootError::Scsi("bulk OUT timeout".into()));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn bulk_read(&self, len: usize, timeout: Duration) -> Result<Vec<u8>, UbootError> {
        let mut q = self.interface.bulk_in_queue(self.ep_in);
        q.submit(RequestBuffer::new(len));
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(c) = future::block_on(future::poll_once(q.next_complete())) {
                c.status
                    .map_err(|e| UbootError::Scsi(format!("bulk IN failed: {e}")))?;
                return Ok(c.data);
            }
            if Instant::now() >= deadline {
                q.cancel_all();
                let _ = future::block_on(q.next_complete());
                return Err(UbootError::Scsi("bulk IN timeout".into()));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Execute one USB Mass Storage Bulk-Only SCSI command (CBW -> optional data -> CSW).
    pub fn execute(
        &mut self,
        cdb: &[u8],
        data_out: Option<&[u8]>,
        data_in_len: usize,
    ) -> Result<Vec<u8>, UbootError> {
        self.execute_with_timeout(cdb, data_out, data_in_len, Duration::from_secs(5))
    }

    pub fn execute_with_timeout(
        &mut self,
        cdb: &[u8],
        data_out: Option<&[u8]>,
        data_in_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, UbootError> {
        if cdb.is_empty() || cdb.len() > 16 {
            return Err(UbootError::Scsi("invalid CDB length".into()));
        }
        let out_bytes = data_out.unwrap_or(&[]);
        if !out_bytes.is_empty() && data_in_len > 0 {
            return Err(UbootError::Scsi("cannot do simultaneous data-in and data-out".into()));
        }

        let transfer_len = if !out_bytes.is_empty() {
            out_bytes.len() as u32
        } else {
            data_in_len as u32
        };
        let flags = if data_in_len > 0 { 0x80u8 } else { 0x00u8 };
        let tag = self.next_tag;
        self.next_tag = self.next_tag.wrapping_add(1).max(1);

        let mut cbw = [0u8; 31];
        cbw[0..4].copy_from_slice(&BOT_CBW_SIGNATURE.to_le_bytes());
        cbw[4..8].copy_from_slice(&tag.to_le_bytes());
        cbw[8..12].copy_from_slice(&transfer_len.to_le_bytes());
        cbw[12] = flags;
        cbw[13] = 0; // LUN 0
        cbw[14] = cdb.len() as u8;
        cbw[15..15 + cdb.len()].copy_from_slice(cdb);

        self.bulk_write(&cbw, timeout)?;

        let mut received = Vec::new();
        if !out_bytes.is_empty() {
            self.bulk_write(out_bytes, timeout)?;
        } else if data_in_len > 0 {
            received = self.bulk_read(data_in_len, timeout)?;
        }

        let csw = self.bulk_read(13, timeout)?;
        if csw.len() != 13 {
            return Err(UbootError::Scsi(format!("short CSW ({} bytes)", csw.len())));
        }
        let sig = u32::from_le_bytes([csw[0], csw[1], csw[2], csw[3]]);
        let rtag = u32::from_le_bytes([csw[4], csw[5], csw[6], csw[7]]);
        let status = csw[12];
        if sig != BOT_CSW_SIGNATURE || rtag != tag {
            return Err(UbootError::Scsi("invalid CSW signature/tag".into()));
        }
        if status != 0 {
            return Err(UbootError::Scsi(format!("SCSI command failed (BOT status {status})")));
        }
        Ok(received)
    }

    pub fn inquiry(&mut self) -> Result<(String, String, String), UbootError> {
        let cdb = [0x12u8, 0, 0, 0, 36, 0];
        // Retry once with a short initial timeout: if BR23 mask ROM had a stale
        // DATA0/DATA1 toggle after detaching macOS Mass Storage, the first CBW
        // resynchronizes the toggle and the second CBW succeeds immediately.
        let data = match self.execute_with_timeout(&cdb, None, 36, Duration::from_millis(1200)) {
            Ok(d) => d,
            Err(_) => self.execute_with_timeout(&cdb, None, 36, Duration::from_secs(4))?,
        };
        if data.len() < 36 {
            return Err(UbootError::Scsi("short SCSI INQUIRY response".into()));
        }
        let s = |r: std::ops::Range<usize>| {
            String::from_utf8_lossy(&data[r]).trim().to_string()
        };
        Ok((s(8..16), s(16..32), s(32..36)))
    }
}

fn prepare_cdb(cmd: u16, args: &[u8]) -> [u8; 16] {
    let mut cdb = [0xFFu8; 16];
    let bytes = cmd.to_be_bytes();
    cdb[0] = bytes[0];
    cdb[1] = bytes[1];
    let n = args.len().min(14);
    cdb[2..2 + n].copy_from_slice(&args[..n]);
    cdb
}

/// Active BR23 UBOOT + LoaderV2 session.
pub struct Br23Session {
    bot: BotScsiDevice,
    pub info: UbootDeviceInfo,
}

impl Br23Session {
    /// Connects to `4c4a:2342`, uploads `br23loader.bin` if still in UBOOT1.00,
    /// and queries live chipkey, flash JEDEC ID, and flash product identity (`0x1010`).
    pub fn open_and_init<F>(timeout: Duration, mut log: F) -> Result<Self, UbootError>
    where
        F: FnMut(&str),
    {
        let mut bot = BotScsiDevice::wait_and_open(timeout)?;
        let (vendor, product, revision) = bot.inquiry()?;
        log(&format!("Found USB loader: {vendor} {product} {revision}"));

        if !vendor.eq_ignore_ascii_case("BR23") {
            return Err(UbootError::Safety(format!(
                "expected JieLi BR23 chip, got vendor '{vendor}' ('{product}')"
            )));
        }

        if product == "UBOOT1.00" {
            let loader_blob = super::cdn::ensure_br23_loader(&mut log)
                .map_err(|e| UbootError::Loader(e.to_string()))?;
            log(&format!(
                "Uploading br23loader.bin ({} bytes) to SRAM 0x{BR23_LOADER_ADDR:X}...",
                loader_blob.len()
            ));
            // Note: br23loader.bin is already MengLi-encrypted and BR23 UBOOT1.00 expects
            // MengLi-encrypted payloads in FB 06 (it decrypts in place).
            let mut addr = BR23_LOADER_ADDR;
            for chunk in loader_blob.chunks(BR23_LOADER_CHUNK) {
                let mut args = [0u8; 9];
                args[0..4].copy_from_slice(&addr.to_be_bytes());
                args[4..6].copy_from_slice(&(chunk.len() as u16).to_be_bytes());
                args[6] = 0;
                args[7..9].copy_from_slice(&crc16(chunk).to_le_bytes());
                bot.execute(&prepare_cdb(0xFB06, &args), Some(chunk), 0)?;
                addr += chunk.len() as u32;
            }
            let mut jargs = [0u8; 6];
            jargs[0..4].copy_from_slice(&BR23_LOADER_ADDR.to_be_bytes());
            jargs[4..6].copy_from_slice(&BR23_LOADER_ARG_SPI_NOR.to_be_bytes());
            let resp = bot.execute(&prepare_cdb(0xFB08, &jargs), None, 16)?;
            if resp.len() < 2 || u16::from_be_bytes([resp[0], resp[1]]) != 0xFB08 {
                return Err(UbootError::Scsi("loader jump FB08 did not acknowledge".into()));
            }
            log("BR23 SPI NOR loader started.");
        }

        let mut sess = Self {
            bot,
            info: UbootDeviceInfo {
                vendor,
                product,
                revision,
                chip_key: 0xFFFF,
                online_dev_type: 0,
                flash_jedec_id: 0,
                flash_size_bytes: 0,
                usb_buf_size: 512,
                flash_product_id: String::new(),
                flash_version_str: String::new(),
            },
        };

        sess.info.chip_key = sess.read_chip_key()?;
        let (dev_type, jedec_id) = sess.online_device()?;
        sess.info.online_dev_type = dev_type;
        sess.info.flash_jedec_id = jedec_id;
        sess.info.flash_size_bytes = decode_jedec_flash_size(jedec_id);
        sess.info.usb_buf_size = sess.usb_buffer_size().unwrap_or(512).clamp(256, 4096);

        // Read flash header at 0x1000 (EOFFSET=1) to verify real product identity.
        let hdr = sess.flash_read(0x1000, 0x40)?;
        let pid_at_1010 = ascii_printable(&hdr[0x10..0x20]);
        let ver_at_1004 = ascii_printable(&hdr[0x04..0x08]);
        if !pid_at_1010.is_empty() {
            sess.info.flash_product_id = pid_at_1010;
            sess.info.flash_version_str = ver_at_1004;
        } else {
            // Fallback check at 0x0010 (e.g. dongle or EOFFSET=0).
            let hdr0 = sess.flash_read(0x0000, 0x40)?;
            sess.info.flash_product_id = ascii_printable(&hdr0[0x10..0x20]);
            sess.info.flash_version_str = ascii_printable(&hdr0[0x04..0x08]);
        }

        log(&format!(
            "Live device: PID='{}' ver='{}' chipkey=0x{:04X} flash_id=0x{:06X} ({} KB)",
            sess.info.flash_product_id,
            sess.info.flash_version_str,
            sess.info.chip_key,
            sess.info.flash_jedec_id,
            sess.info.flash_size_bytes / 1024
        ));

        Ok(sess)
    }

    fn cmd_exec(&mut self, cmd: u16, args: &[u8]) -> Result<Vec<u8>, UbootError> {
        let resp = self.bot.execute(&prepare_cdb(cmd, args), None, 16)?;
        if resp.len() < 2 {
            return Err(UbootError::Scsi("short loader reply".into()));
        }
        let rcmd = u16::from_be_bytes([resp[0], resp[1]]);
        if rcmd != cmd {
            return Err(UbootError::Scsi(format!(
                "loader replied 0x{rcmd:04X} to command 0x{cmd:04X}"
            )));
        }
        Ok(resp[2..].to_vec())
    }

    pub fn read_chip_key(&mut self) -> Result<u16, UbootError> {
        let resp = self.cmd_exec(0xFC09, &0x00AC_6900u32.to_be_bytes())?;
        if resp.len() < 6 {
            return Err(UbootError::Scsi("short FC09 chip_key reply".into()));
        }
        let enc_le = [resp[5], resp[4]];
        let dec = mengli_cipher(&enc_le, 0xFFFF_FFFF);
        Ok(u16::from_le_bytes([dec[0], dec[1]]))
    }

    pub fn online_device(&mut self) -> Result<(u8, u32), UbootError> {
        let resp = self.cmd_exec(0xFC0A, &[])?;
        if resp.len() < 6 {
            return Err(UbootError::Scsi("short FC0A online_device reply".into()));
        }
        let dev_type = resp[0];
        let id = u32::from_le_bytes([resp[2], resp[3], resp[4], resp[5]]);
        Ok((dev_type, id))
    }

    pub fn usb_buffer_size(&mut self) -> Result<usize, UbootError> {
        let resp = self.cmd_exec(0xFC14, &[])?;
        if resp.len() < 4 {
            return Ok(512);
        }
        Ok(u32::from_be_bytes([resp[0], resp[1], resp[2], resp[3]]) as usize)
    }

    pub fn flash_read(&mut self, mut addr: u32, mut len: usize) -> Result<Vec<u8>, UbootError> {
        let chunk_max = self.info.usb_buf_size.max(256);
        let mut out = Vec::with_capacity(len);
        while len > 0 {
            let n = len.min(chunk_max);
            let mut args = [0u8; 6];
            args[0..4].copy_from_slice(&addr.to_be_bytes());
            args[4..6].copy_from_slice(&(n as u16).to_be_bytes());
            let data = self.bot.execute(&prepare_cdb(0xFD05, &args), None, n)?;
            out.extend_from_slice(&data);
            addr += data.len() as u32;
            len = len.saturating_sub(data.len());
            if data.is_empty() {
                return Err(UbootError::Scsi("zero-length flash read".into()));
            }
        }
        Ok(out)
    }

    pub fn flash_erase_block_64k(&mut self, addr: u32) -> Result<(), UbootError> {
        let _ = self.cmd_exec(0xFB00, &addr.to_be_bytes())?;
        Ok(())
    }

    pub fn flash_erase_sector_4k(&mut self, addr: u32) -> Result<(), UbootError> {
        let _ = self.cmd_exec(0xFB01, &addr.to_be_bytes())?;
        Ok(())
    }

    pub fn flash_write_chunk(&mut self, addr: u32, data: &[u8]) -> Result<(), UbootError> {
        let mut args = [0u8; 9];
        args[0..4].copy_from_slice(&addr.to_be_bytes());
        args[4..6].copy_from_slice(&(data.len() as u16).to_be_bytes());
        args[6] = 0;
        args[7..9].copy_from_slice(&crc16(data).to_le_bytes());
        self.bot.execute(&prepare_cdb(0xFB04, &args), Some(data), 0)?;
        Ok(())
    }

    pub fn flash_crc16_raw(&mut self, addr: u32, len: u16) -> Result<u16, UbootError> {
        let mut args = [0u8; 6];
        args[0..4].copy_from_slice(&addr.to_be_bytes());
        args[4..6].copy_from_slice(&len.to_be_bytes());
        let resp = self.cmd_exec(0xFC13, &args)?;
        if resp.len() < 2 {
            return Err(UbootError::Scsi("short FC13 CRC reply".into()));
        }
        Ok(u16::from_be_bytes([resp[0], resp[1]]))
    }

    pub fn run_app_reboot(&mut self) -> Result<(), UbootError> {
        let _ = self.cmd_exec(0xFC0C, &1u32.to_be_bytes());
        Ok(())
    }

    /// Dumps the entire live SPI NOR flash to `dest_path`.
    pub fn backup_full_flash<F>(&mut self, dest_path: &Path, mut on_progress: F) -> Result<PathBuf, UbootError>
    where
        F: FnMut(u32, u32),
    {
        let total = if self.info.flash_size_bytes >= 0x80000 {
            self.info.flash_size_bytes
        } else {
            0x10_0000 // default 1 MB for Cyclone 2
        };
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let step = 4096usize;
        let mut dump = Vec::with_capacity(total as usize);
        let mut addr = 0u32;
        while addr < total {
            let n = step.min((total - addr) as usize);
            let chunk = self.flash_read(addr, n)?;
            dump.extend_from_slice(&chunk);
            addr += n as u32;
            on_progress(addr, total);
        }
        fs::write(dest_path, &dump)?;
        Ok(dest_path.to_path_buf())
    }

    /// Validates and flashes a `.ufw` image to the BR23 chip with full safety gates.
    ///
    /// When `dry_run` is `true`, performs every safety check and prints the exact flash plan
    /// without erasing or writing a single byte.
    pub fn flash_ufw<F>(
        &mut self,
        image: &UfwImage,
        backup_dir: &Path,
        dry_run: bool,
        mut on_status: F,
    ) -> Result<FlashReport, UbootError>
    where
        F: FnMut(&str),
    {
        // Gate 1: UFW integrity.
        if !image.is_valid() {
            return Err(UbootError::Safety(
                "UFW image failed header/table/entry CRC verification".into(),
            ));
        }
        let flash_bin = image
            .flash_bin()
            .ok_or_else(|| UbootError::Safety("UFW image contains no flash.bin entry".into()))?;

        // Gate 2: Chipkey match.
        let img_key = image.chipkey.ok_or_else(|| {
            UbootError::Safety("could not determine chipkey from UFW isd_config.ini".into())
        })?;
        if img_key != self.info.chip_key {
            return Err(UbootError::Safety(format!(
                "chipkey mismatch: device has 0x{:04X}, image '{}' has 0x{:04X} (use the {} variant!)",
                self.info.chip_key,
                image.file_name,
                img_key,
                if self.info.chip_key == 0xFFFF { "_No_Key" } else { "_Key" }
            )));
        }

        // Gate 3: Product identity match (prevents cross-flashing controller vs dongle!).
        let img_pid = if !image.flash_header_pid.is_empty() {
            &image.flash_header_pid
        } else {
            &image.product_id
        };
        if self.info.flash_product_id.is_empty() || img_pid.is_empty() {
            return Err(UbootError::Safety(format!(
                "missing product ID (device='{}', image='{}')",
                self.info.flash_product_id, img_pid
            )));
        }
        if self.info.flash_product_id != *img_pid {
            return Err(UbootError::Safety(format!(
                "DEVICE MISMATCH! Live flash says '{}', but UFW image is for '{}' — refusing to flash!",
                self.info.flash_product_id, img_pid
            )));
        }

        // Gate 4: Bounds & reserved area protection (never overwrite BTIF / VM / key_mac).
        let write_addr = image.eoffset_bytes();
        let write_len = flash_bin.len() as u32;
        let flash_total = self.info.flash_size_bytes.max(0x80000);
        // Reserve top 64 KB (VM 32KB + BTIF 4KB + key_mac 4KB).
        let safe_limit = flash_total.saturating_sub(0x10000);
        if write_addr.saturating_add(write_len) > safe_limit {
            return Err(UbootError::Safety(format!(
                "write region 0x{write_addr:X}..0x{:X} enters reserved BTIF/VM/key_mac area (limit 0x{safe_limit:X})",
                write_addr + write_len
            )));
        }

        if dry_run {
            on_status(&format!(
                "[DRY RUN] All safety gates PASSED: PID='{}', chipkey=0x{:04X}, would write {} bytes at 0x{write_addr:06X}..0x{:06X}",
                img_pid,
                img_key,
                write_len,
                write_addr + write_len
            ));
            return Ok(FlashReport {
                device: self.info.clone(),
                image_pid: img_pid.clone(),
                image_version: image.version.clone(),
                write_addr,
                write_len,
                backup_path: None,
                dry_run: true,
                verified_crc16: None,
            });
        }

        // Gate 5: Automatic full flash backup before any destructive operation.
        let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let backup_file = backup_dir.join(format!(
            "{}_{}_backup_{ts}.bin",
            self.info.flash_product_id,
            self.info.flash_version_str.replace('.', "_")
        ));
        on_status(&format!("Backing up live flash to {}...", backup_file.display()));
        self.backup_full_flash(&backup_file, |done, total| {
            if done.is_multiple_of(128 * 1024) || done == total {
                on_status(&format!("Backup: {} / {} KB", done / 1024, total / 1024));
            }
        })?;

        // Step 6: Erase target sectors (64K blocks where aligned, else 4K sectors).
        let saddr = write_addr & !0xFFF;
        let eaddr = (write_addr + write_len + 0xFFF) & !0xFFF;
        on_status(&format!("Erasing flash 0x{saddr:06X}..0x{eaddr:06X}..."));
        let mut cur = saddr;
        while cur < eaddr {
            if (cur & 0xFFFF) == 0 && (eaddr - cur) >= FLASH_BLOCK_64K {
                self.flash_erase_block_64k(cur)?;
                cur += FLASH_BLOCK_64K;
            } else {
                self.flash_erase_sector_4k(cur)?;
                cur += FLASH_SECTOR_4K;
            }
        }

        // Step 7: Write flash.bin in chunks.
        let chunk_max = self.info.usb_buf_size.min(512);
        on_status(&format!("Writing {} KB to flash @ 0x{write_addr:06X}...", write_len / 1024));
        let mut off = 0usize;
        while off < flash_bin.len() {
            let end = (off + chunk_max).min(flash_bin.len());
            self.flash_write_chunk(write_addr + off as u32, &flash_bin[off..end])?;
            off = end;
            if off.is_multiple_of(64 * 1024) || off == flash_bin.len() {
                on_status(&format!("Flashing: {} / {} KB", off / 1024, flash_bin.len() / 1024));
            }
        }

        // Step 8: Readback & CRC-16 verification.
        on_status("Verifying written flash via readback...");
        let expected_crc = crc16(flash_bin);
        let verify_read = self.flash_read(write_addr, flash_bin.len())?;
        let actual_crc = crc16(&verify_read);
        if actual_crc != expected_crc {
            return Err(UbootError::Safety(format!(
                "FLASH VERIFICATION FAILED! Expected CRC 0x{expected_crc:04X}, got 0x{actual_crc:04X}. Do NOT unplug; restore from {}",
                backup_file.display()
            )));
        }

        on_status(&format!(
            "Verification PASSED (CRC16 0x{actual_crc:04X}). Rebooting controller..."
        ));
        self.run_app_reboot()?;

        Ok(FlashReport {
            device: self.info.clone(),
            image_pid: img_pid.clone(),
            image_version: image.version.clone(),
            write_addr,
            write_len,
            backup_path: Some(backup_file),
            dry_run: false,
            verified_crc16: Some(actual_crc),
        })
    }
}

fn decode_jedec_flash_size(jedec_id: u32) -> u32 {
    // Standard JEDEC ID: capacity code is the low byte (0x13 = 512KB, 0x14 = 1MB, 0x15 = 2MB).
    let cap = jedec_id & 0xFF;
    if (16..=24).contains(&cap) {
        1u32 << cap
    } else {
        // Sometimes byte order in FC0A is reversed: check upper byte too.
        let cap_hi = (jedec_id >> 16) & 0xFF;
        if (16..=24).contains(&cap_hi) {
            1u32 << cap_hi
        } else {
            0x10_0000 // 1 MB default
        }
    }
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
