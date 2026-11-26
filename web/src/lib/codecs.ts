// Byte-exact TypeScript codecs for GameSir Cyclone 2:
// - 680-byte GameProfile (banks 1..4 + Shift bank 5)
// - 635-byte LightProfile (bank 32 / 0x20) + official presets
// - 64-byte live state report (0x12)
// Mirrors `crates/ucon-core/src/devices/gamesir/cyclone2/{profile,lighting}.rs` 1:1.

import {
  type AxisMapping,
  type BackButton,
  type Curve,
  type Cyclone2State,
  type Deadzone,
  type GameProfile,
  type HatDirection,
  type InputSnapshot,
  type KeyMapping,
  type LightAnimation,
  type LightFrame,
  type LightProfile,
  type Macro,
  type MacroStep,
  type MotionConfig,
  type ProfileResetSection,
  type Rgb,
  type StickConfig,
  type TriggerConfig,
  hexToRgb,
} from './types';

export const GAME_PROFILE_SIZE = 680;
export const LIGHT_PROFILE_SIZE = 635;
export const FRAME_COUNT = 8;
export const MACRO_STEP_COUNT = 30;

export type LightPresetName = 'Flow' | 'Rainbow' | 'Pulse' | 'Standoff' | 'Alarm' | 'Off';

export const LIGHT_PRESETS: { name: LightPresetName; desc: string; swatch: string[] }[] = [
  { name: 'Flow', desc: 'Fluid 5-zone spectrum drift', swatch: ['#FF0000', '#00FF00', '#FFFF00', '#000FFF'] },
  { name: 'Rainbow', desc: 'Full-body synchronized rainbow', swatch: ['#FF0000', '#FFFF00', '#00FFFF', '#FF00FF'] },
  { name: 'Pulse', desc: 'Cyber violet-to-cyan breathing', swatch: ['#FF00C8', '#8000FF', '#0080FF'] },
  { name: 'Standoff', desc: 'Dual-tone ice blue vs crimson', swatch: ['#0040FF', '#FFFFFF', '#FF0500'] },
  { name: 'Alarm', desc: 'Rapid tactical red strobe', swatch: ['#FF0000', '#180508', '#FF0000'] },
  { name: 'Off', desc: 'Stealth blackout', swatch: ['#0D1117', '#161B22'] },
];

export function solidFrame(c: Rgb): LightFrame {
  return {
    lower_left: { ...c },
    lower_right: { ...c },
    upper_left: { ...c },
    home: { ...c },
    upper_right: { ...c },
  };
}

export function buildPresetAnimation(name: LightPresetName, brightness = 100): LightAnimation {
  const mk = (home: string, ul: string, ll: string, lr: string, ur: string): LightFrame => ({
    home: hexToRgb(home),
    upper_left: hexToRgb(ul),
    lower_left: hexToRgb(ll),
    lower_right: hexToRgb(lr),
    upper_right: hexToRgb(ur),
  });

  let speed = 10;
  let src: LightFrame[] = [];
  switch (name) {
    case 'Flow':
      speed = 17;
      src = [
        mk('#FF0000', '#0000FF', '#00FF00', '#FFFF00', '#FF0000'),
        mk('#FF8000', '#FF0000', '#0000FF', '#00FF80', '#FFFF00'),
        mk('#FFFF00', '#FF80FF', '#800080', '#0000FF', '#00FF00'),
        mk('#14FF01', '#808000', '#FF0000', '#FF0000', '#0000FF'),
        mk('#000FFF', '#008000', '#FF0000', '#808000', '#FF0080'),
      ];
      break;
    case 'Rainbow':
      speed = 10;
      src = ['#FF0000', '#FFA500', '#FFFF00', '#00FF00', '#00FFFF', '#0000FF', '#FF00FF', '#FF0000'].map((c) =>
        solidFrame(hexToRgb(c)),
      );
      break;
    case 'Pulse':
      speed = 5;
      src = [
        mk('#FF00C8', '#FF0000', '#8000FF', '#8000FF', '#FF0000'),
        mk('#0080FF', '#000000', '#0080FF', '#0080FF', '#000000'),
      ];
      break;
    case 'Standoff':
      speed = 10;
      src = [mk('#FFFFFF', '#00B3FF', '#0040FF', '#FF0500', '#FF0500')];
      break;
    case 'Alarm':
      speed = 18;
      src = ['#FF0000', '#000000', '#FF0000', '#000000', '#000000', '#000000'].map((c) => solidFrame(hexToRgb(c)));
      break;
    case 'Off':
      speed = 10;
      src = [solidFrame({ r: 0, g: 0, b: 0 })];
      break;
  }

  const frames: LightFrame[] = Array.from({ length: FRAME_COUNT }, (_, i) =>
    src[i] ? structuredClone(src[i]) : solidFrame({ r: 0, g: 0, b: 0 }),
  );
  return {
    keyframe_count: Math.max(1, Math.min(FRAME_COUNT, src.length)),
    effect_count: 5,
    speed,
    brightness: Math.max(0, Math.min(100, brightness)),
    frames,
  };
}

