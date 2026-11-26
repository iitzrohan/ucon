//! Native Sony DualSense (`054C:0CE6`) & DualSense Edge (`054C:0DF2`) driver
//! over USB (`0x01` in / `0x02` out) and Bluetooth (`0x31` in/out with IEEE CRC-32).
//!
//! Streams live sticks, analog triggers, all buttons, D-Pad, 6-axis IMU (gyro + accel),
//! battery level & charging status, dual haptic rumble, and RGB lightbar control across
//! macOS, Windows, and Linux.

use super::sony_bt_crc32;
use crate::controller::ControllerError;
use crate::driver::{
    ActiveController, ConnectionBus, ControllerCapabilities, ControllerDescriptor,
    ControllerDriver, ControllerVendor,
};
use crate::lighting::{LightFrame, LightProfile, Rgb};
use crate::state::{Buttons, ControllerState, Hat, Imu, Inputs, LiveLeds, StickPos, Vec3};
use crate::transport::{DiscoveredDevice, HidTransport, TransportError, open_os_hid_transport};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const SONY_VID: u16 = 0x054C;
pub const DUALSENSE_PID: u16 = 0x0CE6;
pub const DUALSENSE_EDGE_PID: u16 = 0x0DF2;

pub struct DualSenseDriver;

impl ControllerDriver for DualSenseDriver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "sony.dualsense",
            vendor: ControllerVendor::Sony,
            model_name: "Sony DualSense",
            config_usage_page: None,
            capabilities: ControllerCapabilities {
                profiles: false,
                lighting: true,
                rumble: true,
                gyro: true,
                macros: false,
                calibration: false,
                firmware_update: false,
                back_buttons_telemetry: false,
            },
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        device.vid == SONY_VID && matches!(device.pid, DUALSENSE_PID | DUALSENSE_EDGE_PID)
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(DualSenseController::connect_device(device)?))
    }
}

struct DualSenseShared {
    latest_state: Option<ControllerState>,
    state_count: u64,
    connected: bool,
    last_error: Option<String>,
    lightbar: Rgb,
}

pub struct DualSenseController {
    transport: Arc<dyn HidTransport>,
    info: DiscoveredDevice,
    shared: Arc<Mutex<DualSenseShared>>,
    stop_flag: Arc<AtomicBool>,
    io_lock: Mutex<()>,
    reader_thread: Option<JoinHandle<()>>,
}

