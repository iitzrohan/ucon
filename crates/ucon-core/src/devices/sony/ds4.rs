//! Native DualShock 4 driver (`054C:09CC` v2 & `054C:05C4` v1) over USB & Bluetooth.
//!
//! Works for genuine Sony DualShock 4 controllers AND third-party controllers
//! operating in DS4 mode (such as the GameSir Cyclone 2 in Blue DS4 mode), across
//! macOS, Windows, and Linux — supporting multiple simultaneous units.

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
pub const DS4_PID_V1: u16 = 0x05C4;
pub const DS4_PID_V2: u16 = 0x09CC;

pub struct Ds4Driver;

impl ControllerDriver for Ds4Driver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "sony.dualshock4",
            vendor: ControllerVendor::Sony,
            model_name: "DualShock 4",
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
        device.vid == SONY_VID && matches!(device.pid, DS4_PID_V1 | DS4_PID_V2)
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(Ds4Controller::connect_device(device)?))
    }
}

struct Ds4Shared {
    latest_state: Option<ControllerState>,
    state_count: u64,
    connected: bool,
    last_error: Option<String>,
    lightbar: Rgb,
}

pub struct Ds4Controller {
    transport: Arc<dyn HidTransport>,
    info: DiscoveredDevice,
    shared: Arc<Mutex<Ds4Shared>>,
    stop_flag: Arc<AtomicBool>,
    io_lock: Mutex<()>,
    reader_thread: Option<JoinHandle<()>>,
}