export function defaultKeyMapping(): KeyMapping {
  return {
    turbo_enabled: false,
    turbo_speed: 0,
    map_enabled: false,
    map_to: [0, 0, 0],
    toggle: false,
  };
}

export function defaultCurve(): Curve {
  return {
    enabled: false,
    curve_type: 0,
    curvature: 100,
    points: [
      [0, 0],
      [64, 64],
      [128, 128],
      [192, 192],
      [255, 255],
    ],
  };
}

export function defaultDeadzone(start = 10, end = 100): Deadzone {
  return { enabled: true, start, end, anti_start: 0, anti_end: 100 };
}

export function defaultAxisMapping(output = 1): AxisMapping {
  return {
    enabled: false,
    flip_x: false,
    flip_y: false,
    axis_ratio: 50,
    mouse_dpi: 50,
    output,
    cross: 0,
    up: 0,
    down: 0,
    left: 0,
    right: 0,
    outline: 0,
  };
}

export function defaultGameProfile(name = ''): GameProfile {
  const emptyBack = (): BackButton => ({
    mapping: defaultKeyMapping(),
    macro_cfg: { enabled: false, hold_to_trigger: false, loop_enabled: false, loop_ms: 0, steps: [] },
  });
  const emptyTrigger = (): TriggerConfig => ({
    mapping: defaultKeyMapping(),
    deadzone: defaultDeadzone(5, 95),
    hair_trigger: { enabled: false, mode: 1, start: 1, end: 100 },
    curve: defaultCurve(),
  });
  const emptyStick = (out: number): StickConfig => ({
    enabled: true,
    square: 0,
    deadzone: defaultDeadzone(10, 100),
    curve: defaultCurve(),
    map: defaultAxisMapping(out),
  });
  const emptyMotion = (out: number): MotionConfig => ({
    activation: 0,
    activation_key: 0,
    active_axis: 2,
    deadzone: defaultDeadzone(10, 100),
    curve: defaultCurve(),
    map: defaultAxisMapping(out),
  });

  return {
    name,
    fun: {
      motors: { left: 75, right: 75, left_trigger: 75, right_trigger: 75 },
      audio: { enabled: false, volume: 0, mixer: 0, mic_mute: 0, mic_sensitivity: 0 },
      shift: { enabled: false, value: 0 },
      dpad_diagonal_lock: false,
      xinput_abxy_swap: false,
      switch_abxy_swap: false,
      report_rate: 2,
      reserved: new Array(17).fill(0),
    },
    buttons: Array.from({ length: 16 }, () => defaultKeyMapping()),
    l4: emptyBack(),
    r4: emptyBack(),
    lt: emptyTrigger(),
    rt: emptyTrigger(),
    left_stick: emptyStick(1),
    right_stick: emptyStick(2),
    gyro_aim: emptyMotion(1),
    gyro_tilt: emptyMotion(2),
  };
}

