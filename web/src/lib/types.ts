// 1:1 TypeScript definitions mirroring `ucon-core` Rust serde schemas.

export type TransportKind = 'bridge' | 'webhid' | 'demo';

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export type ConnectionBus = 'usb_direct' | 'usb_hid' | 'dongle24_g' | 'bluetooth' | 'bootloader';
export type ControllerMode =
  | 'x_input'
  | 'dual_shock4'
  | 'dual_sense'
  | 'direct_input'
  | 'switch_pro'
  | 'bootloader'
  | 'unknown';

export interface ControllerCapabilities {
  profiles: boolean;
  lighting: boolean;
  rumble: boolean;
  gyro: boolean;
  macros: boolean;
  calibration: boolean;
  firmware_update: boolean;
  back_buttons_telemetry?: boolean;
}

export type ProfileResetSection = 'all' | 'general' | 'mapping' | 'sticks' | 'triggers' | 'motion';

export interface DiscoveredDevice {
  id?: string;
  vid: number;
  pid: number;
  bcd_device: number;
  product: string;
  serial: string;
  description: string;
  is_uboot: boolean;
  is_idle_dongle: boolean;
  hid_interfaces: number[];
  bus?: ConnectionBus;
  mode?: ControllerMode;
  usage_pages?: number[];
  driver_id?: string | null;
  vendor_name?: string | null;
  configurable?: boolean;
  capabilities?: ControllerCapabilities | null;
}

export interface ConnectedDeviceSummary {
  id: string;
  connected: boolean;
  selected: boolean;
  device: DiscoveredDevice;
  firmware: FirmwareVersion | null;
  active_profile: number;
  battery_level: number | null;
  charge_state: number | null;
}

export interface FirmwareVersion {
  controller: string;
  dongle: string;
}

export type HatDirection =
  | 'Neutral'
  | 'Up'
  | 'UpRight'
  | 'Right'
  | 'DownRight'
  | 'Down'
  | 'DownLeft'
  | 'Left'
  | 'UpLeft';

export interface StickAxis {
  x: number;
  y: number;
}

export interface ButtonsState {
  a: boolean;
  b: boolean;
  x: boolean;
  y: boolean;
  lb: boolean;
  rb: boolean;
  ls: boolean;
  rs: boolean;
  view: boolean;
  menu: boolean;
  home: boolean;
  capture: boolean;
  l4: boolean;
  r4: boolean;
  m: boolean;
}

export interface InputSnapshot {
  left_stick: StickAxis;
  right_stick: StickAxis;
  left_trigger: number;
  right_trigger: number;
  hat: HatDirection;
  buttons: ButtonsState;
}

export interface Vec3i16 {
  x: number;
  y: number;
  z: number;
}

export interface ImuData {
  gyro: Vec3i16;
  accel: Vec3i16;
}

export interface LiveLeds {
  home: Rgb;
  lower_left: Rgb;
  lower_right: Rgb;
  upper_left: Rgb;
  upper_right: Rgb;
}

export interface Cyclone2State {
  mapped: InputSnapshot;
  physical: InputSnapshot;
  battery_level: number;
  charge_state: number;
  leds: LiveLeds;
  imu: ImuData;
}

export interface KeyMapping {
  turbo_enabled: boolean;
  turbo_speed: number;
  map_enabled: boolean;
  map_to: [number, number, number];
  toggle: boolean;
}

export interface MacroStep {
  key: number;
  hold_ms: number;
  delay_ms: number;
}

export interface Macro {
  enabled: boolean;
  hold_to_trigger: boolean;
  loop_enabled: boolean;
  loop_ms: number;
  steps: MacroStep[];
}

export interface BackButton {
  mapping: KeyMapping;
  macro_cfg: Macro;
}

export interface Deadzone {
  enabled: boolean;
  start: number;
  end: number;
  anti_start: number;
  anti_end: number;
}

export interface Curve {
  enabled: boolean;
  curve_type: number;
  curvature: number;
  points: [[number, number], [number, number], [number, number], [number, number], [number, number]];
}

export interface HairTrigger {
  enabled: boolean;
  mode: number; // 1 = Rapid, 2 = Fixed
  start: number;
  end: number;
}

export interface TriggerConfig {
  mapping: KeyMapping;
  deadzone: Deadzone;
  hair_trigger: HairTrigger;
  curve: Curve;
}

export interface AxisMapping {
  enabled: boolean;
  flip_x: boolean;
  flip_y: boolean;
  axis_ratio: number;
  mouse_dpi: number;
  output: number; // 1=LS, 2=RS, 3=Keys, 4=Mouse
  cross: number;
  up: number;
  down: number;
  left: number;
  right: number;
  outline: number;
}

export interface StickConfig {
  enabled: boolean;
  square: number; // 0 = Radial, non-zero = Raw square
  deadzone: Deadzone;
  curve: Curve;
  map: AxisMapping;
}

