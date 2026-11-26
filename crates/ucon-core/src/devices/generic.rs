//! Universal Generic HID Gamepad live driver & third-party controller descriptors
//! (8BitDo, Nintendo Switch Pro, Microsoft Xbox, Logitech, Flydigi, and any standard HID gamepad).
//!
//! On macOS, uses Apple IOKit's parsed HID element stream (`IOHIDDeviceRegisterInputValueCallback`)
//! so sticks, triggers, D-Pad, and buttons normalize cleanly across arbitrary HID report descriptors.

use crate::controller::ControllerError;
use crate::driver::{
    ActiveController, ControllerCapabilities, ControllerDescriptor, ControllerDriver,
    ControllerVendor,
};
use crate::lighting::Rgb;
use crate::state::{Buttons, ControllerState, Hat, Imu, Inputs, LiveLeds, StickPos};
use crate::transport::DiscoveredDevice;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn live_only_caps() -> ControllerCapabilities {
    ControllerCapabilities {
        profiles: false,
        lighting: false,
        rumble: false,
        gyro: false,
        macros: false,
        calibration: false,
        firmware_update: false,
        back_buttons_telemetry: false,
    }
}

pub struct EightBitDoDriver;

impl ControllerDriver for EightBitDoDriver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "eightbitdo.hid",
            vendor: ControllerVendor::EightBitDo,
            model_name: "8BitDo Controller",
            config_usage_page: None,
            capabilities: live_only_caps(),
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        device.vid == 0x2DC8
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(GenericGamepad::connect_device(
            device,
            "eightbitdo.hid",
        )?))
    }
}

pub struct SwitchProDriver;

impl ControllerDriver for SwitchProDriver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "nintendo.switch_pro",
            vendor: ControllerVendor::Nintendo,
            model_name: "Switch Pro Controller",
            config_usage_page: None,
            capabilities: live_only_caps(),
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        device.vid == 0x057E && device.pid == 0x2009
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(GenericGamepad::connect_device(
            device,
            "nintendo.switch_pro",
        )?))
    }
}

pub struct XboxHidDriver;

impl ControllerDriver for XboxHidDriver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "microsoft.xbox",
            vendor: ControllerVendor::Microsoft,
            model_name: "Xbox Controller",
            config_usage_page: None,
            capabilities: live_only_caps(),
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        device.vid == 0x045E && !device.is_uboot
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(GenericGamepad::connect_device(
            device,
            "microsoft.xbox",
        )?))
    }
}

/// Catch-all fallback driver for any standard HID gamepad (must be registered last).
pub struct GenericHidDriver;

impl ControllerDriver for GenericHidDriver {
    fn descriptor(&self) -> ControllerDescriptor {
        ControllerDescriptor {
            id: "generic.hid_gamepad",
            vendor: ControllerVendor::Generic,
            model_name: "HID Gamepad",
            config_usage_page: None,
            capabilities: live_only_caps(),
        }
    }

    fn matches(&self, device: &DiscoveredDevice) -> bool {
        !device.is_uboot && !device.is_idle_dongle && device.usage_pages.contains(&0x0001)
    }

    fn open(&self, device: &DiscoveredDevice) -> Result<Arc<dyn ActiveController>, ControllerError> {
        Ok(Arc::new(GenericGamepad::connect_device(
            device,
            "generic.hid_gamepad",
        )?))
    }
}

struct GenericShared {
    latest_state: Option<ControllerState>,
    state_count: u64,
    connected: bool,
    last_error: Option<String>,
}

pub struct GenericGamepad {
    driver_id: &'static str,
    info: DiscoveredDevice,
    shared: Arc<Mutex<GenericShared>>,
    stop_flag: Arc<AtomicBool>,
    reader_thread: Option<JoinHandle<()>>,
}