export function resetProfileSection(current: GameProfile, section: ProfileResetSection): GameProfile {
  const def = defaultGameProfile();
  if (section === 'all') return def;
  const next = structuredClone(current);
  switch (section) {
    case 'general':
      next.fun = def.fun;
      break;
    case 'mapping':
      next.buttons = def.buttons;
      next.l4 = def.l4;
      next.r4 = def.r4;
      next.lt.mapping = def.lt.mapping;
      next.rt.mapping = def.rt.mapping;
      break;
    case 'sticks':
      next.left_stick = def.left_stick;
      next.right_stick = def.right_stick;
      break;
    case 'triggers':
      next.lt.deadzone = def.lt.deadzone;
      next.lt.hair_trigger = def.lt.hair_trigger;
      next.lt.curve = def.lt.curve;
      next.rt.deadzone = def.rt.deadzone;
      next.rt.hair_trigger = def.rt.hair_trigger;
      next.rt.curve = def.rt.curve;
      break;
    case 'motion':
      next.gyro_aim = def.gyro_aim;
      next.gyro_tilt = def.gyro_tilt;
      break;
  }
  return next;
}

export function defaultLightProfile(): LightProfile {
  const chargingFrames: LightFrame[] = Array.from({ length: FRAME_COUNT }, () =>
    solidFrame({ r: 0, g: 0, b: 0 }),
  );
  chargingFrames[0] = {
    lower_left: { r: 0xcc, g: 0xa3, b: 0xa3 },
    lower_right: { r: 0xcc, g: 0xa3, b: 0xa3 },
    upper_left: { r: 0xcc, g: 0xcc, b: 0xcc },
    home: { r: 0xcc, g: 0xcc, b: 0xcc },
    upper_right: { r: 0xcc, g: 0xcc, b: 0xcc },
  };
  chargingFrames[1] = {
    lower_left: { r: 0x66, g: 0xcc, b: 0xcc },
    lower_right: { r: 0x66, g: 0xcc, b: 0xcc },
    upper_left: { r: 0xcc, g: 0xcc, b: 0xcc },
    home: { r: 0xcc, g: 0xcc, b: 0xcc },
    upper_right: { r: 0xcc, g: 0xcc, b: 0xcc },
  };
  return {
    active_animation: 0,
    animations: [
      buildPresetAnimation('Flow', 100),
      buildPresetAnimation('Pulse', 100),
      buildPresetAnimation('Standoff', 100),
      buildPresetAnimation('Rainbow', 100),
      {
        keyframe_count: 2,
        effect_count: 5,
        speed: 1,
        brightness: 100,
        frames: chargingFrames,
      },
    ],
    audio_reactive: false,
    user_effect_index: 0,
    profile_led: { r: 0, g: 0, b: 0 },
    raise_to_wake: false,
    standby_minutes: 10,
    reserved: [1, 0, 0, 0, 0, 0, 0],
  };
}

export function defaultState(): Cyclone2State {
  const snap = (): InputSnapshot => ({
    left_stick: { x: 0, y: 0 },
    right_stick: { x: 0, y: 0 },
    left_trigger: 0,
    right_trigger: 0,
    hat: 'Neutral',
    buttons: {
      a: false,
      b: false,
      x: false,
      y: false,
      lb: false,
      rb: false,
      ls: false,
      rs: false,
      view: false,
      menu: false,
      home: false,
      capture: false,
      l4: false,
      r4: false,
      m: false,
    },
  });
  return {
    mapped: snap(),
    physical: snap(),
    battery_level: 100,
    charge_state: 0,
    leds: {
      home: { r: 45, g: 212, b: 191 },
      lower_left: { r: 56, g: 189, b: 248 },
      lower_right: { r: 167, g: 139, b: 250 },
      upper_left: { r: 0, g: 0, b: 0 },
      upper_right: { r: 45, g: 212, b: 191 },
    },
    imu: { gyro: { x: 0, y: 0, z: 0 }, accel: { x: 0, y: 0, z: 8192 } },
  };
}

// ---------- Binary GameProfile Codec (680 B) ----------

class BinReader {
  pos = 0;
  constructor(private readonly buf: Uint8Array) {}
  u8(): number {
    return this.buf[this.pos++];
  }
  flag(): boolean {
    return (this.u8() & 1) !== 0;
  }
  u16be(): number {
    const hi = this.u8();
    const lo = this.u8();
    return (hi << 8) | lo;
  }
  slice(n: number): Uint8Array {
    const s = this.buf.subarray(this.pos, this.pos + n);
    this.pos += n;
    return s;
  }
}

