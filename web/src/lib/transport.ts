// Unified dual-transport engine supporting:
// 1. BridgeTransport (`cyclone-bridge` HTTP + 60Hz WS — macOS native nusb + full BR23 flashing in any browser or native WKWebView app)
// 2. WebHidTransport (direct browser WebHID on Windows / Linux Chrome/Edge — zero install!)
// 3. DemoTransport (interactive simulated Cyclone 2 so users can explore the UI offline without hardware)

import {
  GAME_PROFILE_SIZE,
  LIGHT_PROFILE_SIZE,
  decodeGameProfile,
  decodeLightProfile,
  defaultGameProfile,
  defaultLightProfile,
  defaultState,
  encodeGameProfile,
  encodeLightProfile,
  parseStateReport,
  resetProfileSection,
} from './codecs';
import type {
  CachedUfwEntry,
  ConnectRelease,
  ConnectedDeviceSummary,
  Cyclone2State,
  DiscoveredDevice,
  FirmwareVersion,
  FlashReport,
  FullBackup,
  GameProfile,
  LightProfile,
  ProfileResetSection,
  TransportKind,
  UbootDeviceInfo,
} from './types';

export interface ConnectResult {
  kind: TransportKind;
  selectedId?: string;
  device: DiscoveredDevice;
  firmware: FirmwareVersion;
  activeProfile: number;
  profile: GameProfile;
  light: LightProfile;
  devices?: ConnectedDeviceSummary[];
  capabilities: {
    uboot: boolean;
    cdnFetch: boolean;
  };
}

export interface ConnectionEventMeta {
  selectedId?: string | null;
  device?: DiscoveredDevice | null;
  firmware?: FirmwareVersion | null;
  activeProfile?: number;
  ubootPresent?: boolean;
  devices?: ConnectedDeviceSummary[];
}

export interface TransportCallbacks {
  onState: (state: Cyclone2State, packets: number) => void;
  onConnection: (connected: boolean, error?: string, meta?: ConnectionEventMeta) => void;
  onDevices?: (devices: ConnectedDeviceSummary[], selectedId: string | null) => void;
  onProfileChanged: (profileNum: number) => void;
  onFwLog: (line: string) => void;
  onFwJob: (job: {
    busy: boolean;
    kind: string;
    ok?: boolean;
    message?: string;
    probe?: UbootDeviceInfo;
    report?: FlashReport;
    cached?: CachedUfwEntry[];
  }) => void;
}

export interface StudioTransport {
  readonly kind: TransportKind;
  readonly bridgeUrl?: string;
  disconnect(): Promise<void>;
  selectDevice?(deviceId: string): Promise<ConnectResult>;
  readProfile(num: number): Promise<GameProfile>;
  writeProfile(num: number, profile: GameProfile): Promise<boolean>;
  resetProfile(num: number, section?: ProfileResetSection): Promise<GameProfile>;
  switchProfile(num: number): Promise<GameProfile>;
  readLight(): Promise<LightProfile>;
  writeLight(light: LightProfile, play?: boolean): Promise<boolean>;
  resetLight(): Promise<LightProfile>;
  playLights(): Promise<void>;
  showLightFrame(frame: number): Promise<void>;
  vibrate(left: number, right: number, durationMs: number): Promise<void>;
  setTestMode(enabled: boolean): Promise<void>;
  setMacroRecording(target: 'l4' | 'r4', state: 'start' | 'stop' | 'cancel'): Promise<void>;
  setCalibration(state: number): Promise<void>;
  exportBackup(): Promise<FullBackup>;
  restoreBackup(backup: FullBackup): Promise<void>;
  // Optional firmware bridge capabilities
  getCachedUfws?(): Promise<CachedUfwEntry[]>;
  fetchLatestUfws?(): Promise<void>;
  uploadUfwToCache?(fileName: string, data: Uint8Array): Promise<CachedUfwEntry>;
  probeUboot?(alreadyInUboot: boolean): Promise<void>;
  backupFlash?(alreadyInUboot: boolean): Promise<void>;
  flashUfw?(path: string, dryRun: boolean, alreadyInUboot: boolean): Promise<void>;
}