impl DualSenseController {
    pub fn connect_device(target: &DiscoveredDevice) -> Result<Self, ControllerError> {
        let transport: Arc<dyn HidTransport> =
            Arc::from(open_os_hid_transport(target, None, Some(&[0x01, 0x31]))?);
        let mut info = transport.info().clone();
        if !target.id.is_empty() {
            info.id = target.id.clone();
        }
        info.driver_id = Some("sony.dualsense".into());
        info.capabilities = Some(DualSenseDriver.descriptor().capabilities);

        let initial_led = Rgb::new(56, 189, 248);
        let shared = Arc::new(Mutex::new(DualSenseShared {
            latest_state: None,
            state_count: 0,
            connected: true,
            last_error: None,
            lightbar: initial_led,
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let r_transport = Arc::clone(&transport);
        let r_shared = Arc::clone(&shared);
        let r_stop = Arc::clone(&stop_flag);
        let reader_thread = thread::Builder::new()
            .name(format!("ucon-ds5-{}", info.id))
            .spawn(move || {
                while !r_stop.load(Ordering::Relaxed) {
                    match r_transport.read_timeout(Duration::from_millis(25)) {
                        Ok(raw) => {
                            let led = r_shared
                                .lock()
                                .map(|g| g.lightbar)
                                .unwrap_or(initial_led);
                            if let Some(st) = parse_dualsense_report(&raw, led)
                                && let Ok(mut guard) = r_shared.lock()
                            {
                                guard.latest_state = Some(st);
                                guard.state_count += 1;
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
            .map_err(|e| ControllerError::Protocol(format!("spawn dualsense reader: {e}")))?;

        Ok(Self {
            transport,
            info,
            shared,
            stop_flag,
            io_lock: Mutex::new(()),
            reader_thread: Some(reader_thread),
        })
    }

    pub fn lightbar(&self) -> Rgb {
        self.shared
            .lock()
            .map(|g| g.lightbar)
            .unwrap_or_else(|_| Rgb::new(56, 189, 248))
    }

    pub fn send_output(&self, left_strong: u8, right_weak: u8, rgb: Rgb) -> Result<(), ControllerError> {
        let _io = self.io_lock.lock().unwrap();
        let is_bt = self.info.bus == ConnectionBus::Bluetooth;
        let report = if is_bt {
            build_ds5_bt_output(left_strong, right_weak, rgb)
        } else {
            build_ds5_usb_output(left_strong, right_weak, rgb)
        };
        self.transport.write(&report)?;
        if let Ok(mut guard) = self.shared.lock() {
            guard.lightbar = rgb;
            if let Some(st) = &mut guard.latest_state {
                st.leds = leds_from_rgb(rgb);
            }
        }
        Ok(())
    }

    pub fn set_lightbar(&self, rgb: Rgb) -> Result<(), ControllerError> {
        self.send_output(0, 0, rgb)
    }
}

impl ActiveController for DualSenseController {
    fn driver_id(&self) -> &'static str {
        "sony.dualsense"
    }

    fn capabilities(&self) -> ControllerCapabilities {
        DualSenseDriver.descriptor().capabilities
    }

    fn device_info(&self) -> &DiscoveredDevice {
        &self.info
    }

    fn is_connected(&self) -> bool {
        self.shared.lock().map(|g| g.connected).unwrap_or(false)
    }

    fn last_error(&self) -> Option<String> {
        self.shared.lock().ok().and_then(|g| g.last_error.clone())
    }

    fn latest_state(&self) -> Option<ControllerState> {
        self.shared.lock().ok().and_then(|g| g.latest_state.clone())
    }

    fn state_packet_count(&self) -> u64 {
        self.shared.lock().map(|g| g.state_count).unwrap_or(0)
    }

    fn read_light_profile(&self) -> Result<LightProfile, ControllerError> {
        let mut lp = LightProfile::default();
        let rgb = self.lightbar();
        for frame in &mut lp.animations[0].frames {
            *frame = LightFrame::solid(rgb);
        }
        Ok(lp)
    }

    fn write_light_profile(&self, profile: &LightProfile) -> Result<bool, ControllerError> {
        let idx = (profile.active_animation as usize)
            .min(profile.animations.len().saturating_sub(1));
        let anim = &profile.animations[idx];
        let raw = anim.frames.first().map(|f| f.home).unwrap_or_default();
        let scale = f32::from(anim.brightness.min(100)) / 100.0;
        let rgb = Rgb::new(
            (f32::from(raw.r) * scale).round() as u8,
            (f32::from(raw.g) * scale).round() as u8,
            (f32::from(raw.b) * scale).round() as u8,
        );
        self.set_lightbar(rgb)?;
        Ok(true)
    }

    fn reset_light_profile(&self) -> Result<LightProfile, ControllerError> {
        let def_rgb = Rgb::new(56, 189, 248);
        self.set_lightbar(def_rgb)?;
        self.read_light_profile()
    }

    fn play_lights(&self) -> Result<(), ControllerError> {
        let prev = self.lightbar();
        for color in [
            Rgb::new(56, 189, 248),
            Rgb::new(45, 212, 191),
            Rgb::new(168, 85, 247),
            prev,
        ] {
            let _ = self.set_lightbar(color);
            thread::sleep(Duration::from_millis(160));
        }
        Ok(())
    }

    fn vibrate(&self, left: u8, right: u8) -> Result<(), ControllerError> {
        self.send_output(left, right, self.lightbar())
    }
}

impl Drop for DualSenseController {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.reader_thread.take() {
            let _ = h.join();
        }
    }
}

fn bit(byte: u8, n: u8) -> bool {
    (byte & (1 << n)) != 0
}

fn leds_from_rgb(rgb: Rgb) -> LiveLeds {
    LiveLeds {
        home: rgb,
        lower_left: rgb,
        lower_right: rgb,
        upper_left: rgb,
        upper_right: rgb,
    }
}

/// Parse Sony DualSense USB (`0x01`, 64 B) or Bluetooth (`0x31`, 78 B; short `0x01`, 10 B) reports.
pub fn parse_dualsense_report(d: &[u8], lightbar: Rgb) -> Option<ControllerState> {
    if d.is_empty() {
        return None;
    }

    // Short BT report 0x01 (10 bytes) shares the DS4 basic layout: LX, LY, RX, RY, face, shoulders, sys, L2, R2.
    if d[0] == 0x01 && d.len() < 48 {
        if d.len() < 10 {
            return None;
        }
        let face = d[5];
        let shoulders = d[6];
        let system = d[7];
        let inputs = Inputs {
            left_stick: StickPos::from_raw(d[1], d[2]),
            right_stick: StickPos::from_raw(d[3], d[4]),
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
                l4: false,
                r4: false,
                m: false,
            },
            left_trigger: d[8],
            right_trigger: d[9],
        };
        return Some(ControllerState {
            mapped: inputs,
            physical: inputs,
            imu: Imu::default(),
            charge_state: 0,
            battery_level: 100,
            light_config_index: 0,
            leds: leds_from_rgb(lightbar),
            macro_recording: false,
            macro_record_target: None,
        });
    }

    // Full USB (0x01, base=0) or Full BT (0x31, base=1)
    let base = match d[0] {
        0x01 if d.len() >= 54 => 0usize,
        0x31 if d.len() >= 55 => 1usize,
        _ => return None,
    };

    let face = d[base + 8];
    let shoulders = d[base + 9];
    let system = d[base + 10];

    let inputs = Inputs {
        left_stick: StickPos::from_raw(d[base + 1], d[base + 2]),
        right_stick: StickPos::from_raw(d[base + 3], d[base + 4]),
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
            l4: false,
            r4: false,
            m: bit(system, 2), // Mic mute button
        },
        left_trigger: d[base + 5],
        right_trigger: d[base + 6],
    };

    let vec3 = |off: usize| Vec3 {
        x: i16::from_le_bytes([d[off], d[off + 1]]),
        y: i16::from_le_bytes([d[off + 2], d[off + 3]]),
        z: i16::from_le_bytes([d[off + 4], d[off + 5]]),
    };

    let batt = d[base + 53];
    let raw_lvl = batt & 0x0F;
    let state_nibble = (batt >> 4) & 0x0F;
    let (charge_state, battery_level) = match state_nibble {
        0x01 => (1, ((raw_lvl.saturating_mul(10)).saturating_add(5)).min(100)),
        0x02 => (0, 100),
        _ => (0, ((raw_lvl.saturating_mul(10)).saturating_add(5)).min(100)),
    };

    Some(ControllerState {
        mapped: inputs,
        physical: inputs,
        imu: Imu {
            counter: d[base + 7],
            gyro: vec3(base + 16),
            accel: vec3(base + 22),
        },
        charge_state,
        battery_level,
        light_config_index: 0,
        leds: leds_from_rgb(lightbar),
        macro_recording: false,
        macro_record_target: None,
    })
}

fn build_ds5_usb_output(left_strong: u8, right_weak: u8, rgb: Rgb) -> Vec<u8> {
    let mut buf = vec![0u8; 48];
    buf[0] = 0x02; // USB Output Report ID
    buf[1] = 0x03; // valid_flag0: compatible vibration + haptics
    buf[2] = 0x04; // valid_flag1: lightbar RGB
    buf[3] = right_weak;
    buf[4] = left_strong;
    buf[45] = rgb.r;
    buf[46] = rgb.g;
    buf[47] = rgb.b;
    buf
}

fn build_ds5_bt_output(left_strong: u8, right_weak: u8, rgb: Rgb) -> Vec<u8> {
    let mut buf = vec![0u8; 78];
    buf[0] = 0x31; // BT Output Report ID
    buf[1] = 0x02; // tag
    buf[2] = 0x03; // valid_flag0
    buf[3] = 0x04; // valid_flag1
    buf[4] = right_weak;
    buf[5] = left_strong;
    buf[46] = rgb.r;
    buf[47] = rgb.g;
    buf[48] = rgb.b;
    let crc = sony_bt_crc32(&buf[..74]);
    buf[74..78].copy_from_slice(&crc.to_le_bytes());
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dualsense_usb_and_bt_reports() {
        let mut usb = vec![0u8; 64];
        usb[0] = 0x01;
        usb[1] = 128;
        usb[2] = 255;
        usb[3] = 64;
        usb[4] = 128;
        usb[5] = 240; // L2
        usb[6] = 120; // R2
        usb[8] = 0x80 | 0x04; // Triangle + D-Pad Down
        usb[9] = 0x02 | 0x10; // R1 + Create
        usb[10] = 0x01 | 0x04; // PS + Mute
        usb[16..18].copy_from_slice(&512i16.to_le_bytes());
        usb[53] = 0x17; // charging, level 7 -> 75%
        let st = parse_dualsense_report(&usb, Rgb::new(1, 2, 3)).unwrap();
        assert_eq!(st.physical.hat, Hat::Down);
        assert!(st.physical.buttons.y);
        assert!(st.physical.buttons.rb);
        assert!(st.physical.buttons.view);
        assert!(st.physical.buttons.home);
        assert!(st.physical.buttons.m);
        assert_eq!(st.physical.left_trigger, 240);
        assert_eq!(st.physical.right_trigger, 120);
        assert_eq!(st.imu.gyro.x, 512);
        assert_eq!(st.charge_state, 1);
        assert_eq!(st.battery_level, 75);

        // BT report 0x31 shifts payload by +1
        let mut bt = vec![0u8; 78];
        bt[0] = 0x31;
        bt[2..65].copy_from_slice(&usb[1..64]);
        let st_bt = parse_dualsense_report(&bt, Rgb::new(1, 2, 3)).unwrap();
        assert_eq!(st_bt.physical.left_trigger, 240);
        assert_eq!(st_bt.imu.gyro.x, 512);
    }
}