export interface MotionConfig {
  activation: number; // 0=Off, 1=Hold, 2=Toggle, 3=Always
  activation_key: number;
  active_axis: number; // bit 0=Roll, bit 1=Yaw
  deadzone: Deadzone;
  curve: Curve;
  map: AxisMapping;
}

export interface MotorsConfig {
  left: number;
  right: number;
  left_trigger: number;
  right_trigger: number;
}

export interface AudioConfig {
  enabled: boolean;
  volume: number;
  mixer: number;
  mic_mute: number;
  mic_sensitivity: number;
}

export interface ShiftConfig {
  enabled: boolean;
  value: number;
}

export interface FunData {
  motors: MotorsConfig;
  audio: AudioConfig;
  shift: ShiftConfig;
  dpad_diagonal_lock: boolean;
  xinput_abxy_swap: boolean;
  switch_abxy_swap: boolean;
  report_rate: number; // 0=250Hz, 1=500Hz, 2=1000Hz
  reserved: number[];
}

export interface GameProfile {
  name: string;
  fun: FunData;
  buttons: KeyMapping[]; // length 16 matching MAPPED_BUTTON_NAMES
  l4: BackButton;
  r4: BackButton;
  lt: TriggerConfig;
  rt: TriggerConfig;
  left_stick: StickConfig;
  right_stick: StickConfig;
  gyro_aim: MotionConfig;
  gyro_tilt: MotionConfig;
}

export interface LightFrame {
  lower_left: Rgb;
  lower_right: Rgb;
  upper_left: Rgb;
  home: Rgb;
  upper_right: Rgb;
}

export interface LightAnimation {
  keyframe_count: number;
  effect_count: number;
  speed: number;
  brightness: number;
  frames: LightFrame[]; // length 8
}

export interface LightProfile {
  active_animation: number; // 0..3
  animations: LightAnimation[]; // length 5 (0..3 user, 4 charging)
  audio_reactive: boolean;
  user_effect_index: number;
  profile_led: Rgb;
  raise_to_wake: boolean;
  standby_minutes: number;
  reserved: number[];
}

export interface FullBackup {
  schema_version: number;
  timestamp: string;
  device_pid: number;
  firmware: FirmwareVersion;
  active_profile: number;
  game_profiles: Record<string, GameProfile>;
  light_profile: LightProfile;
}

export interface ConnectRelease {
  version: string;
  path: string;
  download_url: string;
  size: number;
  release_date: string;
}

export interface UfwEntry {
  kind: number;
  index: number;
  crc: number;
  offset: number;
  size: number;
  padded: number;
  name: string;
  crc_ok: boolean;
}

export interface JlfsEntry {
  name: string;
  offset: number;
  size: number;
  attr: number;
  index: number;
}

export interface UfwImage {
  file_name: string;
  file_size: number;
  md5_hex: string;
  chip: string;
  header_crc_ok: boolean;
  list_crc_ok: boolean;
  chipkey: number | null;
  product_id: string;
  version: string;
  flash_size_str: string;
  eoffset: number;
  flash_bin_offset: number | null;
  flash_bin_size: number | null;
  flash_header_pid: string;
  flash_header_version: string;
  jlfs_entries: JlfsEntry[];
  entries: UfwEntry[];
}

export interface CachedUfwEntry {
  path: string;
  file_name: string;
  info: UfwImage;
}

export interface UbootDeviceInfo {
  vendor: string;
  product: string;
  revision: string;
  chip_key: number;
  online_dev_type: number;
  flash_jedec_id: number;
  flash_size_bytes: number;
  usb_buf_size: number;
  flash_product_id: string;
  flash_version_str: string;
}

export interface FlashReport {
  device: UbootDeviceInfo;
  image_pid: string;
  image_version: string;
  write_addr: number;
  write_len: number;
  backup_path: string | null;
  dry_run: boolean;
  verified_crc16: number | null;
}

export const MAPPED_BUTTON_NAMES = [
  'Up',
  'Down',
  'Left',
  'Right',
  'LB',
  'RB',
  'LS',
  'RS',
  'A',
  'B',
  'X',
  'Y',
  'Home',
  'View',
  'Menu',
  'Capture',
] as const;

export const MOTOR_LEVELS = [0, 25, 50, 75, 100] as const;
export const STANDBY_PRESETS = [0, 1, 5, 10, 20] as const;

export function rgbToHex(c: Rgb): string {
  const h = (n: number) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0').toUpperCase();
  return `#${h(c.r)}${h(c.g)}${h(c.b)}`;
}

export function hexToRgb(hex: string): Rgb {
  const clean = hex.replace(/^#/, '').trim();
  if (clean.length !== 6) return { r: 0, g: 0, b: 0 };
  return {
    r: Number.parseInt(clean.slice(0, 2), 16) || 0,
    g: Number.parseInt(clean.slice(2, 4), 16) || 0,
    b: Number.parseInt(clean.slice(4, 6), 16) || 0,
  };
}

export function isUfwValid(u: UfwImage): boolean {
  return u.header_crc_ok && u.list_crc_ok && u.entries.every((e) => e.crc_ok);
}