declare global {
  interface Window {
    __UCON_NATIVE_APP__?: boolean;
    __UCON_BRIDGE_URL__?: string;
    __CYCLONE_NATIVE_APP__?: boolean;
    __CYCLONE_BRIDGE_URL__?: string;
  }
}

export const DEFAULT_BRIDGE_URL = 'http://127.0.0.1:41790';

export function resolveCandidateBridgeUrl(): string {
  if (typeof window !== 'undefined') {
    if (window.__UCON_BRIDGE_URL__) return window.__UCON_BRIDGE_URL__;
    if (window.__CYCLONE_BRIDGE_URL__) return window.__CYCLONE_BRIDGE_URL__;
    // If served directly by `ucon serve` or `ucon-desktop`
    if (
      (window.location.hostname === '127.0.0.1' || window.location.hostname === 'localhost') &&
      window.location.port !== '5173' &&
      window.location.port !== '8787'
    ) {
      return window.location.origin;
    }
  }
  return DEFAULT_BRIDGE_URL;
}

export async function probeBridgeHealth(url = resolveCandidateBridgeUrl()): Promise<boolean> {
  try {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 900);
    const res = await fetch(`${url}/api/health`, { signal: ctrl.signal });
    clearTimeout(timer);
    if (!res.ok) return false;
    const j = (await res.json()) as { ok?: boolean; name?: string };
    return j.ok === true && (j.name === 'ucon-bridge' || j.name === 'cyclone-bridge');
  } catch {
    return false;
  }
}

/** Check latest GameSir Connect release from either local bridge or Cloudflare Worker `/api/firmware/latest`. */
export async function fetchLatestRelease(bridgeUrl?: string): Promise<ConnectRelease> {
  const rawList = bridgeUrl
    ? [`${bridgeUrl}/api/firmware/latest`, '/api/firmware/latest']
    : ['/api/firmware/latest', `${DEFAULT_BRIDGE_URL}/api/firmware/latest`];
  const origin = typeof window !== 'undefined' ? window.location.origin : '';
  const candidates = Array.from(
    new Set(rawList.map((u) => (u.startsWith('/') && origin ? `${origin}${u}` : u))),
  );
  let lastErr = 'Could not reach firmware API';
  for (const url of candidates) {
    try {
      const res = await fetch(url);
      if (res.ok) {
        return (await res.json()) as ConnectRelease;
      }
      const txt = await res.text();
      try {
        const parsed = JSON.parse(txt) as { error?: string };
        lastErr = parsed.error || txt || `HTTP ${res.status}`;
      } catch {
        lastErr = txt || `HTTP ${res.status}`;
      }
    } catch (e) {
      lastErr = e instanceof Error ? e.message : String(e);
    }
  }
  throw new Error(lastErr);
}

// ---------- 1. Local Rust Bridge Transport ----------

export class BridgeTransport implements StudioTransport {
  readonly kind: TransportKind = 'bridge';
  readonly bridgeUrl: string;
  private ws: WebSocket | null = null;
  private closed = false;

  constructor(url: string, private readonly cb: TransportCallbacks) {
    this.bridgeUrl = url.replace(/\/$/, '');
  }

  private async req<T>(path: string, init?: RequestInit): Promise<T> {
    const res = await fetch(`${this.bridgeUrl}${path}`, {
      headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
      ...init,
    });
    const text = await res.text();
    const parsed = text ? JSON.parse(text) : {};
    if (!res.ok) {
      throw new Error(parsed.error || `HTTP ${res.status}`);
    }
    return parsed as T;
  }

  ensureWs() {
    this.closed = false;
    if (!this.ws || this.ws.readyState === WebSocket.CLOSED || this.ws.readyState === WebSocket.CLOSING) {
      this.openWs();
    }
  }

  getStatus(): Promise<{
    connected: boolean;
    uboot_present: boolean;
    busy: boolean;
    device: DiscoveredDevice | null;
    firmware: FirmwareVersion | null;
    active_profile: number;
  }> {
    return this.req('/api/status');
  }

