//! `ucon` — Universal multi-controller CLI for macOS, Windows, and Linux.

use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use ucon_core::firmware::{cdn, uboot::Br23Session, ufw::UfwImage};
use ucon_core::keycodes::{key_name, parse_key_name};
use ucon_core::lighting::{LightPreset, Rgb};
use ucon_core::profile::{MAPPED_BUTTON_NAMES, MacroStep, ProfileResetSection, report_rate};
use ucon_core::protocol::{MacroRecordState, MacroTarget};
use ucon_core::{ActiveController, FullBackup, connect_by_selector, list_devices};

#[derive(Parser)]
#[command(
    name = "ucon",
    version,
    about = "Universal controller CLI for telemetry, configuration, lighting, and firmware updates"
)]
struct Cli {
    /// Target a specific controller by ID, ID prefix, or 1-based index from `ucon list`
    #[arg(short = 'd', long = "device", global = true)]
    device: Option<String>,

    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all connected controllers across USB, 2.4G dongle, and Bluetooth
    List,
    /// Show detailed status, capabilities, firmware version, battery, and live state
    Info,
    /// Stream live sticks, triggers, buttons, IMU, battery, and LEDs
    Monitor {
        /// Number of samples to print (0 = continuous until Ctrl-C)
        #[arg(short, long, default_value_t = 0)]
        count: u64,
        /// Refresh interval in milliseconds
        #[arg(short, long, default_value_t = 100)]
        interval_ms: u64,
    },
    /// Read, switch, or modify onboard game profiles (1..=4, 5=Shift)
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Control RGB lighting, presets, brightness, and power/standby settings
    Light {
        #[command(subcommand)]
        action: LightAction,
    },
    /// Trigger live motor rumble test (left/right 0..=255)
    Vibrate {
        #[arg(default_value_t = 180)]
        left: u8,
        #[arg(default_value_t = 180)]
        right: u8,
        #[arg(short, long, default_value_t = 500)]
        duration_ms: u64,
    },
    /// Start or stop on-controller hardware macro recording on L4 or R4
    MacroRecord {
        /// Target back paddle: l4 or r4
        target: String,
        /// Action: start, stop, or cancel
        state: String,
    },
    /// Backup all profiles and lighting settings to a JSON file
    Backup { output: PathBuf },
    /// Restore all profiles and lighting settings from a JSON backup file
    Restore { input: PathBuf },
    /// Firmware update checks, UFW inspection, full flash backup, and BR23 flashing
    Fw {
        #[command(subcommand)]
        action: FwAction,
    },
    /// Run the local multi-controller HTTP + WebSocket bridge for the ucon web app
    Serve {
        /// Port to bind on 127.0.0.1
        #[arg(short, long, default_value_t = ucon_bridge::DEFAULT_BRIDGE_PORT)]
        port: u16,
        /// Optional directory of built web assets (`web/dist`) to serve directly at `/`
        #[arg(long)]
        static_dir: Option<PathBuf>,
        /// Automatically open the local web UI in your default browser
        #[arg(long)]
        open: bool,
    },
}