impl GenericGamepad {
    pub fn connect_device(
        target: &DiscoveredDevice,
        driver_id: &'static str,
    ) -> Result<Self, ControllerError> {
        let mut info = target.clone();
        info.driver_id = Some(driver_id.into());
        info.capabilities = Some(live_only_caps());

        let shared = Arc::new(Mutex::new(GenericShared {
            latest_state: Some(default_idle_state()),
            state_count: 1,
            connected: true,
            last_error: None,
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let reader_thread = spawn_generic_reader(&info, Arc::clone(&shared), Arc::clone(&stop_flag))?;

        Ok(Self {
            driver_id,
            info,
            shared,
            stop_flag,
            reader_thread: Some(reader_thread),
        })
    }
}

impl ActiveController for GenericGamepad {
    fn driver_id(&self) -> &'static str {
        self.driver_id
    }

    fn capabilities(&self) -> ControllerCapabilities {
        live_only_caps()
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
}

impl Drop for GenericGamepad {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.reader_thread.take() {
            let _ = h.join();
        }
    }
}

fn default_idle_state() -> ControllerState {
    let inputs = Inputs {
        left_stick: StickPos::from_raw(128, 128),
        right_stick: StickPos::from_raw(128, 128),
        hat: Hat::Neutral,
        buttons: Buttons::default(),
        left_trigger: 0,
        right_trigger: 0,
    };
    let glow = Rgb::new(45, 212, 191);
    ControllerState {
        mapped: inputs,
        physical: inputs,
        imu: Imu::default(),
        charge_state: 0,
        battery_level: 100,
        light_config_index: 0,
        leds: LiveLeds {
            home: glow,
            lower_left: glow,
            lower_right: glow,
            upper_left: glow,
            upper_right: glow,
        },
        macro_recording: false,
        macro_record_target: None,
    }
}

#[cfg(target_os = "macos")]
fn spawn_generic_reader(
    info: &DiscoveredDevice,
    shared: Arc<Mutex<GenericShared>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, ControllerError> {
    use crate::transport::macos_iohid::{MacosGamepadElementReader, parse_registry_id_from_path};

    let reg_id = parse_registry_id_from_path(&info.transport_path);
    let reader = MacosGamepadElementReader::open(info.vid, info.pid, reg_id)?;
    let thread_name = format!("ucon-hid-{}", info.id);
    thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            let mut last_seq = 0u64;
            while !stop_flag.load(Ordering::Relaxed) {
                let snap = reader.snapshot();
                if snap.disconnected != 0 {
                    if let Ok(mut g) = shared.lock() {
                        g.connected = false;
                        g.last_error = Some("Controller disconnected".into());
                    }
                    break;
                }
                if snap.seq != last_seq {
                    last_seq = snap.seq;
                    let b = snap.buttons;
                    let has = |idx: u32| (b & (1u32 << idx)) != 0;
                    let inputs = Inputs {
                        left_stick: StickPos::from_raw(snap.lx, snap.ly),
                        right_stick: StickPos::from_raw(snap.rx, snap.ry),
                        hat: Hat::from_nibble(snap.hat),
                        buttons: Buttons {
                            a: has(0),
                            b: has(1),
                            x: has(2) || has(3),
                            y: has(3) && !has(2) || has(4),
                            lb: has(4) || has(6),
                            rb: has(5) || has(7),
                            lt: snap.lt > 32,
                            rt: snap.rt > 32,
                            view: has(8) || has(10),
                            menu: has(9) || has(11),
                            ls: has(10) || has(13),
                            rs: has(11) || has(14),
                            home: has(12),
                            capture: has(15),
                            l4: false,
                            r4: false,
                            m: false,
                        },
                        left_trigger: snap.lt,
                        right_trigger: snap.rt,
                    };
                    let mut st = default_idle_state();
                    st.mapped = inputs;
                    st.physical = inputs;
                    if let Ok(mut g) = shared.lock() {
                        g.latest_state = Some(st);
                        g.state_count += 1;
                    }
                }
                thread::sleep(Duration::from_millis(8));
            }
            drop(reader);
        })
        .map_err(|e| ControllerError::Protocol(format!("spawn generic hid reader: {e}")))
}

#[cfg(not(target_os = "macos"))]
fn spawn_generic_reader(
    info: &DiscoveredDevice,
    shared: Arc<Mutex<GenericShared>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, ControllerError> {
    use crate::transport::{TransportError, open_os_hid_transport};

    let transport = open_os_hid_transport(info, None, None)?;
    let thread_name = format!("ucon-hid-{}", info.id);
    thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match transport.read_timeout(Duration::from_millis(25)) {
                    Ok(raw) => {
                        if let Some(st) = parse_generic_hid_report(&raw)
                            && let Ok(mut g) = shared.lock()
                        {
                            g.latest_state = Some(st);
                            g.state_count += 1;
                        }
                    }
                    Err(TransportError::Timeout) => {}
                    Err(e) => {
                        if let Ok(mut g) = shared.lock() {
                            g.connected = false;
                            g.last_error = Some(e.to_string());
                        }
                        break;
                    }
                }
            }
        })
        .map_err(|e| ControllerError::Protocol(format!("spawn generic hid reader: {e}")))
}

/// Basic cross-platform raw HID report parser fallback for standard 8+ byte DirectInput gamepads.
#[cfg(any(not(target_os = "macos"), test))]
pub fn parse_generic_hid_report(d: &[u8]) -> Option<ControllerState> {
    if d.len() < 8 {
        return None;
    }
    let off = usize::from(d.len() >= 9 && d[0] <= 0x10);
    let lx = d[off];
    let ly = d[off + 1];
    let rx = d[off + 2];
    let ry = d[off + 3];
    let b0 = d[off + 4];
    let b1 = d[off + 5];
    let inputs = Inputs {
        left_stick: StickPos::from_raw(lx, ly),
        right_stick: StickPos::from_raw(rx, ry),
        hat: Hat::from_nibble(b0),
        buttons: Buttons {
            x: (b0 & 0x10) != 0,
            a: (b0 & 0x20) != 0,
            b: (b0 & 0x40) != 0,
            y: (b0 & 0x80) != 0,
            lb: (b1 & 0x01) != 0,
            rb: (b1 & 0x02) != 0,
            lt: (b1 & 0x04) != 0,
            rt: (b1 & 0x08) != 0,
            view: (b1 & 0x10) != 0,
            menu: (b1 & 0x20) != 0,
            ls: (b1 & 0x40) != 0,
            rs: (b1 & 0x80) != 0,
            ..Buttons::default()
        },
        left_trigger: if (b1 & 0x04) != 0 { 255 } else { 0 },
        right_trigger: if (b1 & 0x08) != 0 { 255 } else { 0 },
    };
    let mut st = default_idle_state();
    st.mapped = inputs;
    st.physical = inputs;
    Some(st)
}

pub fn register_all(registry: &mut crate::driver::DriverRegistry) {
    registry.register(EightBitDoDriver);
    registry.register(SwitchProDriver);
    registry.register(XboxHidDriver);
    registry.register(GenericHidDriver);
}