  async connect(deviceId?: string): Promise<ConnectResult> {
    this.ensureWs();
    const data = await this.req<{
      selected_id?: string;
      device: DiscoveredDevice;
      firmware: FirmwareVersion;
      active_profile: number;
      profile: GameProfile;
      light: LightProfile;
      devices?: ConnectedDeviceSummary[];
    }>('/api/connect', {
      method: 'POST',
      body: deviceId ? JSON.stringify({ device_id: deviceId }) : '{}',
    });
    return {
      kind: 'bridge',
      selectedId: data.selected_id,
      device: data.device,
      firmware: data.firmware,
      activeProfile: data.active_profile,
      profile: data.profile,
      light: data.light,
      devices: data.devices,
      capabilities: { uboot: true, cdnFetch: true },
    };
  }

  async selectDevice(deviceId: string): Promise<ConnectResult> {
    this.ensureWs();
    const data = await this.req<{
      selected_id?: string;
      device: DiscoveredDevice;
      firmware: FirmwareVersion;
      active_profile: number;
      profile: GameProfile;
      light: LightProfile;
      devices?: ConnectedDeviceSummary[];
    }>(`/api/devices/${encodeURIComponent(deviceId)}/select`, { method: 'POST' });
    return {
      kind: 'bridge',
      selectedId: data.selected_id,
      device: data.device,
      firmware: data.firmware,
      activeProfile: data.active_profile,
      profile: data.profile,
      light: data.light,
      devices: data.devices,
      capabilities: { uboot: true, cdnFetch: true },
    };
  }

  private openWs() {
    if (this.ws) {
      try {
        this.ws.close();
      } catch {}
    }
    const wsUrl = this.bridgeUrl.replace(/^http/, 'ws') + '/ws';
    const ws = new WebSocket(wsUrl);
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data as string);
        if (msg.type === 'state') {
          this.cb.onState(msg.state as Cyclone2State, msg.packets as number);
        } else if (msg.type === 'devices') {
          this.cb.onDevices?.(
            (msg.devices as ConnectedDeviceSummary[]) ?? [],
            (msg.selected_id as string | null) ?? null,
          );
        } else if (msg.type === 'connection') {
          this.cb.onConnection(Boolean(msg.connected), msg.error ?? undefined, {
            selectedId: (msg.selected_id as string | null) ?? null,
            device: (msg.device as DiscoveredDevice | null) ?? null,
            firmware: (msg.firmware as FirmwareVersion | null) ?? null,
            activeProfile: typeof msg.active_profile === 'number' ? msg.active_profile : undefined,
            ubootPresent: Boolean(msg.uboot_present),
            devices: (msg.devices as ConnectedDeviceSummary[] | undefined) ?? undefined,
          });
        } else if (msg.type === 'profile_changed') {
          this.cb.onProfileChanged(msg.profile_num as number);
        } else if (msg.type === 'fw_log') {
          this.cb.onFwLog(msg.line as string);
        } else if (msg.type === 'fw_job') {
          this.cb.onFwJob(msg);
        }
      } catch {}
    };
    ws.onclose = () => {
      if (!this.closed) {
        setTimeout(() => {
          if (!this.closed) this.openWs();
        }, 1500);
      }
    };
    this.ws = ws;
  }

  async disconnect(): Promise<void> {
    this.closed = true;
    try {
      this.ws?.close();
    } catch {}
    await this.req('/api/disconnect', { method: 'POST' }).catch(() => {});
  }

  readProfile(num: number): Promise<GameProfile> {
    return this.req(`/api/profile/${num}`);
  }

  async writeProfile(num: number, profile: GameProfile): Promise<boolean> {
    const r = await this.req<{ changed: boolean }>(`/api/profile/${num}`, {
      method: 'PUT',
      body: JSON.stringify(profile),
    });
    return r.changed;
  }

  resetProfile(num: number, section: ProfileResetSection = 'all'): Promise<GameProfile> {
    return this.req(`/api/profile/${num}/reset`, {
      method: 'POST',
      body: JSON.stringify({ section }),
    });
  }

  async switchProfile(num: number): Promise<GameProfile> {
    const r = await this.req<{ profile: GameProfile }>('/api/profile/switch', {
      method: 'POST',
      body: JSON.stringify({ profile: num }),
    });
    return r.profile;
  }

  readLight(): Promise<LightProfile> {
    return this.req('/api/light');
  }

  async writeLight(profile: LightProfile, play = true): Promise<boolean> {
    const r = await this.req<{ changed: boolean }>('/api/light', {
      method: 'PUT',
      body: JSON.stringify({ profile, play }),
    });
    return r.changed;
  }

  resetLight(): Promise<LightProfile> {
    return this.req('/api/light/reset', { method: 'POST' });
  }

  async playLights(): Promise<void> {
    await this.req('/api/light/play', { method: 'POST' });
  }

  async showLightFrame(frame: number): Promise<void> {
    await this.req('/api/light/frame', { method: 'POST', body: JSON.stringify({ frame }) });
  }

  async vibrate(left: number, right: number, durationMs: number): Promise<void> {
    await this.req('/api/vibrate', {
      method: 'POST',
      body: JSON.stringify({ left, right, duration_ms: durationMs }),
    });
  }

  async setTestMode(enabled: boolean): Promise<void> {
    await this.req('/api/test-mode', { method: 'POST', body: JSON.stringify({ enabled }) });
  }

  async setMacroRecording(target: 'l4' | 'r4', state: 'start' | 'stop' | 'cancel'): Promise<void> {
    await this.req('/api/macro-record', { method: 'POST', body: JSON.stringify({ target, state }) });
  }

  async setCalibration(state: number): Promise<void> {
    await this.req('/api/calibration', { method: 'POST', body: JSON.stringify({ state }) });
  }

  exportBackup(): Promise<FullBackup> {
    return this.req('/api/backup');
  }

  async restoreBackup(backup: FullBackup): Promise<void> {
    await this.req('/api/restore', { method: 'POST', body: JSON.stringify(backup) });
  }

  getCachedUfws(): Promise<CachedUfwEntry[]> {
    return this.req('/api/firmware/cached');
  }

  async fetchLatestUfws(): Promise<void> {
    await this.req('/api/firmware/fetch', { method: 'POST' });
  }

  uploadUfwToCache(fileName: string, data: Uint8Array): Promise<CachedUfwEntry> {
    let bin = '';
    const step = 0x8000;
    for (let i = 0; i < data.length; i += step) {
      bin += String.fromCharCode(...data.subarray(i, i + step));
    }
    return this.req('/api/firmware/inspect-upload', {
      method: 'POST',
      body: JSON.stringify({ file_name: fileName, data_base64: btoa(bin), save_to_cache: true }),
    });
  }

  async probeUboot(alreadyInUboot: boolean): Promise<void> {
    await this.req('/api/firmware/probe-uboot', {
      method: 'POST',
      body: JSON.stringify({ already_in_uboot: alreadyInUboot }),
    });
  }

  async backupFlash(alreadyInUboot: boolean): Promise<void> {
    await this.req('/api/firmware/backup-flash', {
      method: 'POST',
      body: JSON.stringify({ already_in_uboot: alreadyInUboot }),
    });
  }

  async flashUfw(path: string, dryRun: boolean, alreadyInUboot: boolean): Promise<void> {
    await this.req('/api/firmware/flash', {
      method: 'POST',
      body: JSON.stringify({ path, dry_run: dryRun, already_in_uboot: alreadyInUboot }),
    });
  }
}