class BinWriter {
  buf: number[] = [];
  u8(v: number) {
    this.buf.push(v & 0xff);
  }
  flag(v: boolean) {
    this.buf.push(v ? 1 : 0);
  }
  u16be(v: number) {
    this.buf.push((v >> 8) & 0xff, v & 0xff);
  }
  bytesPadded(src: ArrayLike<number>, len: number) {
    const n = Math.min(src.length, len);
    for (let i = 0; i < n; i++) this.buf.push(src[i] & 0xff);
    for (let i = n; i < len; i++) this.buf.push(0);
  }
}

function readKM(r: BinReader): KeyMapping {
  return {
    turbo_enabled: r.flag(),
    turbo_speed: r.u8(),
    map_enabled: r.flag(),
    map_to: [r.u8(), r.u8(), r.u8()],
    toggle: r.flag(),
  };
}

function writeKM(w: BinWriter, k: KeyMapping) {
  w.flag(k.turbo_enabled);
  w.u8(Math.min(30, k.turbo_speed));
  w.flag(k.map_enabled);
  w.bytesPadded(k.map_to, 3);
  w.flag(k.toggle);
}

function readMacro(r: BinReader): Macro {
  const flags = r.u8();
  const loop_ms = r.u16be();
  const count = Math.min(MACRO_STEP_COUNT, r.u8());
  const steps: MacroStep[] = [];
  for (let i = 0; i < MACRO_STEP_COUNT; i++) {
    const key = r.u8();
    const hold_ms = r.u16be();
    const delay_ms = i < MACRO_STEP_COUNT - 1 ? r.u16be() : 0;
    if (i < count) steps.push({ key, hold_ms, delay_ms });
  }
  return {
    enabled: (flags & 1) !== 0,
    hold_to_trigger: (flags & 2) !== 0,
    loop_enabled: (flags & 4) !== 0,
    loop_ms,
    steps,
  };
}

function writeMacro(w: BinWriter, m: Macro) {
  const flags = (m.enabled ? 1 : 0) | (m.hold_to_trigger ? 2 : 0) | (m.loop_enabled ? 4 : 0);
  const count = Math.min(MACRO_STEP_COUNT, m.steps.length);
  w.u8(flags);
  w.u16be(m.loop_ms);
  w.u8(count);
  for (let i = 0; i < MACRO_STEP_COUNT; i++) {
    const s = m.steps[i] ?? { key: 0, hold_ms: 0, delay_ms: 0 };
    w.u8(s.key);
    w.u16be(s.hold_ms);
    if (i < MACRO_STEP_COUNT - 1) w.u16be(s.delay_ms);
  }
}

function readDZ(r: BinReader): Deadzone {
  return { enabled: r.flag(), start: r.u8(), end: r.u8(), anti_start: r.u8(), anti_end: r.u8() };
}

function writeDZ(w: BinWriter, d: Deadzone) {
  w.flag(d.enabled);
  w.u8(Math.min(100, d.start));
  w.u8(Math.min(100, d.end));
  w.u8(Math.min(100, d.anti_start));
  w.u8(Math.min(100, d.anti_end));
}

function readCurve(r: BinReader): Curve {
  const enabled = r.flag();
  const curve_type = r.u8();
  const curvature = r.u8();
  const pts: [number, number][] = [];
  for (let i = 0; i < 5; i++) pts.push([r.u8(), r.u8()]);
  return {
    enabled,
    curve_type,
    curvature,
    points: pts as Curve['points'],
  };
}

function writeCurve(w: BinWriter, c: Curve) {
  w.flag(c.enabled);
  w.u8(c.curve_type);
  w.u8(Math.min(100, c.curvature));
  for (const [x, y] of c.points) {
    w.u8(x);
    w.u8(y);
  }
}

function readTrigger(r: BinReader): TriggerConfig {
  const turbo_enabled = r.flag();
  const turbo_speed = r.u8();
  const deadzone = readDZ(r);
  const map_enabled = r.flag();
  const map_to: [number, number, number] = [r.u8(), r.u8(), r.u8()];
  const toggle = r.flag();
  const status = r.u8();
  const hair_trigger = {
    enabled: (status & 0x80) !== 0,
    mode: status & 0x03,
    start: r.u8(),
    end: r.u8(),
  };
  const curve = readCurve(r);
  return {
    mapping: { turbo_enabled, turbo_speed, map_enabled, map_to, toggle },
    deadzone,
    hair_trigger,
    curve,
  };
}

