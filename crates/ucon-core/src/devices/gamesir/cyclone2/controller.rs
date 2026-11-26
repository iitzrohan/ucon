//! High-level Cyclone 2 controller session managing heartbeat, live telemetry,
//! reliable command request/response with retries, profile caching & diff-writes,
//! and full JSON backup/restore.

use crate::constants::{
    GAME_PROFILE_SIZE, LIGHT_PROFILE_SIZE, RESPONSE_REPORT_ID, STATE_REPORT_ID, cmd, cmd_name,
    profile_id,
};
use crate::lighting::{
    LightAnimation, LightPreset, LightProfile, Rgb, decode_light_profile, encode_light_profile,
};
use crate::profile::{GameProfile, ProfileResetSection, decode_game_profile, encode_game_profile};
use crate::protocol::{
    self, FirmwareVersion, MacroRecordState, MacroTarget, Packet, ProfileChange, diff_range,
};
use crate::state::{Cyclone2State, parse_state};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError, open_cyclone2_transport};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ControllerError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("command {0} timed out after retries")]
    Timeout(String),
    #[error("invalid profile number {0} (expected 1..=5 or 32)")]
    InvalidProfile(u8),
    #[error("{0}")]
    Unsupported(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FullBackup {
    pub schema_version: u32,
    pub timestamp: String,
    pub device_pid: u16,
    pub firmware: FirmwareVersion,
    pub active_profile: u8,
    pub game_profiles: HashMap<u8, GameProfile>,
    pub light_profile: LightProfile,
}

struct SharedState {
    latest_state: Option<Cyclone2State>,
    state_count: u64,
    last_state_at: Option<Instant>,
    responses: Vec<Vec<u8>>,
    profile_changes: Vec<ProfileChange>,
    connected: bool,
    last_error: Option<String>,
}

pub struct Cyclone2 {
    transport: Arc<dyn HidTransport>,
    shared: Arc<Mutex<SharedState>>,
    stop_flag: Arc<AtomicBool>,
    test_mode: Arc<AtomicBool>,
    profile_cache: Mutex<HashMap<u8, Vec<u8>>>,
    io_lock: Mutex<()>,
    reader_thread: Option<JoinHandle<()>>,
    heartbeat_thread: Option<JoinHandle<()>>,
}

impl Cyclone2 {
    /// Connect to the first compatible Cyclone 2 across USB XInput, 2.4G Dongle,
    /// DualShock 4 (USB/Bluetooth), or DirectInput (USB/Bluetooth), and start telemetry + heartbeat.
    pub fn connect() -> Result<Self, ControllerError> {
        Self::connect_with_target(None)
    }

    /// Connect to a specific discovered Cyclone 2 instance (supports multiple simultaneous units).
    pub fn connect_device(target: &DiscoveredDevice) -> Result<Self, ControllerError> {
        Self::connect_with_target(Some(target))
    }

    fn connect_with_target(target: Option<&DiscoveredDevice>) -> Result<Self, ControllerError> {
        let transport: Arc<dyn HidTransport> = Arc::from(open_cyclone2_transport(
            target,
            Some(&[RESPONSE_REPORT_ID, STATE_REPORT_ID]),
        )?);
        let shared = Arc::new(Mutex::new(SharedState {
            latest_state: None,
            state_count: 0,
            last_state_at: None,
            responses: Vec::new(),
            profile_changes: Vec::new(),
            connected: true,
            last_error: None,
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let test_mode = Arc::new(AtomicBool::new(false));

        // Send an initial heartbeat immediately so the pad wakes its config/state channel.
        transport.write(&protocol::heartbeat(false))?;

        let r_transport = Arc::clone(&transport);
        let r_shared = Arc::clone(&shared);
        let r_stop = Arc::clone(&stop_flag);
        let reader_thread = thread::Builder::new()
            .name("cyclone2-reader".into())
            .spawn(move || {
                while !r_stop.load(Ordering::Relaxed) {
                    match r_transport.read_timeout(Duration::from_millis(25)) {
                        Ok(raw) => {
                            if let Some(st) = parse_state(&raw) {
                                if let Ok(mut guard) = r_shared.lock() {
                                    guard.latest_state = Some(st);
                                    guard.state_count += 1;
                                    guard.last_state_at = Some(Instant::now());
                                }
                            } else if protocol::is_response(&raw) {
                                if raw.len() >= 2 && raw[1] == cmd::PROFILE_CHANGED {
                                    if let Some(ch) = protocol::parse_profile_change(&raw)
                                        && let Ok(mut guard) = r_shared.lock()
                                    {
                                        guard.profile_changes.push(ch);
                                    }
                                } else if !protocol::is_notification(&raw)
                                    && let Ok(mut guard) = r_shared.lock()
                                {
                                    if guard.responses.len() > 128 {
                                        guard.responses.drain(0..64);
                                    }
                                    guard.responses.push(raw);
                                }
                            }
                        }
                        Err(TransportError::Timeout) => {}
                        Err(e) => {
                            if let Ok(mut guard) = r_shared.lock() {
                                guard.connected = false;
                                guard.last_error = Some(e.to_string());
                            }
                            break;
                        }
                    }
                }
            })
            .map_err(|e| ControllerError::Protocol(format!("spawn reader: {e}")))?;

        let h_transport = Arc::clone(&transport);
        let h_shared = Arc::clone(&shared);
        let h_stop = Arc::clone(&stop_flag);
        let h_test = Arc::clone(&test_mode);
        let heartbeat_thread = thread::Builder::new()
            .name("cyclone2-heartbeat".into())
            .spawn(move || {
                let mut next = Instant::now() + Duration::from_millis(900);
                while !h_stop.load(Ordering::Relaxed) {
                    if Instant::now() >= next {
                        let tm = h_test.load(Ordering::Relaxed);
                        if let Err(e) = h_transport.write(&protocol::heartbeat(tm)) {
                            if let Ok(mut guard) = h_shared.lock() {
                                guard.connected = false;
                                guard.last_error = Some(e.to_string());
                            }
                            break;
                        }
                        next = Instant::now() + Duration::from_millis(900);
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            })
            .map_err(|e| ControllerError::Protocol(format!("spawn heartbeat: {e}")))?;

        Ok(Self {
            transport,
            shared,
            stop_flag,
            test_mode,
            profile_cache: Mutex::new(HashMap::new()),
            io_lock: Mutex::new(()),
            reader_thread: Some(reader_thread),
            heartbeat_thread: Some(heartbeat_thread),
        })
    }

    pub fn device_info(&self) -> &DiscoveredDevice {
        self.transport.info()
    }

    pub fn is_connected(&self) -> bool {
        self.shared.lock().map(|g| g.connected).unwrap_or(false)
    }

    pub fn last_error(&self) -> Option<String> {
        self.shared.lock().ok().and_then(|g| g.last_error.clone())
    }

    pub fn latest_state(&self) -> Option<Cyclone2State> {
        self.shared.lock().ok().and_then(|g| g.latest_state.clone())
    }

    pub fn state_packet_count(&self) -> u64 {
        self.shared.lock().map(|g| g.state_count).unwrap_or(0)
    }

    pub fn take_profile_changes(&self) -> Vec<ProfileChange> {
        if let Ok(mut g) = self.shared.lock() {
            let changes = std::mem::take(&mut g.profile_changes);
            if !changes.is_empty()
                && let Ok(mut cache) = self.profile_cache.lock()
            {
                for c in &changes {
                    if c.profile_num == profile_id::CURRENT_NOTIFY {
                        cache.clear();
                    } else {
                        cache.remove(&c.profile_num);
                    }
                }
            }
            changes
        } else {
            Vec::new()
        }
    }

    pub fn set_test_mode(&self, enabled: bool) -> Result<(), ControllerError> {
        self.test_mode.store(enabled, Ordering::Relaxed);
        self.transport.write(&protocol::heartbeat(enabled))?;
        Ok(())
    }

    pub fn send_raw(&self, pkt: &Packet) -> Result<(), ControllerError> {
        let _guard = self.io_lock.lock().unwrap();
        self.transport.write(pkt)?;
        Ok(())
    }

    /// Sends a command and waits for a matching `0x10` reply with retries (up to 10×200ms).
    pub fn request<F>(&self, pkt: &Packet, matcher: F) -> Result<Vec<u8>, ControllerError>
    where
        F: Fn(&[u8]) -> bool,
    {
        let _guard = self.io_lock.lock().unwrap();
        // Drain stale non-matching replies before sending.
        if let Ok(mut s) = self.shared.lock() {
            s.responses.clear();
        }
        for _attempt in 0..10 {
            self.transport.write(pkt)?;
            let deadline = Instant::now() + Duration::from_millis(220);
            while Instant::now() < deadline {
                if let Ok(mut s) = self.shared.lock() {
                    if !s.connected {
                        return Err(ControllerError::Transport(TransportError::Disconnected(
                            s.last_error
                                .clone()
                                .unwrap_or_else(|| "disconnected".into()),
                        )));
                    }
                    if let Some(pos) = s
                        .responses
                        .iter()
                        .position(|r| !protocol::is_busy_ack(r) && matcher(r))
                    {
                        return Ok(s.responses.remove(pos));
                    }
                    // If busy ack was received, break early to retry.
                    if s.responses.iter().any(|r| protocol::is_busy_ack(r)) {
                        s.responses.retain(|r| !protocol::is_busy_ack(r));
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(4));
            }
        }
        Err(ControllerError::Timeout(cmd_name(pkt[1]).to_string()))
    }

    pub fn read_firmware_version(&self) -> Result<FirmwareVersion, ControllerError> {
        let resp = self.request(&protocol::read_fw_version(), |r| {
            r.len() >= 2 && r[1] == cmd::READ_FW_VERSION_ACK
        })?;
        Ok(protocol::parse_fw_version(&resp))
    }

    pub fn read_current_profile(&self) -> Result<u8, ControllerError> {
        let resp = self.request(&protocol::read_current_profile(), |r| {
            r.len() >= 3 && r[1] == cmd::READ_CURRENT_PROFILE_ACK
        })?;
        Ok(resp[2])
    }

    pub fn switch_profile(&self, profile_num: u8) -> Result<(), ControllerError> {
        if !(1..=5).contains(&profile_num) {
            return Err(ControllerError::InvalidProfile(profile_num));
        }
        self.request(&protocol::switch_profile(profile_num), |r| {
            r.len() >= 3 && r[1] == cmd::ACK && r[2] == 0
        })?;
        Ok(())
    }

    fn expected_profile_size(profile_num: u8) -> Result<usize, ControllerError> {
        match profile_num {
            1..=5 => Ok(GAME_PROFILE_SIZE),
            profile_id::LIGHT => Ok(LIGHT_PROFILE_SIZE),
            _ => Err(ControllerError::InvalidProfile(profile_num)),
        }
    }

    pub fn read_profile_raw(&self, profile_num: u8) -> Result<Vec<u8>, ControllerError> {
        let size = Self::expected_profile_size(profile_num)?;
        let mut out = vec![0u8; size];
        for pkt in protocol::read_profile_packets(profile_num, size) {
            let expected_off = ((pkt[3] as usize) << 8) | (pkt[4] as usize);
            let resp = self.request(&pkt, |r| {
                r.len() >= 6
                    && r[1] == cmd::READ_PROFILE_ACK
                    && r[2] == profile_num
                    && (((r[3] as usize) << 8) | (r[4] as usize)) == expected_off
            })?;
            let chunk = protocol::parse_profile_chunk(&resp)
                .ok_or_else(|| ControllerError::Protocol("malformed profile chunk".into()))?;
            let end = (chunk.offset + chunk.data.len()).min(size);
            out[chunk.offset..end].copy_from_slice(&chunk.data[..end - chunk.offset]);
        }
        if let Ok(mut cache) = self.profile_cache.lock() {
            cache.insert(profile_num, out.clone());
        }
        Ok(out)
    }

    /// Writes `data` at `offset` in `profile_num`.
    /// Note: Game profiles `1..=4` only accept writes when active on Cyclone 2; this switches first.
    pub fn write_profile_raw(
        &self,
        profile_num: u8,
        offset: usize,
        data: &[u8],
    ) -> Result<(), ControllerError> {
        let size = Self::expected_profile_size(profile_num)?;
        if offset + data.len() > size {
            return Err(ControllerError::Protocol(format!(
                "write {offset}+{} exceeds profile size {size}",
                data.len()
            )));
        }
        if (1..=4).contains(&profile_num) {
            let current = self.read_current_profile().unwrap_or(0);
            if current != profile_num {
                self.switch_profile(profile_num)?;
                thread::sleep(Duration::from_millis(30));
            }
        }
        for pkt in protocol::write_profile_packets(profile_num, offset, data) {
            self.request(&pkt, |r| r.len() >= 3 && r[1] == cmd::ACK && r[2] == 0)?;
        }
        if let Ok(mut cache) = self.profile_cache.lock()
            && let Some(cached) = cache.get_mut(&profile_num)
        {
            cached[offset..offset + data.len()].copy_from_slice(data);
        }
        Ok(())
    }

    /// Writes only the changed byte range of a full profile image (faster and gentler on flash).
    pub fn write_profile_image(
        &self,
        profile_num: u8,
        image: &[u8],
    ) -> Result<bool, ControllerError> {
        let prev = {
            let cached = self
                .profile_cache
                .lock()
                .ok()
                .and_then(|c| c.get(&profile_num).cloned());
            match cached {
                Some(v) => v,
                None => self.read_profile_raw(profile_num)?,
            }
        };
        if let Some((start, end)) = diff_range(&prev, image) {
            self.write_profile_raw(profile_num, start, &image[start..=end])?;
            if let Ok(mut cache) = self.profile_cache.lock() {
                cache.insert(profile_num, image.to_vec());
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn read_game_profile(&self, profile_num: u8) -> Result<GameProfile, ControllerError> {
        let raw = self.read_profile_raw(profile_num)?;
        decode_game_profile(&raw).map_err(ControllerError::Protocol)
    }

    pub fn write_game_profile(
        &self,
        profile_num: u8,
        profile: &GameProfile,
    ) -> Result<bool, ControllerError> {
        let img = encode_game_profile(profile);
        self.write_profile_image(profile_num, &img)
    }

    pub fn reset_game_profile(
        &self,
        profile_num: u8,
        section: ProfileResetSection,
    ) -> Result<GameProfile, ControllerError> {
        let gp = if section == ProfileResetSection::All {
            GameProfile::factory_default()
        } else {
            let mut cur = self.read_game_profile(profile_num)?;
            cur.reset_section(section);
            cur
        };
        self.write_game_profile(profile_num, &gp)?;
        Ok(gp)
    }

    pub fn read_light_profile(&self) -> Result<LightProfile, ControllerError> {
        let raw = self.read_profile_raw(profile_id::LIGHT)?;
        decode_light_profile(&raw).map_err(ControllerError::Protocol)
    }

    pub fn write_light_profile(&self, profile: &LightProfile) -> Result<bool, ControllerError> {
        let img = encode_light_profile(profile);
        self.write_profile_image(profile_id::LIGHT, &img)
    }

    pub fn reset_light_profile(&self) -> Result<LightProfile, ControllerError> {
        let def = LightProfile::factory_default();
        self.write_light_profile(&def)?;
        let _ = self.play_lights();
        Ok(def)
    }

    pub fn apply_light_preset(
        &self,
        preset: LightPreset,
        slot: Option<u8>,
        brightness: Option<u8>,
    ) -> Result<LightProfile, ControllerError> {
        let mut lp = self.read_light_profile()?;
        let target = slot.unwrap_or(lp.active_animation).min(3) as usize;
        let br = brightness.unwrap_or(lp.animations[target].brightness);
        lp.animations[target] = preset.apply(br);
        lp.active_animation = target as u8;
        self.write_light_profile(&lp)?;
        let _ = self.play_lights();
        Ok(lp)
    }

    pub fn set_static_color(
        &self,
        color: Rgb,
        slot: Option<u8>,
        brightness: Option<u8>,
    ) -> Result<LightProfile, ControllerError> {
        let mut lp = self.read_light_profile()?;
        let target = slot.unwrap_or(lp.active_animation).min(3) as usize;
        let br = brightness.unwrap_or(lp.animations[target].brightness);
        let mut anim = LightAnimation {
            keyframe_count: 1,
            effect_count: 5,
            speed: 10,
            brightness: br.min(100),
            ..Default::default()
        };
        anim.frames[0] = crate::lighting::LightFrame::solid(color);
        lp.animations[target] = anim;
        lp.active_animation = target as u8;
        self.write_light_profile(&lp)?;
        let _ = self.play_lights();
        Ok(lp)
    }

    pub fn play_lights(&self) -> Result<(), ControllerError> {
        self.send_raw(&protocol::set_light_status(true, 1))
    }

    pub fn show_light_frame(&self, frame_zero_based: u8) -> Result<(), ControllerError> {
        self.send_raw(&protocol::set_light_status(false, frame_zero_based.saturating_add(1)))
    }

    pub fn vibrate(&self, left: u8, right: u8) -> Result<(), ControllerError> {
        self.send_raw(&protocol::vibrate(left, right))
    }

    pub fn vibrate_pulse(&self, left: u8, right: u8, duration_ms: u64) -> Result<(), ControllerError> {
        self.vibrate(left, right)?;
        if duration_ms > 0 {
            thread::sleep(Duration::from_millis(duration_ms));
            self.vibrate(0, 0)?;
        }
        Ok(())
    }

    pub fn set_macro_recording(
        &self,
        target: MacroTarget,
        state: MacroRecordState,
    ) -> Result<(), ControllerError> {
        self.send_raw(&protocol::set_macro_record(target, state))
    }

    pub fn set_calibration_state(&self, state: u8) -> Result<(), ControllerError> {
        self.send_raw(&protocol::set_calibration_state(state))
    }

    /// Reboot the Cyclone 2 into JieLi BR23 UBOOT mass-storage bootloader (`4c4a:2342`).
    pub fn reboot_into_uboot(&self) -> Result<(), ControllerError> {
        self.send_raw(&protocol::quick_update())
    }

    /// Snapshot all 4 game profiles, Shift layer (5), and lighting profile (32).
    pub fn export_backup(&self) -> Result<FullBackup, ControllerError> {
        let firmware = self.read_firmware_version()?;
        let active_profile = self.read_current_profile()?;
        let mut game_profiles = HashMap::new();
        for p in 1..=5 {
            game_profiles.insert(p, self.read_game_profile(p)?);
        }
        let light_profile = self.read_light_profile()?;
        Ok(FullBackup {
            schema_version: 1,
            timestamp: chrono::Utc::now().to_rfc3339(),
            device_pid: self.device_info().pid,
            firmware,
            active_profile,
            game_profiles,
            light_profile,
        })
    }

    /// Restore all profiles and lighting from a `FullBackup`.
    pub fn restore_backup(&self, backup: &FullBackup) -> Result<(), ControllerError> {
        for p in 1..=5 {
            if let Some(gp) = backup.game_profiles.get(&p) {
                self.write_game_profile(p, gp)?;
            }
        }
        self.write_light_profile(&backup.light_profile)?;
        if (1..=4).contains(&backup.active_profile) {
            self.switch_profile(backup.active_profile)?;
        }
        Ok(())
    }

    /// Wait up to `timeout` until at least one `0x12` state packet arrives.
    pub fn wait_for_state(&self, timeout: Duration) -> Option<Cyclone2State> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(st) = self.latest_state() {
                return Some(st);
            }
            thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

impl Drop for Cyclone2 {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.heartbeat_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.reader_thread.take() {
            let _ = h.join();
        }
    }
}