// ---------- 2. Pure-Browser WebHID Transport (Windows / Linux Chrome/Edge) ----------

interface HidDeviceLike {
  vendorId: number;
  productId: number;
  productName: string;
  opened: boolean;
  open(): Promise<void>;
  close(): Promise<void>;
  sendReport(reportId: number, data: BufferSource): Promise<void>;
  addEventListener(type: string, listener: (ev: any) => void): void;
  removeEventListener(type: string, listener: (ev: any) => void): void;
}

export function isWebHidSupported(): boolean {
  return typeof navigator !== 'undefined' && 'hid' in navigator;
}

export class WebHidTransport implements StudioTransport {
  readonly kind: TransportKind = 'webhid';
  private dev: HidDeviceLike | null = null;
  private hbTimer: ReturnType<typeof setInterval> | null = null;
  private testMode = false;
  private packets = 0;
  private responses: Uint8Array[] = [];
  private cache = new Map<number, Uint8Array>();
  private ioChain: Promise<void> = Promise.resolve();

  constructor(private readonly cb: TransportCallbacks) {}

  private onInput = (ev: { reportId: number; data: DataView }) => {
    const raw = new Uint8Array(1 + ev.data.byteLength);
    raw[0] = ev.reportId;
    raw.set(new Uint8Array(ev.data.buffer, ev.data.byteOffset, ev.data.byteLength), 1);

    if (raw[0] === 0x12) {
      const st = parseStateReport(raw);
      if (st) {
        this.packets++;
        this.cb.onState(st, this.packets);
      }
      return;
    }
    if (raw[0] !== 0x10) return;
    if (raw.length >= 2 && raw[1] === 0x0f) {
      this.cache.clear();
      this.cb.onProfileChanged(raw[2] ?? 1);
      return;
    }
    if (raw.length >= 2 && raw[1] !== 0x0e) {
      if (this.responses.length > 128) this.responses.splice(0, 64);
      this.responses.push(raw);
    }
  };