function writeTrigger(w: BinWriter, t: TriggerConfig) {
  w.flag(t.mapping.turbo_enabled);
  w.u8(Math.min(30, t.mapping.turbo_speed));
  writeDZ(w, t.deadzone);
  w.flag(t.mapping.map_enabled);
  w.bytesPadded(t.mapping.map_to, 3);
  w.flag(t.mapping.toggle);
  w.u8((t.hair_trigger.enabled ? 0x80 : 0) | (t.hair_trigger.mode & 0x03));
  w.u8(Math.max(1, Math.min(100, t.hair_trigger.start)));
  w.u8(Math.max(1, Math.min(100, t.hair_trigger.end)));
  writeCurve(w, t.curve);
}

function readAxisMap(r: BinReader): AxisMapping {
  return {
    enabled: r.flag(),
    flip_x: r.flag(),
    flip_y: r.flag(),
    axis_ratio: r.u8(),
    mouse_dpi: r.u8(),
    output: r.u8(),
    cross: r.u8(),
    up: r.u8(),
    down: r.u8(),
    left: r.u8(),
    right: r.u8(),
    outline: r.u8(),
  };
}

function writeAxisMap(w: BinWriter, m: AxisMapping) {
  w.flag(m.enabled);
  w.flag(m.flip_x);
  w.flag(m.flip_y);
  w.u8(m.axis_ratio);
  w.u8(m.mouse_dpi);
  w.u8(m.output);
  w.u8(m.cross);
  w.u8(m.up);
  w.u8(m.down);
  w.u8(m.left);
  w.u8(m.right);
  w.u8(m.outline);
}

function readStick(r: BinReader): StickConfig {
  return { enabled: r.flag(), square: r.u8(), deadzone: readDZ(r), curve: readCurve(r), map: readAxisMap(r) };
}

function writeStick(w: BinWriter, s: StickConfig) {
  w.flag(s.enabled);
  w.u8(s.square);
  writeDZ(w, s.deadzone);
  writeCurve(w, s.curve);
  writeAxisMap(w, s.map);
}

function readMotion(r: BinReader): MotionConfig {
  return {
    activation: r.u8(),
    activation_key: r.u8(),
    active_axis: r.u8(),
    deadzone: readDZ(r),
    curve: readCurve(r),
    map: readAxisMap(r),
  };
}

function writeMotion(w: BinWriter, m: MotionConfig) {
  w.u8(m.activation);
  w.u8(m.activation_key);
  w.u8(m.active_axis);
  writeDZ(w, m.deadzone);
  writeCurve(w, m.curve);
  writeAxisMap(w, m.map);
}

export function decodeGameProfile(bytes: Uint8Array): GameProfile {
  if (bytes.length !== GAME_PROFILE_SIZE) {
    throw new Error(`Expected ${GAME_PROFILE_SIZE}B game profile, got ${bytes.length}`);
  }
  const r = new BinReader(bytes);
  const nameRaw = r.slice(32);
  const nul = nameRaw.indexOf(0);
  const name = new TextDecoder().decode(nul >= 0 ? nameRaw.subarray(0, nul) : nameRaw).trim();
  const motors = { left: r.u8(), right: r.u8(), left_trigger: r.u8(), right_trigger: r.u8() };
  const audio = { enabled: r.flag(), volume: r.u8(), mixer: r.u8(), mic_mute: r.u8(), mic_sensitivity: r.u8() };
  const shift = { enabled: r.flag(), value: r.u8() };
  const dpad_diagonal_lock = r.flag();
  const xinput_abxy_swap = r.flag();
  const switch_abxy_swap = r.flag();
  const report_rate = r.u8();
  const reserved = Array.from(r.slice(17));
  const buttons = Array.from({ length: 16 }, () => readKM(r));
  const l4 = { mapping: readKM(r), macro_cfg: readMacro(r) };
  const r4 = { mapping: readKM(r), macro_cfg: readMacro(r) };
  const lt = readTrigger(r);
  const rt = readTrigger(r);
  const left_stick = readStick(r);
  const right_stick = readStick(r);
  const gyro_aim = readMotion(r);
  const gyro_tilt = readMotion(r);
  return {
    name,
    fun: { motors, audio, shift, dpad_diagonal_lock, xinput_abxy_swap, switch_abxy_swap, report_rate, reserved },
    buttons,
    l4,
    r4,
    lt,
    rt,
    left_stick,
    right_stick,
    gyro_aim,
    gyro_tilt,
  };
}