impl Ds4Controller {
    pub fn connect_device(target: &DiscoveredDevice) -> Result<Self, ControllerError> {
        let transport: Arc<dyn HidTransport> =
            Arc::from(open_os_hid_transport(target, None, Some(&[0x01, 0x11]))?);
        let mut info = transport.info().clone();
        if !target.id.is_empty() {
            info.id = target.id.clone();
        }
        info.driver_id = Some("sony.dualshock4".into());
        info.capabilities = Some(Ds4Driver.descriptor().capabilities);

        let initial_led = Rgb::new(45, 212, 191);
        let shared = Arc::new(Mutex::new(Ds4Shared {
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
        let is_bt = info.bus == ConnectionBus::Bluetooth;
        let reader_thread = thread::Builder::new()
            .name(format!("ucon-ds4-{}", info.id))
            .spawn(move || {
                while !r_stop.load(Ordering::Relaxed) {
                    match r_transport.read_timeout(Duration::from_millis(25)) {
                        Ok(raw) => {
                            let led = r_shared
                                .lock()
                                .map(|g| g.lightbar)
                                .unwrap_or(initial_led);
                            if let Some(st) = parse_ds4_report(&raw, led, is_bt)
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
            .map_err(|e| ControllerError::Protocol(format!("spawn ds4 reader: {e}")))?;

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
            .unwrap_or_else(|_| Rgb::new(45, 212, 191))
    }

    pub fn send_output(&self, left_strong: u8, right_weak: u8, rgb: Rgb) -> Result<(), ControllerError> {
        let _io = self.io_lock.lock().unwrap();
        let is_bt = self.info.bus == ConnectionBus::Bluetooth;
        let report = if is_bt {
            build_ds4_bt_output(left_strong, right_weak, rgb)
        } else {
            build_ds4_usb_output(left_strong, right_weak, rgb)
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

impl ActiveController for Ds4Controller {
    fn driver_id(&self) -> &'static str {
        "sony.dualshock4"
    }

    fn capabilities(&self) -> ControllerCapabilities {
        Ds4Driver.descriptor().capabilities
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
        let def_rgb = Rgb::new(45, 212, 191);
        self.set_lightbar(def_rgb)?;
        self.read_light_profile()
    }

    fn play_lights(&self) -> Result<(), ControllerError> {
        let prev = self.lightbar();
        for color in [
            Rgb::new(45, 212, 191),
            Rgb::new(56, 189, 248),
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

impl Drop for Ds4Controller {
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

pub fn parse_ds4_report(d: &[u8], lightbar: Rgb, is_bluetooth: bool) -> Option<ControllerState> {
    if d.is_empty() {
        return None;
    }
    let (base, has_extended) = match d[0] {
        0x01 if d.len() >= 10 => (0usize, d.len() >= 31),
        0x11 if d.len() >= 33 => (2usize, true),
        _ => return None,
    };

    let face = d[base + 5];
    let shoulders = d[base + 6];
    let system = d[base + 7];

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
            m: false,
        },
        left_trigger: d[base + 8],
        right_trigger: d[base + 9],
    };

    let (imu, charge_state, battery_level) = if has_extended {
        let vec3 = |off: usize| Vec3 {
            x: i16::from_le_bytes([d[off], d[off + 1]]),
            y: i16::from_le_bytes([d[off + 2], d[off + 3]]),
            z: i16::from_le_bytes([d[off + 4], d[off + 5]]),
        };
        let batt_byte = d[base + 30];
        let (charging, pct) = if !is_bluetooth && (batt_byte & 0x1F) == 0 {
            (0u8, 100u8)
        } else {
            let cable = (batt_byte & 0x10) != 0;
            let raw_lvl = batt_byte & 0x0F;
            let pct = if cable {
                (raw_lvl.saturating_mul(10)).min(100)
            } else {
                (raw_lvl.saturating_add(1).saturating_mul(10)).min(100)
            };
            (u8::from(cable && raw_lvl < 10), pct)
        };
        (
            Imu {
                counter: system >> 2,
                gyro: vec3(base + 13),
                accel: vec3(base + 19),
            },
            charging,
            pct,
        )
    } else {
        (Imu::default(), 0, 100)
    };

    Some(ControllerState {
        mapped: inputs,
        physical: inputs,
        imu,
        charge_state,
        battery_level,
        light_config_index: 0,
        leds: leds_from_rgb(lightbar),
        macro_recording: false,
        macro_record_target: None,
    })
}

fn build_ds4_usb_output(left_strong: u8, right_weak: u8, rgb: Rgb) -> Vec<u8> {
    let mut buf = vec![0u8; 32];
    buf[0] = 0x05;
    buf[1] = 0xFF;
    buf[4] = right_weak;
    buf[5] = left_strong;
    buf[6] = rgb.r;
    buf[7] = rgb.g;
    buf[8] = rgb.b;
    buf
}

fn build_ds4_bt_output(left_strong: u8, right_weak: u8, rgb: Rgb) -> Vec<u8> {
    let mut buf = vec![0u8; 78];
    buf[0] = 0x11;
    buf[1] = 0xC0;
    buf[2] = 0x00;
    buf[3] = 0x07;
    buf[6] = right_weak;
    buf[7] = left_strong;
    buf[8] = rgb.r;
    buf[9] = rgb.g;
    buf[10] = rgb.b;
    let crc = sony_bt_crc32(&buf[..74]);
    buf[74..78].copy_from_slice(&crc.to_le_bytes());
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ds4_usb_report_01() {
        let mut raw = vec![0u8; 64];
        raw[0] = 0x01;
        raw[1] = 128;
        raw[2] = 0;
        raw[3] = 255;
        raw[4] = 128;
        raw[5] = 0x20 | 0x02;
        raw[6] = 0x01 | 0x20;
        raw[7] = 0x01;
        raw[8] = 200;
        raw[9] = 50;
        raw[13..15].copy_from_slice(&(-1234i16).to_le_bytes());
        raw[30] = 0x18;
        let st = parse_ds4_report(&raw, Rgb::new(10, 20, 30), false).unwrap();
        assert_eq!(st.physical.hat, Hat::Right);
        assert!(st.physical.buttons.a);
        assert!(st.physical.buttons.lb);
        assert!(st.physical.buttons.menu);
        assert!(st.physical.buttons.home);
        assert_eq!(st.physical.left_trigger, 200);
        assert_eq!(st.physical.right_trigger, 50);
        assert_eq!(st.imu.gyro.x, -1234);
        assert_eq!(st.battery_level, 80);
        assert_eq!(st.charge_state, 1);

        raw[30] = 0x00;
        let st_wired = parse_ds4_report(&raw, Rgb::new(10, 20, 30), false).unwrap();
        assert_eq!(st_wired.battery_level, 100);
        assert_eq!(st_wired.charge_state, 0);
    }
}