  private async sendPacket(cmd: number, args: number[] = []): Promise<void> {
    if (!this.dev) throw new Error('WebHID device not open');
    const payload = new Uint8Array(63);
    payload[0] = cmd;
    for (let i = 0; i < Math.min(args.length, 62); i++) payload[1 + i] = args[i] & 0xff;
    await this.dev.sendReport(0x0f, payload);
  }

  private request(cmd: number, args: number[], matcher: (r: Uint8Array) => boolean): Promise<Uint8Array> {
    const run = async () => {
      this.responses = [];
      for (let attempt = 0; attempt < 8; attempt++) {
        await this.sendPacket(cmd, args);
        const end = performance.now() + 220;
        while (performance.now() < end) {
          const idx = this.responses.findIndex((r) => !(r[1] === 0x06 && r[2] === 1) && matcher(r));
          if (idx >= 0) {
            return this.responses.splice(idx, 1)[0];
          }
          await new Promise((r) => setTimeout(r, 5));
        }
      }
      throw new Error(`HID command 0x${cmd.toString(16)} timed out`);
    };
    const p = this.ioChain.then(run, run);
    this.ioChain = p.then(
      () => {},
      () => {},
    );
    return p;
  }

  async connect(): Promise<ConnectResult> {
    if (!isWebHidSupported()) {
      throw new Error('WebHID is not supported in this browser. Use Chrome/Edge or the local Rust bridge.');
    }
    const hid = (navigator as unknown as { hid: { requestDevice(opts: unknown): Promise<HidDeviceLike[]> } }).hid;
    const devices = await hid.requestDevice({
      filters: [
        { usagePage: 0xfff0 },
        { vendorId: 0x3537, usagePage: 0xfff0 },
        { vendorId: 0x054c, productId: 0x09cc, usagePage: 0xfff0 },
        { vendorId: 0x3537, productId: 0x1053 },
        { vendorId: 0x3537, productId: 0x100b },
        { vendorId: 0x3537, productId: 0x101d },
        { vendorId: 0x3537, productId: 0x102a },
      ],
    });
    if (!devices.length) {
      throw new Error('No compatible controller selected.');
    }
    const dev = devices[0];
    if (!dev.opened) await dev.open();
    this.dev = dev;
    dev.addEventListener('inputreport', this.onInput);

    await this.sendPacket(0xf2, [0]);
    this.hbTimer = setInterval(() => {
      this.sendPacket(0xf2, [this.testMode ? 1 : 0]).catch(() => {});
    }, 900);

    const fwResp = await this.request(0x09, [], (r) => r[1] === 0x0a);
    const decodeVer = (slice: Uint8Array) => {
      let s = '';
      for (let i = 0; i + 1 < slice.length; i += 2) {
        const ch = slice[i] | (slice[i + 1] << 8);
        if (ch >= 0x30 && ch <= 0x7a) s += String.fromCharCode(ch);
      }
      const trimmed = s.startsWith('0') ? s.slice(1) : s;
      return trimmed ? trimmed.split('').join('.') : '';
    };
    const firmware: FirmwareVersion = {
      controller: decodeVer(fwResp.subarray(2, 10)),
      dongle: decodeVer(fwResp.subarray(10, 18)),
    };

    const curResp = await this.request(0x0b, [], (r) => r[1] === 0x0c);
    const activeProfile = Math.max(1, Math.min(4, curResp[2] || 1));
    const profile = await this.readProfile(activeProfile);
    const light = await this.readLight();

    const isDs4 = dev.vendorId === 0x054c && dev.productId === 0x09cc;
    return {
      kind: 'webhid',
      device: {
        vid: dev.vendorId,
        pid: dev.productId,
        bcd_device: 0,
        product: dev.productName || 'GameSir Cyclone 2',
        serial: 'WebHID',
        description: isDs4 ? 'Cyclone 2 (WebHID · DualShock 4)' : 'Cyclone 2 (WebHID)',
        is_uboot: false,
        is_idle_dongle: false,
        hid_interfaces: [1],
        bus: 'usb_hid',
        mode: isDs4 ? 'dual_shock4' : 'x_input',
        usage_pages: [0xfff0],
        driver_id: 'gamesir.cyclone2',
        vendor_name: 'GameSir',
        configurable: true,
        capabilities: {
          profiles: true,
          lighting: true,
          rumble: true,
          gyro: true,
          macros: true,
          calibration: true,
          firmware_update: false,
          back_buttons_telemetry: true,
        },
      },
      firmware,
      activeProfile,
      profile,
      light,
      capabilities: { uboot: false, cdnFetch: false },
    };
  }