export function encodeGameProfile(p: GameProfile): Uint8Array {
  const w = new BinWriter();
  const nameBytes = new TextEncoder().encode(p.name).subarray(0, 31);
  w.bytesPadded(nameBytes, 32);
  w.u8(p.fun.motors.left);
  w.u8(p.fun.motors.right);
  w.u8(p.fun.motors.left_trigger);
  w.u8(p.fun.motors.right_trigger);
  w.flag(p.fun.audio.enabled);
  w.u8(p.fun.audio.volume);
  w.u8(p.fun.audio.mixer);
  w.u8(p.fun.audio.mic_mute);
  w.u8(p.fun.audio.mic_sensitivity);
  w.flag(p.fun.shift.enabled);
  w.u8(p.fun.shift.value);
  w.flag(p.fun.dpad_diagonal_lock);
  w.flag(p.fun.xinput_abxy_swap);
  w.flag(p.fun.switch_abxy_swap);
  w.u8(p.fun.report_rate);
  w.bytesPadded(p.fun.reserved, 17);
  for (let i = 0; i < 16; i++) writeKM(w, p.buttons[i] ?? defaultKeyMapping());
  writeKM(w, p.l4.mapping);
  writeMacro(w, p.l4.macro_cfg);
  writeKM(w, p.r4.mapping);
  writeMacro(w, p.r4.macro_cfg);
  writeTrigger(w, p.lt);
  writeTrigger(w, p.rt);
  writeStick(w, p.left_stick);
  writeStick(w, p.right_stick);
  writeMotion(w, p.gyro_aim);
  writeMotion(w, p.gyro_tilt);
  return new Uint8Array(w.buf);
}

// ---------- Binary LightProfile Codec (635 B) ----------

export function decodeLightProfile(bytes: Uint8Array): LightProfile {
  if (bytes.length !== LIGHT_PROFILE_SIZE) {
    throw new Error(`Expected ${LIGHT_PROFILE_SIZE}B light profile, got ${bytes.length}`);
  }
  const rgbAt = (o: number): Rgb => ({ r: bytes[o], g: bytes[o + 1], b: bytes[o + 2] });
  const animations: LightAnimation[] = [];
  for (let a = 0; a < 5; a++) {
    const base = 1 + a * 124;
    const frames: LightFrame[] = [];
    for (let f = 0; f < 8; f++) {
      const fb = base + 4 + f * 15;
      frames.push({
        lower_left: rgbAt(fb),
        lower_right: rgbAt(fb + 3),
        upper_left: rgbAt(fb + 6),
        home: rgbAt(fb + 9),
        upper_right: rgbAt(fb + 12),
      });
    }
    animations.push({
      keyframe_count: Math.max(1, Math.min(8, bytes[base])),
      effect_count: bytes[base + 1] || 5,
      speed: Math.max(0, 20 - Math.min(20, bytes[base + 2])),
      brightness: Math.min(100, bytes[base + 3]),
      frames,
    });
  }
  const t = 621;
  return {
    active_animation: Math.min(3, bytes[0]),
    animations,
    audio_reactive: (bytes[t] & 1) === 1,
    user_effect_index: bytes[t + 1],
    profile_led: rgbAt(t + 2),
    raise_to_wake: (bytes[t + 5] & 1) === 1,
    standby_minutes: bytes[t + 6],
    reserved: Array.from(bytes.subarray(t + 7, t + 14)),
  };
}