#[derive(Subcommand)]
enum ProfileAction {
    Show {
        #[arg(short, long)]
        profile: Option<u8>,
        #[arg(long)]
        json: bool,
    },
    Switch { profile: u8 },
    ReportRate {
        hz: u16,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Stick {
        side: String,
        #[arg(long)]
        start: Option<u8>,
        #[arg(long)]
        end: Option<u8>,
        #[arg(long)]
        anti_start: Option<u8>,
        #[arg(long)]
        anti_end: Option<u8>,
        #[arg(long)]
        raw: Option<bool>,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Trigger {
        side: String,
        #[arg(long)]
        start: Option<u8>,
        #[arg(long)]
        end: Option<u8>,
        #[arg(long)]
        hair: Option<bool>,
        #[arg(long)]
        hair_mode: Option<String>,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Remap {
        button: String,
        targets: Vec<String>,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Motors {
        #[arg(long)]
        left: Option<u8>,
        #[arg(long)]
        right: Option<u8>,
        #[arg(long)]
        lt: Option<u8>,
        #[arg(long)]
        rt: Option<u8>,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Macro {
        paddle: String,
        steps: Vec<String>,
        #[arg(long)]
        hold: bool,
        #[arg(long)]
        r#loop: bool,
        #[arg(long, default_value_t = 0)]
        loop_ms: u16,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    Flags {
        #[arg(long)]
        xinput_swap: Option<bool>,
        #[arg(long)]
        switch_swap: Option<bool>,
        #[arg(long)]
        dpad_lock: Option<bool>,
        #[arg(short, long)]
        profile: Option<u8>,
    },
    /// Reset a profile (or one section: all, general, mapping, sticks, triggers, motion) to factory defaults
    Reset {
        #[arg(short, long)]
        profile: Option<u8>,
        #[arg(short, long, default_value = "all")]
        section: String,
    },
}

#[derive(Subcommand)]
enum LightAction {
    Show,
    Preset {
        name: String,
        #[arg(short, long)]
        slot: Option<u8>,
        #[arg(short, long)]
        brightness: Option<u8>,
    },
    Color {
        hex: String,
        #[arg(short, long)]
        slot: Option<u8>,
        #[arg(short, long)]
        brightness: Option<u8>,
    },
    Power {
        #[arg(long)]
        standby: Option<u8>,
        #[arg(long)]
        raise_to_wake: Option<bool>,
        #[arg(long)]
        audio_reactive: Option<bool>,
    },
    /// Reset RGB lighting & power settings to factory defaults
    Reset,
}

#[derive(Subcommand)]
enum FwAction {
    Check,
    Fetch {
        #[arg(short, long)]
        output_dir: Option<PathBuf>,
    },
    Inspect { path: PathBuf },
    DetachStorage,
    ProbeUboot {
        #[arg(long)]
        already_in_uboot: bool,
        #[arg(long)]
        reboot: bool,
        #[arg(long)]
        json: bool,
    },
    BackupFlash {
        output: PathBuf,
        #[arg(long)]
        already_in_uboot: bool,
        #[arg(long)]
        json: bool,
    },
    Flash {
        ufw: PathBuf,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        already_in_uboot: bool,
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let sel = cli.device.as_deref();

    match cli.cmd {
        Commands::List => {
            let devs = list_devices()?;
            if devs.is_empty() {
                println!("No controllers detected on USB or Bluetooth.");
            } else {
                for (idx, d) in devs.iter().enumerate() {
                    println!(
                        "#{:<2} {:<24} {:04x}:{:04x}  bus={:?}  mode={:?}  driver={}  {}",
                        idx + 1,
                        d.id,
                        d.vid,
                        d.pid,
                        d.bus,
                        d.mode,
                        d.driver_id.as_deref().unwrap_or("none"),
                        d.description
                    );
                }
            }
        }
        Commands::Info => {
            let pad = connect_by_selector(sel)?;
            let dev = pad.device_info();
            let caps = pad.capabilities();
            let fw = pad.read_firmware_version()?;
            let cur_prof = pad.read_current_profile().unwrap_or(1);
            let st = pad.wait_for_state(Duration::from_secs(2));
            let lp = pad.read_light_profile().ok();

            println!("ID:              {}", dev.id);
            println!("Device:          {} ({:04x}:{:04x})", dev.description, dev.vid, dev.pid);
            println!("Driver:          {}", pad.driver_id());
            println!("Connection:      {:?} ({:?})", dev.bus, dev.mode);
            println!(
                "Capabilities:    profiles={} lighting={} rumble={} gyro={} firmware={}",
                caps.profiles, caps.lighting, caps.rumble, caps.gyro, caps.firmware_update
            );
            println!("Serial:          {}", if dev.serial.is_empty() { "-" } else { &dev.serial });
            println!("Firmware:        {} (bcd {})", fw.controller, dev.bcd_version_string());
            if !fw.dongle.is_empty() {
                println!("Dongle Firmware: {}", fw.dongle);
            }
            if caps.profiles {
                println!("Active Profile:  Profile {}", cur_prof);
                if let Some(lp) = lp {
                    println!(
                        "Power / Sleep:   standby={} min, raise_to_wake={}, active_light_slot={}",
                        lp.standby_minutes, lp.raise_to_wake, lp.active_animation
                    );
                }
            }
            if let Some(s) = st {
                println!(
                    "Battery:         {}% ({})",
                    s.battery_level,
                    if s.charge_state == 1 { "Charging" } else { "Discharging / Full" }
                );
                println!(
                    "Sticks:          L=({:+.2}, {:+.2})  R=({:+.2}, {:+.2})  LT={}  RT={}",
                    s.mapped.left_stick.x,
                    s.mapped.left_stick.y,
                    s.mapped.right_stick.x,
                    s.mapped.right_stick.y,
                    s.mapped.left_trigger,
                    s.mapped.right_trigger
                );
                println!(
                    "IMU:             Gyro=({}, {}, {})  Accel=({}, {}, {})",
                    s.imu.gyro.x, s.imu.gyro.y, s.imu.gyro.z,
                    s.imu.accel.x, s.imu.accel.y, s.imu.accel.z
                );
                println!(
                    "Live LEDs:       Home={} LL={} LR={} UR={}",
                    s.leds.home.to_hex(),
                    s.leds.lower_left.to_hex(),
                    s.leds.lower_right.to_hex(),
                    s.leds.upper_right.to_hex()
                );
            } else {
                println!("Telemetry:       No state packets received yet.");
            }
        }
        Commands::Monitor { count, interval_ms } => {
            let pad = connect_by_selector(sel)?;
            let _ = pad.wait_for_state(Duration::from_secs(2));
            let mut printed = 0u64;
            loop {
                if let Some(s) = pad.latest_state() {
                    let b = s.physical.buttons;
                    let mut held = Vec::new();
                    for (name, on) in [
                        ("A", b.a), ("B", b.b), ("X", b.x), ("Y", b.y),
                        ("LB", b.lb), ("RB", b.rb), ("LS", b.ls), ("RS", b.rs),
                        ("View", b.view), ("Menu", b.menu), ("Home", b.home), ("Cap", b.capture),
                        ("L4", b.l4), ("R4", b.r4), ("M", b.m),
                    ] {
                        if on {
                            held.push(name);
                        }
                    }
                    println!(
                        "[{}] bat={:3}%{}  L=({:+.2},{:+.2}) R=({:+.2},{:+.2}) LT={:3} RT={:3} dpad={} gyro=({:6},{:6},{:6}) btns=[{}]",
                        pad.id(),
                        s.battery_level,
                        if s.charge_state == 1 { "+" } else { " " },
                        s.mapped.left_stick.x, s.mapped.left_stick.y,
                        s.mapped.right_stick.x, s.mapped.right_stick.y,
                        s.mapped.left_trigger, s.mapped.right_trigger,
                        s.mapped.hat.label(),
                        s.imu.gyro.x, s.imu.gyro.y, s.imu.gyro.z,
                        held.join(",")
                    );
                    printed += 1;
                    if count > 0 && printed >= count {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(interval_ms));
            }
        }
        Commands::Profile { action } => handle_profile(sel, action)?,
        Commands::Light { action } => handle_light(sel, action)?,
        Commands::Vibrate { left, right, duration_ms } => {
            let pad = connect_by_selector(sel)?;
            println!("[{}] Vibrating L={left} R={right} for {duration_ms}ms...", pad.id());
            pad.vibrate_pulse(left, right, duration_ms)?;
        }
        Commands::MacroRecord { target, state } => {
            let pad = connect_by_selector(sel)?;
            let tgt = match target.to_ascii_lowercase().as_str() {
                "l4" => MacroTarget::L4,
                "r4" => MacroTarget::R4,
                _ => return Err("target must be `l4` or `r4`".into()),
            };
            let st = match state.to_ascii_lowercase().as_str() {
                "start" => MacroRecordState::Start,
                "stop" => MacroRecordState::Stop,
                "cancel" => MacroRecordState::Cancel,
                _ => return Err("state must be `start`, `stop`, or `cancel`".into()),
            };
            pad.set_macro_recording(tgt, st)?;
            println!("Macro recording {:?} -> {:?} sent.", tgt, st);
        }
        Commands::Backup { output } => {
            let pad = connect_by_selector(sel)?;
            println!("Reading all 5 game profiles + lighting profile...");
            let backup = pad.export_backup()?;
            let json = serde_json::to_string_pretty(&backup)?;
            fs::write(&output, json)?;
            println!("Saved full backup to {}", output.display());
        }
        Commands::Restore { input } => {
            let pad = connect_by_selector(sel)?;
            let json = fs::read_to_string(&input)?;
            let backup: FullBackup = serde_json::from_str(&json)?;
            println!("Restoring backup from {} (captured {})...", input.display(), backup.timestamp);
            pad.restore_backup(&backup)?;
            println!("Restore complete.");
        }
        Commands::Fw { action } => handle_fw(sel, action)?,
        Commands::Serve {
            port,
            static_dir,
            open,
        } => {
            let static_dir = static_dir.or_else(|| {
                let candidate = PathBuf::from("web/dist");
                candidate.join("index.html").exists().then_some(candidate)
            });
            let url = format!("http://127.0.0.1:{port}");
            if open {
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("open").arg(&url).spawn();
                #[cfg(target_os = "linux")]
                let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                #[cfg(target_os = "windows")]
                let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
            }
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async move {
                ucon_bridge::serve(ucon_bridge::BridgeConfig {
                    host: "127.0.0.1".into(),
                    port,
                    static_dir,
                    auto_connect: true,
                })
                .await
            })
            .map_err(|e| -> Box<dyn std::error::Error> { e })?;
        }
    }
    Ok(())
}

fn resolve_profile_num(
    pad: &dyn ActiveController,
    opt: Option<u8>,
) -> Result<u8, Box<dyn std::error::Error>> {
    match opt {
        Some(n) => Ok(n),
        None => Ok(pad.read_current_profile()?),
    }
}

fn handle_profile(
    sel: Option<&str>,
    action: ProfileAction,
) -> Result<(), Box<dyn std::error::Error>> {
    let pad = connect_by_selector(sel)?;
    match action {
        ProfileAction::Show { profile, json } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let gp = pad.read_game_profile(num)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&gp)?);
            } else {
                println!("=== Profile {} ('{}') ===", num, gp.name);
                println!(
                    "Report Rate: {}  |  D-pad 4-way lock: {}  |  ABXY Swap: XInput={} Switch={}",
                    report_rate::label(gp.fun.report_rate),
                    gp.fun.dpad_diagonal_lock,
                    gp.fun.xinput_abxy_swap,
                    gp.fun.switch_abxy_swap
                );
                println!(
                    "Motors:      L={} R={} LT={} RT={}",
                    gp.fun.motors.left, gp.fun.motors.right, gp.fun.motors.left_trigger, gp.fun.motors.right_trigger
                );
                println!(
                    "Left Stick:  mode={}  deadzone={}-{} (anti {}-{})",
                    if gp.left_stick.square != 0 { "Raw" } else { "Radial" },
                    gp.left_stick.deadzone.start, gp.left_stick.deadzone.end,
                    gp.left_stick.deadzone.anti_start, gp.left_stick.deadzone.anti_end
                );
                println!(
                    "Right Stick: mode={}  deadzone={}-{} (anti {}-{})",
                    if gp.right_stick.square != 0 { "Raw" } else { "Radial" },
                    gp.right_stick.deadzone.start, gp.right_stick.deadzone.end,
                    gp.right_stick.deadzone.anti_start, gp.right_stick.deadzone.anti_end
                );
                println!(
                    "LT / RT:     LT dz={}-{} hair={} | RT dz={}-{} hair={}",
                    gp.lt.deadzone.start, gp.lt.deadzone.end, gp.lt.hair_trigger.enabled,
                    gp.rt.deadzone.start, gp.rt.deadzone.end, gp.rt.hair_trigger.enabled
                );
                println!("Remaps & Macros:");
                for (i, name) in MAPPED_BUTTON_NAMES.iter().enumerate() {
                    let b = &gp.buttons[i];
                    if b.map_enabled || b.turbo_enabled || b.toggle {
                        let mapped: Vec<String> = b.map_to.iter().filter(|&&c| c != 0).map(|&c| key_name(c)).collect();
                        println!("  {name:8} -> [{}]  turbo={}({}Hz)  toggle={}", mapped.join("+"), b.turbo_enabled, b.turbo_speed, b.toggle);
                    }
                }
                for (name, back) in [("L4", &gp.l4), ("R4", &gp.r4)] {
                    let mapped: Vec<String> = back.mapping.map_to.iter().filter(|&&c| c != 0).map(|&c| key_name(c)).collect();
                    println!(
                        "  {name:8} -> map={} [{}] | macro={} ({} steps, hold={}, loop={})",
                        back.mapping.map_enabled,
                        mapped.join("+"),
                        back.macro_cfg.enabled,
                        back.macro_cfg.steps.len(),
                        back.macro_cfg.hold_to_trigger,
                        back.macro_cfg.loop_enabled
                    );
                }
            }
        }
        ProfileAction::Switch { profile } => {
            pad.switch_profile(profile)?;
            println!("Switched active profile to Profile {profile}.");
        }
        ProfileAction::ReportRate { hz, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let code = match hz {
                250 => report_rate::HZ_250,
                500 => report_rate::HZ_500,
                1000 => report_rate::HZ_1000,
                _ => return Err("report rate must be 250, 500, or 1000".into()),
            };
            let mut gp = pad.read_game_profile(num)?;
            gp.fun.report_rate = code;
            pad.write_game_profile(num, &gp)?;
            println!("Profile {num}: report rate set to {hz} Hz.");
        }
        ProfileAction::Stick { side, start, end, anti_start, anti_end, raw, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            let st = match side.to_ascii_lowercase().as_str() {
                "left" | "l" => &mut gp.left_stick,
                "right" | "r" => &mut gp.right_stick,
                _ => return Err("side must be `left` or `right`".into()),
            };
            if let Some(v) = start { st.deadzone.start = v.min(100); st.deadzone.enabled = true; }
            if let Some(v) = end { st.deadzone.end = v.min(100); st.deadzone.enabled = true; }
            if let Some(v) = anti_start { st.deadzone.anti_start = v.min(100); }
            if let Some(v) = anti_end { st.deadzone.anti_end = v.min(100); }
            if let Some(r) = raw { st.square = u8::from(r); }
            pad.write_game_profile(num, &gp)?;
            println!("Updated {side} stick on Profile {num}.");
        }
        ProfileAction::Trigger { side, start, end, hair, hair_mode, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            let tr = match side.to_ascii_lowercase().as_str() {
                "lt" | "left" => &mut gp.lt,
                "rt" | "right" => &mut gp.rt,
                _ => return Err("side must be `lt` or `rt`".into()),
            };
            if let Some(v) = start { tr.deadzone.start = v.min(100); tr.deadzone.enabled = true; }
            if let Some(v) = end { tr.deadzone.end = v.min(100); tr.deadzone.enabled = true; }
            if let Some(h) = hair { tr.hair_trigger.enabled = h; }
            if let Some(m) = hair_mode {
                tr.hair_trigger.mode = match m.to_ascii_lowercase().as_str() {
                    "rapid" => 1,
                    "fixed" | "fix" => 2,
                    _ => return Err("hair_mode must be `rapid` or `fixed`".into()),
                };
            }
            pad.write_game_profile(num, &gp)?;
            println!("Updated {side} trigger on Profile {num}.");
        }
        ProfileAction::Remap { button, targets, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            let clear = targets.is_empty() || targets[0].eq_ignore_ascii_case("clear");
            let mut codes = [0u8; 3];
            if !clear {
                if targets.len() > 3 {
                    return Err("at most 3 simultaneous target keys".into());
                }
                for (i, t) in targets.iter().enumerate() {
                    codes[i] = parse_key_name(t)
                        .ok_or_else(|| format!("unknown target key '{t}'"))?;
                }
            }
            let lower = button.to_ascii_lowercase();
            let slot = if lower == "l4" {
                &mut gp.l4.mapping
            } else if lower == "r4" {
                &mut gp.r4.mapping
            } else if lower == "lt" {
                &mut gp.lt.mapping
            } else if lower == "rt" {
                &mut gp.rt.mapping
            } else if let Some(idx) = MAPPED_BUTTON_NAMES
                .iter()
                .position(|n| n.eq_ignore_ascii_case(&button))
            {
                &mut gp.buttons[idx]
            } else {
                return Err(format!("unknown source button '{button}'").into());
            };
            slot.map_enabled = !clear;
            slot.map_to = codes;
            pad.write_game_profile(num, &gp)?;
            println!("Updated remap for {button} on Profile {num}.");
        }
        ProfileAction::Motors { left, right, lt, rt, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            if let Some(v) = left { gp.fun.motors.left = v.min(100); }
            if let Some(v) = right { gp.fun.motors.right = v.min(100); }
            if let Some(v) = lt { gp.fun.motors.left_trigger = v.min(100); }
            if let Some(v) = rt { gp.fun.motors.right_trigger = v.min(100); }
            pad.write_game_profile(num, &gp)?;
            println!("Updated motor intensities on Profile {num}.");
        }
        ProfileAction::Macro { paddle, steps, hold, r#loop, loop_ms, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            let mut parsed = Vec::new();
            for s in &steps {
                let parts: Vec<&str> = s.split(':').collect();
                if parts.len() != 3 {
                    return Err(format!("step '{s}' must be KEY:HOLD_MS:DELAY_MS").into());
                }
                let key = parse_key_name(parts[0])
                    .ok_or_else(|| format!("unknown macro key '{}'", parts[0]))?;
                let hold_ms: u16 = parts[1].parse()?;
                let delay_ms: u16 = parts[2].parse()?;
                parsed.push(MacroStep { key, hold_ms, delay_ms });
            }
            let back = match paddle.to_ascii_lowercase().as_str() {
                "l4" => &mut gp.l4,
                "r4" => &mut gp.r4,
                _ => return Err("paddle must be `l4` or `r4`".into()),
            };
            back.mapping.map_enabled = false;
            back.mapping.map_to = [0, 0, 0];
            back.macro_cfg.enabled = !parsed.is_empty();
            back.macro_cfg.hold_to_trigger = hold;
            back.macro_cfg.loop_enabled = r#loop;
            back.macro_cfg.loop_ms = loop_ms;
            back.macro_cfg.steps = parsed;
            pad.write_game_profile(num, &gp)?;
            println!("Updated macro on {paddle} (Profile {num}).");
        }
        ProfileAction::Flags { xinput_swap, switch_swap, dpad_lock, profile } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let mut gp = pad.read_game_profile(num)?;
            if let Some(v) = xinput_swap { gp.fun.xinput_abxy_swap = v; }
            if let Some(v) = switch_swap { gp.fun.switch_abxy_swap = v; }
            if let Some(v) = dpad_lock { gp.fun.dpad_diagonal_lock = v; }
            pad.write_game_profile(num, &gp)?;
            println!("Updated profile flags on Profile {num}.");
        }
        ProfileAction::Reset { profile, section } => {
            let num = resolve_profile_num(pad.as_ref(), profile)?;
            let sec = ProfileResetSection::from_name(&section)
                .ok_or("unknown section (expected: all, general, mapping, sticks, triggers, motion)")?;
            pad.reset_game_profile(num, sec)?;
            println!("Reset Profile {num} ({section}) to factory defaults.");
        }
    }
    Ok(())
}

fn handle_light(
    sel: Option<&str>,
    action: LightAction,
) -> Result<(), Box<dyn std::error::Error>> {
    let pad = connect_by_selector(sel)?;
    match action {
        LightAction::Show => {
            let lp = pad.read_light_profile()?;
            println!("Active lighting slot: {}", lp.active_animation);
            println!("Standby sleep:        {} min (0 = never)", lp.standby_minutes);
            println!("Raise to wake:        {}", lp.raise_to_wake);
            println!("Audio reactive:       {}", lp.audio_reactive);
            for (i, a) in lp.animations.iter().enumerate() {
                let label = if i == 4 { "Charging".into() } else { format!("Slot {i}") };
                println!(
                    "  {:8} frames={} speed={}/20 brightness={}% frame0=(Home={} LL={} LR={} UR={})",
                    label,
                    a.keyframe_count,
                    a.speed,
                    a.brightness,
                    a.frames[0].home.to_hex(),
                    a.frames[0].lower_left.to_hex(),
                    a.frames[0].lower_right.to_hex(),
                    a.frames[0].upper_right.to_hex(),
                );
            }
        }
        LightAction::Preset { name, slot, brightness } => {
            let preset = LightPreset::from_name(&name)
                .ok_or("unknown preset (expected: flow, rainbow, pulse, standoff, alarm, off)")?;
            let mut lp = pad.read_light_profile()?;
            let idx = slot.unwrap_or(lp.active_animation).min(3) as usize;
            let anim = preset.apply(brightness.unwrap_or(100));
            lp.active_animation = idx as u8;
            lp.animations[idx] = anim;
            pad.write_light_profile(&lp)?;
            if pad.capabilities().profiles {
                let _ = pad.play_lights();
            }
            println!("Applied preset '{}' to slot {}.", preset.name(), lp.active_animation);
        }
        LightAction::Color { hex, slot, brightness } => {
            let rgb = Rgb::from_hex(&hex).ok_or("invalid hex color (expected e.g. #00FFAA)")?;
            let mut lp = pad.read_light_profile()?;
            let idx = slot.unwrap_or(lp.active_animation).min(3) as usize;
            lp.active_animation = idx as u8;
            lp.animations[idx] = ucon_core::LightAnimation {
                keyframe_count: 1,
                effect_count: 5,
                speed: 10,
                brightness: brightness.unwrap_or(100).min(100),
                frames: [ucon_core::LightFrame::solid(rgb); 8],
            };
            pad.write_light_profile(&lp)?;
            if pad.capabilities().profiles {
                let _ = pad.play_lights();
            }
            println!("Set static color {} on slot {}.", rgb.to_hex(), lp.active_animation);
        }
        LightAction::Power { standby, raise_to_wake, audio_reactive } => {
            let mut lp = pad.read_light_profile()?;
            if let Some(m) = standby { lp.standby_minutes = m; }
            if let Some(r) = raise_to_wake { lp.raise_to_wake = r; }
            if let Some(a) = audio_reactive { lp.audio_reactive = a; }
            pad.write_light_profile(&lp)?;
            println!(
                "Power settings updated: standby={}m, raise_to_wake={}, audio_reactive={}",
                lp.standby_minutes, lp.raise_to_wake, lp.audio_reactive
            );
        }
        LightAction::Reset => {
            pad.reset_light_profile()?;
            println!("Reset RGB lighting and power settings to factory defaults.");
        }
    }
    Ok(())
}

fn handle_fw(sel: Option<&str>, action: FwAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        FwAction::Check => {
            let rel = cdn::fetch_latest_release()?;
            println!("Latest GameSir Connect Release: v{}", rel.version);
            println!("Release Date:                   {}", rel.release_date);
            println!("Installer Size:                 {:.1} MB", rel.size as f64 / (1024.0 * 1024.0));
            println!("Download URL:                   {}", rel.download_url);
        }
        FwAction::Fetch { output_dir } => {
            let rel = cdn::fetch_latest_release()?;
            let dest = output_dir.unwrap_or_else(cdn::default_firmware_dir);
            let files = cdn::download_and_extract_cyclone2_ufws(&rel, &dest, |msg| println!("{msg}"))?;
            for f in files {
                if let Ok(img) = UfwImage::load_file(&f) {
                    println!(
                        "  {} -> PID={} ver={} chipkey={} valid={}",
                        f.display(),
                        img.product_id,
                        img.version,
                        img.chipkey.map(|k| format!("0x{k:04X}")).unwrap_or_else(|| "none".into()),
                        img.is_valid()
                    );
                }
            }
        }
        FwAction::Inspect { path } => {
            let img = UfwImage::load_file(&path)?;
            println!("File:          {} ({} bytes)", img.file_name, img.file_size);
            println!("MD5:           {}", img.md5_hex);
            println!("Chip:          {}", img.chip);
            println!("Product ID:    {} (flash header: '{}')", img.product_id, img.flash_header_pid);
            println!("Version:       {} (flash header: '{}')", img.version, img.flash_header_version);
            println!("Chipkey:       {}", img.chipkey.map(|k| format!("0x{k:04X}")).unwrap_or_else(|| "NONE".into()));
            println!("Flash Size:    {}  |  EOFFSET={} (write @ 0x{:04X})", img.flash_size_str, img.eoffset, img.eoffset_bytes());
            println!("CRCs:          header={} table={} all_valid={}", img.header_crc_ok, img.list_crc_ok, img.is_valid());
            println!("Entries ({}):", img.entries.len());
            for e in &img.entries {
                println!(
                    "  [{:2}] kind=0x{:02X} off=0x{:06X} size=0x{:06X} crc=0x{:04X} ok={}  {}",
                    e.index, e.kind, e.offset, e.size, e.crc, e.crc_ok, e.name
                );
            }
            if !img.jlfs_entries.is_empty() {
                println!("JLFS Top Table:");
                for j in &img.jlfs_entries {
                    println!("  {:<16} off=0x{:06X} size=0x{:06X} attr=0x{:02X}", j.name, j.offset, j.size, j.attr);
                }
            }
        }
        FwAction::DetachStorage => {
            ucon_core::firmware::uboot::detach_macos_mass_storage()?;
            println!("detached");
        }
        FwAction::ProbeUboot {
            already_in_uboot,
            reboot,
            json,
        } => {
            if !already_in_uboot {
                let pad = connect_by_selector(sel)?;
                if !json {
                    println!("Rebooting controller into BR23 bootloader...");
                }
                pad.reboot_into_uboot()?;
                drop(pad);
            }
            let mut sess = Br23Session::open_and_init(Duration::from_secs(12), |m| {
                if !json {
                    println!("{m}");
                }
            })?;
            let info = sess.info.clone();
            if reboot {
                let _ = sess.run_app_reboot();
            }
            println!("{}", serde_json::to_string_pretty(&info)?);
        }
        FwAction::BackupFlash {
            output,
            already_in_uboot,
            json,
        } => {
            if !already_in_uboot {
                let pad = connect_by_selector(sel)?;
                if !json {
                    println!("Rebooting controller into BR23 bootloader...");
                }
                pad.reboot_into_uboot()?;
                drop(pad);
            }
            let mut sess = Br23Session::open_and_init(Duration::from_secs(12), |m| {
                if !json {
                    println!("{m}");
                }
            })?;
            let info = sess.info.clone();
            let path = sess.backup_full_flash(&output, |done, total| {
                if !json && (done.is_multiple_of(128 * 1024) || done == total) {
                    println!("Backup progress: {} / {} KB", done / 1024, total / 1024);
                }
            })?;
            if !json {
                println!("Saved full flash dump to {}", path.display());
                println!("Rebooting controller back into normal mode...");
            }
            let _ = sess.run_app_reboot();
            if json {
                println!(
                    "{}",
                    serde_json::to_string(&serde_json::json!({
                        "path": path.display().to_string(),
                        "info": info,
                    }))?
                );
            }
        }
        FwAction::Flash {
            ufw,
            yes,
            already_in_uboot,
            json,
        } => {
            let img = UfwImage::load_file(&ufw)?;
            if !img.is_valid() {
                return Err("UFW image failed CRC verification".into());
            }
            if !already_in_uboot {
                let pad = connect_by_selector(sel)?;
                if !json {
                    println!("Rebooting controller into BR23 bootloader...");
                }
                pad.reboot_into_uboot()?;
                drop(pad);
            }
            let mut sess = Br23Session::open_and_init(Duration::from_secs(12), |m| {
                if !json {
                    println!("{m}");
                }
            })?;
            let backup_dir = cdn::default_backup_dir();
            let report = sess.flash_ufw(&img, &backup_dir, !yes, |m| {
                if !json {
                    println!("{m}");
                }
            })?;
            if !yes {
                if !json {
                    println!("Dry-run complete. Rebooting back to normal mode (re-run with --yes to write flash).");
                }
                let _ = sess.run_app_reboot();
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Done: {} v{} (dry_run={}, backup={})",
                    report.image_pid,
                    report.image_version,
                    report.dry_run,
                    report
                        .backup_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .as_deref()
                        .unwrap_or("none")
                );
            }
        }
    }
    Ok(())
}