  async disconnect(): Promise<void> {
    if (this.hbTimer) clearInterval(this.hbTimer);
    if (this.dev) {
      this.dev.removeEventListener('inputreport', this.onInput);
      await this.dev.close().catch(() => {});
      this.dev = null;
    }
  }

  private async readBank(bank: number, size: number): Promise<Uint8Array> {
    const out = new Uint8Array(size);
    for (let off = 0; off < size; off += 58) {
      const sz = Math.min(58, size - off);
      const resp = await this.request(
        0x04,
        [bank, (off >> 8) & 0xff, off & 0xff, sz],
        (r) => r[1] === 0x05 && r[2] === bank && (((r[3] << 8) | r[4]) === off),
      );
      const len = Math.min(resp[5] || sz, size - off);
      out.set(resp.subarray(6, 6 + len), off);
    }
    this.cache.set(bank, new Uint8Array(out));
    return out;
  }

  private async writeBank(bank: number, img: Uint8Array): Promise<boolean> {
    const prev = this.cache.get(bank) ?? (await this.readBank(bank, img.length));
    let start = -1;
    let end = -1;
    for (let i = 0; i < img.length; i++) {
      if (prev[i] !== img[i]) {
        if (start < 0) start = i;
        end = i;
      }
    }
    if (start < 0) return false;
    if (bank >= 1 && bank <= 4) {
      await this.request(0x07, [bank], (r) => r[1] === 0x06 && r[2] === 0);
    }
    const slice = img.subarray(start, end + 1);
    for (let i = 0; i < slice.length; i += 58) {
      const chunk = slice.subarray(i, Math.min(i + 58, slice.length));
      const cur = start + i;
      await this.request(
        0x03,
        [bank, (cur >> 8) & 0xff, cur & 0xff, chunk.length, ...chunk],
        (r) => r[1] === 0x06 && r[2] === 0,
      );
    }
    this.cache.set(bank, new Uint8Array(img));
    return true;
  }

  async readProfile(num: number): Promise<GameProfile> {
    return decodeGameProfile(await this.readBank(num, GAME_PROFILE_SIZE));
  }

  writeProfile(num: number, profile: GameProfile): Promise<boolean> {
    return this.writeBank(num, encodeGameProfile(profile));
  }

  async resetProfile(num: number, section: ProfileResetSection = 'all'): Promise<GameProfile> {
    const current = section === 'all' ? defaultGameProfile() : await this.readProfile(num);
    const next = resetProfileSection(current, section);
    await this.writeProfile(num, next);
    return next;
  }

  async switchProfile(num: number): Promise<GameProfile> {
    if (num >= 1 && num <= 4) {
      await this.request(0x07, [num], (r) => r[1] === 0x06 && r[2] === 0);
    }
    return this.readProfile(num);
  }

  async readLight(): Promise<LightProfile> {
    return decodeLightProfile(await this.readBank(32, LIGHT_PROFILE_SIZE));
  }

  async writeLight(light: LightProfile, play = true): Promise<boolean> {
    const changed = await this.writeBank(32, encodeLightProfile(light));
    if (play) await this.playLights();
    return changed;
  }

  async resetLight(): Promise<LightProfile> {
    const def = defaultLightProfile();
    await this.writeLight(def, true);
    return def;
  }