export function encodeLightProfile(p: LightProfile): Uint8Array {
  const out = new Uint8Array(LIGHT_PROFILE_SIZE);
  const putRgb = (o: number, c: Rgb) => {
    out[o] = c.r & 0xff;
    out[o + 1] = c.g & 0xff;
    out[o + 2] = c.b & 0xff;
  };
  out[0] = Math.min(3, p.active_animation);
  for (let a = 0; a < 5; a++) {
    const anim = p.animations[a];
    const base = 1 + a * 124;
    out[base] = Math.max(1, Math.min(8, anim.keyframe_count));
    out[base + 1] = anim.effect_count || 5;
    out[base + 2] = Math.max(0, 20 - Math.min(20, anim.speed));
    out[base + 3] = Math.min(100, anim.brightness);
    for (let f = 0; f < 8; f++) {
      const fr = anim.frames[f] ?? solidFrame({ r: 0, g: 0, b: 0 });
      const fb = base + 4 + f * 15;
      putRgb(fb, fr.lower_left);
      putRgb(fb + 3, fr.lower_right);
      putRgb(fb + 6, fr.upper_left);
      putRgb(fb + 9, fr.home);
      putRgb(fb + 12, fr.upper_right);
    }
  }
  const t = 621;
  out[t] = p.audio_reactive ? 1 : 0;
  out[t + 1] = p.user_effect_index & 0xff;
  putRgb(t + 2, p.profile_led);
  out[t + 5] = p.raise_to_wake ? 1 : 0;
  out[t + 6] = p.standby_minutes & 0xff;
  for (let i = 0; i < 7; i++) out[t + 7 + i] = (p.reserved[i] ?? 0) & 0xff;
  return out;
}

// ---------- Live State Report 0x12 Parser ----------

const HAT_MAP: HatDirection[] = [
  'Up',
  'UpRight',
  'Right',
  'DownRight',
  'Down',
  'DownLeft',
  'Left',
  'UpLeft',
];

function normAxis(v: number): number {
  const delta = v - 128;
  return Math.max(-1, Math.min(1, delta / (delta > 0 ? 127 : 128)));
}

function parseInputs(d: Uint8Array, base: number): InputSnapshot {
  const face = d[base + 4];
  const sh = d[base + 5];
  const sys = d[base + 6];
  const back = d[60];
  const bit = (byte: number, n: number) => (byte & (1 << n)) !== 0;
  return {
    left_stick: { x: normAxis(d[base]), y: normAxis(d[base + 1]) },
    right_stick: { x: normAxis(d[base + 2]), y: normAxis(d[base + 3]) },
    left_trigger: d[base + 7],
    right_trigger: d[base + 8],
    hat: HAT_MAP[face & 0x0f] ?? 'Neutral',
    buttons: {
      x: bit(face, 4),
      a: bit(face, 5),
      b: bit(face, 6),
      y: bit(face, 7),
      lb: bit(sh, 0),
      rb: bit(sh, 1),
      view: bit(sh, 4),
      menu: bit(sh, 5),
      ls: bit(sh, 6),
      rs: bit(sh, 7),
      home: bit(sys, 0),
      capture: bit(sys, 1),
      l4: bit(back, 3),
      r4: bit(back, 4),
      m: bit(back, 5),
    },
  };
}

export function parseStateReport(rawWithId: Uint8Array): Cyclone2State | null {
  if (rawWithId.length < 63 || rawWithId[0] !== 0x12) return null;
  const view = new DataView(rawWithId.buffer, rawWithId.byteOffset, rawWithId.byteLength);
  const vec3 = (o: number) => ({
    x: view.getInt16(o, true),
    y: view.getInt16(o + 2, true),
    z: view.getInt16(o + 4, true),
  });
  const rgb = (o: number): Rgb => ({ r: rawWithId[o], g: rawWithId[o + 1], b: rawWithId[o + 2] });
  return {
    mapped: parseInputs(rawWithId, 1),
    physical: parseInputs(rawWithId, 54),
    imu: { gyro: vec3(13), accel: vec3(19) },
    charge_state: rawWithId[35],
    battery_level: rawWithId[36],
    leds: {
      home: rgb(38),
      lower_left: rgb(41),
      lower_right: rgb(44),
      upper_left: rgb(47),
      upper_right: rgb(50),
    },
  };
}