  async playLights(): Promise<void> {
    await this.sendPacket(0x0d, [1, 1]);
  }

  async showLightFrame(frame: number): Promise<void> {
    await this.sendPacket(0x0d, [0, frame + 1]);
  }

  async vibrate(left: number, right: number, durationMs: number): Promise<void> {
    await this.sendPacket(0x20, [0x66, 0x55, left, right]);
    if (durationMs > 0) {
      setTimeout(() => {
        this.sendPacket(0x20, [0x66, 0x55, 0, 0]).catch(() => {});
      }, durationMs);
    }
  }

  async setTestMode(enabled: boolean): Promise<void> {
    this.testMode = enabled;
    await this.sendPacket(0xf2, [enabled ? 1 : 0]);
  }

  async setMacroRecording(target: 'l4' | 'r4', state: 'start' | 'stop' | 'cancel'): Promise<void> {
    const t = target === 'l4' ? 1 : 2;
    const s = state === 'start' ? 1 : state === 'stop' ? 2 : 0;
    await this.sendPacket(0x16, [t, s]);
  }

  async setCalibration(state: number): Promise<void> {
    await this.sendPacket(0xfd, [state]);
  }

  async exportBackup(): Promise<FullBackup> {
    const game_profiles: Record<string, GameProfile> = {};
    for (let i = 1; i <= 5; i++) {
      game_profiles[String(i)] = await this.readProfile(i);
    }
    const light_profile = await this.readLight();
    return {
      schema_version: 1,
      timestamp: new Date().toISOString(),
      device_pid: this.dev?.productId ?? 0x1053,
      firmware: { controller: '3.5.2', dongle: '' },
      active_profile: 1,
      game_profiles,
      light_profile,
    };
  }

  async restoreBackup(backup: FullBackup): Promise<void> {
    for (let i = 1; i <= 5; i++) {
      const gp = backup.game_profiles[String(i)];
      if (gp) await this.writeProfile(i, gp);
    }
    await this.writeLight(backup.light_profile, true);
  }
}

// ---------- 3. Interactive Demo / Simulator Transport ----------

export class DemoTransport implements StudioTransport {
  readonly kind: TransportKind = 'demo';
  private profiles = new Map<number, GameProfile>();
  private light: LightProfile = defaultLightProfile();
  private active = 1;
  private timer: ReturnType<typeof setInterval> | null = null;
  private packets = 0;

  constructor(private readonly cb: TransportCallbacks) {
    this.profiles.set(1, defaultGameProfile('FPS Competitive'));
    this.profiles.set(2, defaultGameProfile('Racing Sim'));
    this.profiles.set(3, defaultGameProfile('RPG / Adventure'));
    this.profiles.set(4, defaultGameProfile('Custom 4'));
    this.profiles.set(5, defaultGameProfile('Shift Layer'));
  }

  async connect(): Promise<ConnectResult> {
    const start = performance.now();
    this.timer = setInterval(() => {
      const t = (performance.now() - start) / 1000;
      const st = defaultState();
      st.mapped.left_stick = { x: Math.sin(t * 1.1) * 0.42, y: Math.cos(t * 0.85) * 0.38 };
      st.physical.left_stick = { x: st.mapped.left_stick.x * 1.04, y: st.mapped.left_stick.y * 1.04 };
      st.mapped.right_stick = { x: Math.cos(t * 0.7) * 0.25, y: Math.sin(t * 1.3) * 0.25 };
      st.physical.right_stick = { ...st.mapped.right_stick };
      st.mapped.left_trigger = Math.round(((Math.sin(t * 1.5) + 1) / 2) * 90);
      st.mapped.right_trigger = Math.round(((Math.cos(t * 1.2) + 1) / 2) * 110);
      st.imu.gyro = {
        x: Math.round(Math.sin(t * 2.1) * 420),
        y: Math.round(Math.cos(t * 1.7) * 350),
        z: Math.round(Math.sin(t * 1.3) * 280),
      };
      st.imu.accel = {
        x: Math.round(Math.sin(t * 0.9) * 1900),
        y: Math.round(Math.cos(t * 0.7) * 1400),
        z: 8000,
      };
      // Cycle live LED colors smoothly from active animation slot
      const anim = this.light.animations[this.light.active_animation] ?? this.light.animations[0];
      const count = Math.max(1, anim.keyframe_count);
      const speed = Math.max(1, anim.speed);
      const pos = (t * speed * 0.14) % count;
      const i0 = Math.floor(pos) % count;
      const i1 = (i0 + 1) % count;
      const frac = pos - Math.floor(pos);
      const lerpC = (a: { r: number; g: number; b: number }, b: { r: number; g: number; b: number }) => ({
        r: Math.round(a.r + (b.r - a.r) * frac),
        g: Math.round(a.g + (b.g - a.g) * frac),
        b: Math.round(a.b + (b.b - a.b) * frac),
      });
      const f0 = anim.frames[i0];
      const f1 = anim.frames[i1];
      st.leds = {
        home: lerpC(f0.home, f1.home),
        lower_left: lerpC(f0.lower_left, f1.lower_left),
        lower_right: lerpC(f0.lower_right, f1.lower_right),
        upper_left: lerpC(f0.upper_left, f1.upper_left),
        upper_right: lerpC(f0.upper_right, f1.upper_right),
      };
      st.battery_level = 92;
      this.packets++;
      this.cb.onState(st, this.packets);
    }, 33);

    return {
      kind: 'demo',
      device: {
        vid: 0x3537,
        pid: 0x1053,
        bcd_device: 0x0352,
        product: 'GameSir Cyclone 2 (Virtual Preview)',
        serial: 'DEMO-CYCLONE2',
        description: 'Cyclone 2 — Interactive Preview Mode',
        is_uboot: false,
        is_idle_dongle: false,
        hid_interfaces: [1],
        capabilities: {
          profiles: true,
          lighting: true,
          rumble: true,
          gyro: true,
          macros: true,
          calibration: true,
          firmware_update: false,
          back_buttons_telemetry: true,
        },
      },
      firmware: { controller: '3.5.6', dongle: '1.2.1' },
      activeProfile: this.active,
      profile: structuredClone(this.profiles.get(this.active)!),
      light: structuredClone(this.light),
      capabilities: { uboot: false, cdnFetch: false },
    };
  }

  async disconnect(): Promise<void> {
    if (this.timer) clearInterval(this.timer);
  }
  async readProfile(num: number): Promise<GameProfile> {
    return structuredClone(this.profiles.get(num) ?? defaultGameProfile(`Profile ${num}`));
  }
  async writeProfile(num: number, profile: GameProfile): Promise<boolean> {
    this.profiles.set(num, structuredClone(profile));
    return true;
  }
  async resetProfile(num: number, section: ProfileResetSection = 'all'): Promise<GameProfile> {
    const cur = await this.readProfile(num);
    const next = resetProfileSection(cur, section);
    this.profiles.set(num, structuredClone(next));
    return next;
  }
  async switchProfile(num: number): Promise<GameProfile> {
    this.active = num;
    return this.readProfile(num);
  }
  async readLight(): Promise<LightProfile> {
    return structuredClone(this.light);
  }
  async writeLight(light: LightProfile): Promise<boolean> {
    this.light = structuredClone(light);
    return true;
  }
  async resetLight(): Promise<LightProfile> {
    this.light = defaultLightProfile();
    return structuredClone(this.light);
  }
  async playLights(): Promise<void> {}
  async showLightFrame(): Promise<void> {}
  async vibrate(): Promise<void> {}
  async setTestMode(): Promise<void> {}
  async setMacroRecording(): Promise<void> {}
  async setCalibration(): Promise<void> {}
  async exportBackup(): Promise<FullBackup> {
    const game_profiles: Record<string, GameProfile> = {};
    for (let i = 1; i <= 5; i++) game_profiles[String(i)] = await this.readProfile(i);
    return {
      schema_version: 1,
      timestamp: new Date().toISOString(),
      device_pid: 0x1053,
      firmware: { controller: '3.5.2', dongle: '1.2.1' },
      active_profile: this.active,
      game_profiles,
      light_profile: structuredClone(this.light),
    };
  }
  async restoreBackup(backup: FullBackup): Promise<void> {
    for (let i = 1; i <= 5; i++) {
      if (backup.game_profiles[String(i)]) this.profiles.set(i, structuredClone(backup.game_profiles[String(i)]));
    }
    this.light = structuredClone(backup.light_profile);
  }
}
