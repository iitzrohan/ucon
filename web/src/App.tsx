import {
  AlertTriangle,
  BatteryCharging,
  BatteryFull,
  BookOpen,
  Compass,
  Cpu,
  Gamepad2,
  Keyboard,
  LayoutDashboard,
  RefreshCw,
  Rocket,
  RotateCcw,
  Save,
  Sliders,
  Sparkles,
  Usb,
  Wifi,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { defaultGameProfile, defaultLightProfile, defaultState } from './lib/codecs';
import {
  BridgeTransport,
  DemoTransport,
  type StudioTransport,
  type TransportCallbacks,
  WebHidTransport,
  fetchLatestRelease,
  isWebHidSupported,
  probeBridgeHealth,
  resolveCandidateBridgeUrl,
} from './lib/transport';
import type {
  CachedUfwEntry,
  ConnectRelease,
  ConnectedDeviceSummary,
  Cyclone2State,
  DiscoveredDevice,
  FirmwareVersion,
  FullBackup,
  GameProfile,
  LightProfile,
  ProfileResetSection,
  TransportKind,
  UbootDeviceInfo,
  UfwImage,
} from './lib/types';
import { ButtonsMacrosView } from './views/ButtonsMacrosView';
import { FirmwareBackupView } from './views/FirmwareBackupView';
import { GeneralRumbleView } from './views/GeneralRumbleView';
import { GyroView } from './views/GyroView';
import { LightingPowerView } from './views/LightingPowerView';
import { OverviewView } from './views/OverviewView';
import { ShortcutsView } from './views/ShortcutsView';
import { SticksTriggersView } from './views/SticksTriggersView';

type NavTab = 'overview' | 'general' | 'sticks' | 'buttons' | 'gyro' | 'lighting' | 'shortcuts' | 'firmware';

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof LayoutDashboard }[] = [
  { id: 'overview', label: 'Overview', icon: LayoutDashboard },
  { id: 'general', label: 'General & Rumble', icon: Sliders },
  { id: 'sticks', label: 'Sticks & Triggers', icon: Gamepad2 },
  { id: 'buttons', label: 'Buttons & Macros', icon: Keyboard },
  { id: 'gyro', label: 'Gyroscope & IMU', icon: Compass },
  { id: 'lighting', label: 'RGB & Power', icon: Sparkles },
  { id: 'shortcuts', label: 'Shortcuts', icon: BookOpen },
  { id: 'firmware', label: 'Firmware & Backup', icon: Rocket },
];

export default function App() {
  const [tab, setTab] = useState<NavTab>('overview');
  const [transportKind, setTransportKind] = useState<TransportKind>('demo');
  const [connected, setConnected] = useState(false);
  const [device, setDevice] = useState<DiscoveredDevice | null>(null);
  const [devices, setDevices] = useState<ConnectedDeviceSummary[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState<string | null>(null);
  const [firmware, setFirmware] = useState<FirmwareVersion | null>(null);
  const [activeProfile, setActiveProfile] = useState(1);
  const [editingProfileNum, setEditingProfileNum] = useState(1);
  const [profile, setProfile] = useState<GameProfile>(() => defaultGameProfile('Profile 1'));
  const [light, setLight] = useState<LightProfile>(() => defaultLightProfile());
  const [liveState, setLiveState] = useState<Cyclone2State>(() => defaultState());
  const [packetCount, setPacketCount] = useState(0);

  const [profileDirty, setProfileDirty] = useState(false);
  const [lightDirty, setLightDirty] = useState(false);
  const [testMode, setTestMode] = useState(false);
  const [busy, setBusy] = useState(false);
  const [resetConfirm, setResetConfirm] = useState<
    | { kind: 'profile'; section: ProfileResetSection; label: string }
    | { kind: 'light'; label: string }
    | null
  >(null);

  const [toast, setToast] = useState<{ msg: string; err: boolean } | null>(null);
  const [latestRelease, setLatestRelease] = useState<ConnectRelease | null>(null);
  const [cachedUfws, setCachedUfws] = useState<CachedUfwEntry[]>([]);
  const [selectedUfw, setSelectedUfw] = useState<{ path: string; info: UfwImage } | null>(null);
  const [lastProbe, setLastProbe] = useState<UbootDeviceInfo | null>(null);
  const [ubootPresent, setUbootPresent] = useState(false);
  const [fwLogs, setFwLogs] = useState<string[]>([]);

  const transportRef = useRef<StudioTransport | null>(null);
  const mainScrollRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    mainScrollRef.current?.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior });
  }, [tab]);

  const showToast = useCallback((msg: string, err = false) => {
    setToast({ msg, err });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 4200);
    return () => clearTimeout(t);
  }, [toast]);

  const appendLog = useCallback((line: string) => {
    setFwLogs((prev) => [...prev.slice(-180), line]);
  }, []);

  const makeCallbacks = useCallback(
    (): TransportCallbacks => ({
      onState: (st, pkts) => {
        setLiveState(st);
        setPacketCount(pkts);
      },
      onDevices: (list, selId) => {
        setDevices(list);
        setSelectedDeviceId(selId);
      },
      onConnection: (isConn, err, meta) => {
        setConnected(isConn);
        if (meta?.devices) setDevices(meta.devices);
        if (meta?.selectedId !== undefined) setSelectedDeviceId(meta.selectedId ?? null);
        if (meta?.ubootPresent !== undefined) {
          setUbootPresent(meta.ubootPresent);
        }
        if (isConn) {
          setUbootPresent(false);
          if (meta?.device) setDevice(meta.device);
          if (meta?.firmware) setFirmware(meta.firmware);
          if (meta?.activeProfile) {
            setActiveProfile(meta.activeProfile);
            setEditingProfileNum(meta.activeProfile);
            transportRef.current
              ?.readProfile(meta.activeProfile)
              .then((gp) => {
                setProfile(gp);
                setProfileDirty(false);
              })
              .catch(() => {});
          }
          transportRef.current
            ?.readLight()
            .then((lp) => {
              setLight(lp);
              setLightDirty(false);
            })
            .catch(() => {});
        } else {
          setDevice(null);
          if (err) showToast(err, true);
        }
      },
      onProfileChanged: (num) => {
        if (num >= 1 && num <= 4) {
          setActiveProfile(num);
          setEditingProfileNum(num);
          transportRef.current?.readProfile(num).then((gp) => {
            setProfile(gp);
            setProfileDirty(false);
          }).catch(() => {});
        } else if (num === 32) {
          transportRef.current?.readLight().then((lp) => {
            setLight(lp);
            setLightDirty(false);
          }).catch(() => {});
        }
      },
      onFwLog: (line) => appendLog(line),
      onFwJob: (job) => {
        setBusy(job.busy);
        if (job.probe) {
          const pr = job.probe;
          setLastProbe(pr);
          setCachedUfws((curr) => {
            const exact = curr.find(
              (c) =>
                (c.info.flash_header_pid === pr.flash_product_id || c.info.product_id === pr.flash_product_id) &&
                c.info.chipkey === pr.chip_key,
            );
            if (exact) setSelectedUfw({ path: exact.path, info: exact.info });
            return curr;
          });
        }
        if (job.cached) {
          setCachedUfws(job.cached);
          setLastProbe((pr) => {
            const preferred =
              (pr &&
                job.cached?.find(
                  (c) =>
                    (c.info.flash_header_pid === pr.flash_product_id || c.info.product_id === pr.flash_product_id) &&
                    c.info.chipkey === pr.chip_key,
                )) ||
              job.cached?.find((c) => c.file_name.includes('ADC_DEVICE') && c.file_name.includes('_No_Key')) ||
              job.cached?.find((c) => c.file_name.includes('ADC_DEVICE')) ||
              job.cached?.[0];
            if (preferred) setSelectedUfw({ path: preferred.path, info: preferred.info });
            return pr;
          });
        }
        if (job.message && job.ok !== undefined) {
          showToast(job.message, !job.ok);
        }
      },
    }),
    [appendLog, showToast],
  );

  const connectBridge = useCallback(
    async (silent = false) => {
      setBusy(true);
      let bt: BridgeTransport | null = null;
      try {
        await transportRef.current?.disconnect();
        const url = resolveCandidateBridgeUrl();
        bt = new BridgeTransport(url, makeCallbacks());
        const res = await bt.connect();
        transportRef.current = bt;
        setTransportKind('bridge');
        setConnected(true);
        setUbootPresent(false);
        setDevice(res.device);
        setDevices(res.devices ?? []);
        setSelectedDeviceId(res.selectedId ?? res.device.id ?? null);
        setFirmware(res.firmware);
        setActiveProfile(res.activeProfile);
        setEditingProfileNum(res.activeProfile);
        setProfile(res.profile);
        setLight(res.light);
        setProfileDirty(false);
        setLightDirty(false);
        if (!silent) showToast(`Connected · ${res.device.description}`);
        bt.getCachedUfws?.()
          .then((list) => {
            setCachedUfws(list);
            const preferred =
              list.find((c) => c.file_name.includes('ADC_DEVICE') && c.file_name.includes('_No_Key')) ??
              list.find((c) => c.file_name.includes('ADC_DEVICE')) ??
              list[0];
            if (preferred) setSelectedUfw({ path: preferred.path, info: preferred.info });
          })
          .catch(() => {});
        return true;
      } catch (e) {
        if (bt) {
          await bt.disconnect().catch(() => {});
        }
        if (!silent) showToast(e instanceof Error ? e.message : String(e), true);
        return false;
      } finally {
        setBusy(false);
      }
    },
    [makeCallbacks, showToast],
  );

  const connectDemo = useCallback(async () => {
    await transportRef.current?.disconnect();
    const dt = new DemoTransport(makeCallbacks());
    const res = await dt.connect();
    transportRef.current = dt;
    setTransportKind('demo');
    setConnected(true);
    setDevice(res.device);
    setFirmware(res.firmware);
    setActiveProfile(res.activeProfile);
    setEditingProfileNum(res.activeProfile);
    setProfile(res.profile);
    setLight(res.light);
    setProfileDirty(false);
    setLightDirty(false);
  }, [makeCallbacks]);

  const connectWebHid = useCallback(async () => {
    setBusy(true);
    try {
      await transportRef.current?.disconnect();
      const wt = new WebHidTransport(makeCallbacks());
      const res = await wt.connect();
      transportRef.current = wt;
      setTransportKind('webhid');
      setConnected(true);
      setDevice(res.device);
      setFirmware(res.firmware);
      setActiveProfile(res.activeProfile);
      setEditingProfileNum(res.activeProfile);
      setProfile(res.profile);
      setLight(res.light);
      setProfileDirty(false);
      setLightDirty(false);
      showToast(`Connected via WebHID (${res.device.product})`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  }, [makeCallbacks, showToast]);

  // Auto-detect local Rust bridge on startup; fall back cleanly to Interactive Preview Mode.
  useEffect(() => {
    let mounted = true;
    (async () => {
      const bridgeUp = await probeBridgeHealth();
      if (!mounted) return;
      if (bridgeUp) {
        const ok = await connectBridge(true);
        if (!ok && mounted) {
          // Bridge is running, controller may be in BR23 UBOOT mode or unplugged right now.
          const url = resolveCandidateBridgeUrl();
          const bt = new BridgeTransport(url, makeCallbacks());
          bt.ensureWs();
          transportRef.current = bt;
          setTransportKind('bridge');
          setConnected(false);
          bt.getCachedUfws?.()
            .then((list) => {
              setCachedUfws(list);
              const preferred =
                list.find((c) => c.file_name.includes('ADC_DEVICE') && c.file_name.includes('_No_Key')) ??
                list.find((c) => c.file_name.includes('ADC_DEVICE')) ??
                list[0];
              if (preferred) setSelectedUfw({ path: preferred.path, info: preferred.info });
            })
            .catch(() => {});
          const st = await bt.getStatus().catch(() => null);
          if (mounted && st?.uboot_present) {
            setUbootPresent(true);
            showToast('Controller detected in bootloader mode.');
          } else {
            showToast('Connect a controller via USB, 2.4G dongle, or Bluetooth.');
          }
        }
      } else {
        await connectDemo();
      }
      // Best-effort CDN metadata check
      fetchLatestRelease(bridgeUp ? resolveCandidateBridgeUrl() : undefined)
        .then((rel) => mounted && setLatestRelease(rel))
        .catch(() => {});
    })();
    return () => {
      mounted = false;
      transportRef.current?.disconnect().catch(() => {});
    };
  }, [connectBridge, connectDemo, makeCallbacks, showToast]);

  const handleSwitchProfile = async (num: number) => {
    if (!transportRef.current) return;
    setBusy(true);
    try {
      const gp =
        num <= 4
          ? await transportRef.current.switchProfile(num)
          : await transportRef.current.readProfile(num);
      if (num <= 4) setActiveProfile(num);
      setEditingProfileNum(num);
      setProfile(gp);
      setProfileDirty(false);
      showToast(num === 5 ? 'Loaded Shift Layer' : `Switched to Profile ${num}`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSelectDevice = async (deviceId: string) => {
    if (!transportRef.current?.selectDevice || deviceId === selectedDeviceId) return;
    setBusy(true);
    try {
      const res = await transportRef.current.selectDevice(deviceId);
      setConnected(true);
      setSelectedDeviceId(res.selectedId ?? deviceId);
      setDevice(res.device);
      if (res.devices) setDevices(res.devices);
      setFirmware(res.firmware);
      setActiveProfile(res.activeProfile);
      setEditingProfileNum(res.activeProfile);
      setProfile(res.profile);
      setLight(res.light);
      setProfileDirty(false);
      setLightDirty(false);
      setPacketCount(0);
      showToast(`Switched to ${res.device.description}`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveProfile = async () => {
    if (!transportRef.current) return;
    setBusy(true);
    try {
      const changed = await transportRef.current.writeProfile(editingProfileNum, profile);
      setProfileDirty(false);
      showToast(
        changed
          ? `Saved ${editingProfileNum === 5 ? 'Shift Layer' : `Profile ${editingProfileNum}`}.`
          : 'Profile already up to date.',
      );
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveLight = async (play = true) => {
    if (!transportRef.current) return;
    setBusy(true);
    try {
      await transportRef.current.writeLight(light, play);
      setLightDirty(false);
      showToast('Applied lighting settings.');
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const requestResetProfile = (section: ProfileResetSection) => {
    const profLabel = editingProfileNum === 5 ? 'Shift Layer' : `Profile ${editingProfileNum}`;
    const sectionLabels: Record<ProfileResetSection, string> = {
      all: `${profLabel} (All Settings)`,
      general: `${profLabel} — General & Motors`,
      mapping: `${profLabel} — Button Bindings & Macros`,
      sticks: `${profLabel} — Analog Sticks`,
      triggers: `${profLabel} — Hall & Hair Triggers`,
      motion: `${profLabel} — Gyroscope & Motion`,
    };
    setResetConfirm({ kind: 'profile', section, label: sectionLabels[section] });
  };

  const requestResetLight = () => {
    const label =
      device?.capabilities?.profiles === false
        ? 'Lightbar Color'
        : 'RGB Lighting & Power Settings';
    setResetConfirm({ kind: 'light', label });
  };

  const executeReset = async () => {
    if (!transportRef.current || !resetConfirm) return;
    const req = resetConfirm;
    setResetConfirm(null);
    setBusy(true);
    try {
      if (req.kind === 'profile') {
        const next = await transportRef.current.resetProfile(editingProfileNum, req.section);
        setProfile(next);
        setProfileDirty(false);
        showToast(`Reset ${req.label} to factory defaults.`);
      } else {
        const next = await transportRef.current.resetLight();
        setLight(next);
        setLightDirty(false);
        showToast(`Reset ${req.label} to factory defaults.`);
      }
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const handleExportJson = async () => {
    if (!transportRef.current) return;
    setBusy(true);
    try {
      const backup = await transportRef.current.exportBackup();
      const blob = new Blob([JSON.stringify(backup, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `ucon-backup-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      showToast('Exported profiles and lighting backup.');
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e), true);
    } finally {
      setBusy(false);
    }
  };

  const handleImportJson = async (text: string) => {
    if (!transportRef.current) return;
    setBusy(true);
    try {
      const backup = JSON.parse(text) as FullBackup;
      await transportRef.current.restoreBackup(backup);
      const num = Math.max(1, Math.min(4, backup.active_profile || 1));
      const gp = await transportRef.current.readProfile(num);
      const lp = await transportRef.current.readLight();
      setActiveProfile(num);
      setEditingProfileNum(num);
      setProfile(gp);
      setLight(lp);
      setProfileDirty(false);
      setLightDirty(false);
      showToast('Restored all profiles and RGB lighting cleanly.');
    } catch (e) {
      showToast(`Restore failed: ${e instanceof Error ? e.message : String(e)}`, true);
    } finally {
      setBusy(false);
    }
  };

  const isNative =
    typeof window !== 'undefined' &&
    Boolean(window.__UCON_NATIVE_APP__ || window.__CYCLONE_NATIVE_APP__);
  const isProfileTab = tab === 'general' || tab === 'sticks' || tab === 'buttons' || tab === 'gyro';
  const canEditProfiles = device?.capabilities?.profiles !== false;
  const canRumble = device?.capabilities?.rumble !== false;
  const hasLighting = device?.capabilities?.lighting !== false;
  const backButtonsSupported = device?.capabilities?.back_buttons_telemetry !== false;
  const isGameSir =
    device?.vendor_name === 'GameSir' || device?.driver_id === 'gamesir.cyclone2';

  const connectionLabel = (() => {
    if (transportKind === 'demo') return 'Preview Mode';
    if (!connected) return ubootPresent ? 'Bootloader' : 'Disconnected';
    if (transportKind === 'webhid') {
      return device?.mode === 'dual_shock4' ? 'WebHID · DS4' : 'WebHID';
    }
    const busStr =
      device?.bus === 'bluetooth'
        ? 'Bluetooth'
        : device?.bus === 'dongle24_g'
          ? '2.4G'
          : 'USB';
    const modeStr =
      device?.mode === 'dual_shock4'
        ? 'DS4'
        : device?.mode === 'dual_sense'
          ? 'DualSense'
          : device?.mode === 'switch_pro'
            ? 'Switch'
            : device?.mode === 'direct_input'
              ? 'HID'
              : 'XInput';
    return `${busStr} · ${modeStr}`;
  })();

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#07090e] text-[#eef2f8]">
      {/* Left Studio Sidebar */}
      <aside className="flex w-[240px] shrink-0 flex-col border-r border-white/[0.07] bg-[#0a0d15]">
        {/* Brand Header */}
        <div className="flex items-center gap-3 border-b border-white/[0.07] px-5 py-4">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-teal-400/20 to-purple-500/20 ring-1 ring-teal-400/40">
            <Cpu className="h-5 w-5 text-teal-300" />
          </div>
          <div>
            <div className="font-display text-base font-bold tracking-wider text-white">ucon</div>
            <div className="font-mono-code text-[10px] text-slate-500">
              {isNative ? 'Universal Controller' : 'Web Studio'}
            </div>
          </div>
        </div>

        {/* Multi-Controller Switcher (shown whenever 1+ controllers are attached via bridge) */}
        {devices.length > 0 && (
          <div className="border-b border-white/[0.07] px-3 py-2.5">
            <div className="mb-1.5 flex items-center justify-between px-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-500">
              <span>Controllers</span>
              <span className="font-mono-code text-slate-400">{devices.length}</span>
            </div>
            <div className="max-h-36 space-y-1 overflow-y-auto">
              {devices.map((item, idx) => {
                const isSel = item.id === selectedDeviceId || item.selected;
                const busTag =
                  item.device.bus === 'bluetooth'
                    ? 'BT'
                    : item.device.bus === 'dongle24_g'
                      ? '2.4G'
                      : 'USB';
                return (
                  <button
                    key={item.id}
                    type="button"
                    disabled={busy}
                    onClick={() => handleSelectDevice(item.id)}
                    className={`flex w-full items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition ${
                      isSel
                        ? 'bg-white/[0.07] text-white ring-1 ring-teal-400/40'
                        : 'text-slate-400 hover:bg-white/[0.04] hover:text-slate-200'
                    }`}
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <span
                        className={`h-2 w-2 shrink-0 rounded-full ${
                          item.connected
                            ? isSel
                              ? 'bg-emerald-400 shadow-[0_0_8px_#34d399]'
                              : 'bg-emerald-400/60'
                            : 'bg-slate-600'
                        }`}
                      />
                      <div className="min-w-0">
                        <div className="truncate text-[11px] font-semibold">
                          {item.device.product || item.device.description}
                          {devices.length > 1 ? ` #${idx + 1}` : ''}
                        </div>
                        <div className="truncate font-mono-code text-[9px] text-slate-500">
                          {busTag} · {item.device.vendor_name || 'HID'}
                        </div>
                      </div>
                    </div>
                    {item.battery_level !== null && (
                      <span className="shrink-0 font-mono-code text-[10px] text-slate-400">
                        {item.battery_level}%
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {/* Navigation Links */}
        <nav className="flex-1 space-y-1 p-3">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
                className={`flex w-full items-center gap-3 rounded-xl px-3.5 py-2.5 text-left text-xs font-semibold transition ${
                  active
                    ? 'bg-teal-400/15 text-teal-200 ring-1 ring-teal-400/35 shadow-[0_0_20px_rgba(45,212,191,0.12)]'
                    : 'text-slate-400 hover:bg-white/[0.04] hover:text-slate-100'
                }`}
              >
                <Icon className={`h-4 w-4 ${active ? 'text-teal-300' : 'text-slate-500'}`} />
                {item.label}
              </button>
            );
          })}
        </nav>

        {/* Bottom Hardware Telemetry Dock */}
        <div className="space-y-2 border-t border-white/[0.07] p-3.5">
          <div className="studio-well rounded-2xl p-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="flex items-center gap-1.5 font-semibold text-slate-200">
                <span
                  className={`h-2 w-2 rounded-full ${
                    transportKind === 'demo'
                      ? 'bg-amber-400'
                      : connected
                        ? 'bg-emerald-400 shadow-[0_0_8px_#34d399]'
                        : 'bg-rose-400'
                  }`}
                />
                {connectionLabel}
              </span>
              {connected && (
                <span className="inline-flex items-center gap-1 font-mono-code text-[11px] text-emerald-300">
                  {liveState.charge_state === 1 ? (
                    <BatteryCharging className="h-3.5 w-3.5 text-amber-300" />
                  ) : (
                    <BatteryFull className="h-3.5 w-3.5" />
                  )}
                  {liveState.battery_level}%
                </span>
              )}
            </div>
            <div className="mt-1.5 flex items-center justify-between font-mono-code text-[10px] text-slate-500">
              <span>{firmware?.controller ? `FW v${firmware.controller}` : 'No device'}</span>
              <span>{packetCount.toLocaleString()} pkts</span>
            </div>
          </div>

          {!isNative && (
            <div className="grid grid-cols-2 gap-1.5 text-[11px]">
              <button
                type="button"
                disabled={busy}
                onClick={() => connectBridge(false)}
                className={`inline-flex items-center justify-center gap-1 rounded-xl border py-1.5 font-semibold transition ${
                  transportKind === 'bridge'
                    ? 'border-teal-400/40 bg-teal-400/15 text-teal-200'
                    : 'border-white/10 bg-white/[0.03] text-slate-400 hover:text-white'
                }`}
              >
                <Wifi className="h-3 w-3" />
                Bridge
              </button>
              <button
                type="button"
                disabled={busy || !isWebHidSupported()}
                onClick={connectWebHid}
                title={
                  isWebHidSupported()
                    ? 'Connect directly via WebHID (Windows / Linux Chrome)'
                    : 'WebHID requires Chrome or Edge'
                }
                className={`inline-flex items-center justify-center gap-1 rounded-xl border py-1.5 font-semibold transition disabled:opacity-35 ${
                  transportKind === 'webhid'
                    ? 'border-sky-400/40 bg-sky-400/15 text-sky-200'
                    : 'border-white/10 bg-white/[0.03] text-slate-400 hover:text-white'
                }`}
              >
                <Usb className="h-3 w-3" />
                WebHID
              </button>
            </div>
          )}
        </div>
      </aside>

      {/* Right Main Column */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* Top Action Bar */}
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-white/[0.07] bg-[#0a0d15]/80 px-6 backdrop-blur-md">
          <div className="flex items-center gap-3">
            {isProfileTab && canEditProfiles && (
              <>
                <div className="flex items-center gap-1 rounded-xl border border-white/[0.08] bg-black/40 p-0.5 text-xs">
                  {[1, 2, 3, 4, 5].map((n) => (
                    <button
                      key={n}
                      type="button"
                      disabled={busy}
                      onClick={() => handleSwitchProfile(n)}
                      className={`rounded-lg px-2.5 py-1 font-semibold transition ${
                        editingProfileNum === n
                          ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                          : 'text-slate-400 hover:text-white'
                      }`}
                    >
                      {n === 5 ? 'Shift' : `P${n}`}
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  disabled={busy || !connected}
                  onClick={() => requestResetProfile('all')}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-2.5 py-1 text-xs font-medium text-slate-300 hover:border-rose-400/40 hover:text-rose-200 disabled:opacity-40"
                >
                  <RotateCcw className="h-3 w-3" />
                  Reset {editingProfileNum === 5 ? 'Shift' : `P${editingProfileNum}`}
                </button>
              </>
            )}
            {isProfileTab && connected && !canEditProfiles && (
              <span className="rounded-full border border-sky-400/30 bg-sky-400/10 px-3 py-1 text-[11px] font-medium text-sky-200">
                {isGameSir
                  ? 'DS4 Live Mode · Hold View + Menu 2s for XInput (full profile editing)'
                  : 'Live Telemetry Mode · Onboard profile editing is not supported by this controller'}
              </span>
            )}
            {transportKind === 'demo' && (
              <span className="rounded-full border border-amber-400/30 bg-amber-400/10 px-3 py-1 text-[11px] font-medium text-amber-200">
                Preview Mode
              </span>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            {profileDirty && canEditProfiles && (
              <button
                type="button"
                disabled={busy || !connected}
                onClick={handleSaveProfile}
                className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-400 px-3.5 py-1.5 text-xs font-bold text-slate-950 shadow-[0_0_20px_rgba(52,211,153,0.3)] transition hover:bg-emerald-300 disabled:opacity-40"
              >
                <Save className="h-3.5 w-3.5" />
                Save {editingProfileNum === 5 ? 'Shift' : `Profile ${editingProfileNum}`}
              </button>
            )}
            {lightDirty && hasLighting && (
              <button
                type="button"
                disabled={busy || !connected}
                onClick={() => handleSaveLight(canEditProfiles)}
                className="inline-flex items-center gap-1.5 rounded-xl bg-teal-400 px-3.5 py-1.5 text-xs font-bold text-slate-950 shadow-[0_0_20px_rgba(45,212,191,0.3)] transition hover:bg-teal-300 disabled:opacity-40"
              >
                <Sparkles className="h-3.5 w-3.5" />
                Apply Lighting
              </button>
            )}
            <button
              type="button"
              disabled={busy}
              onClick={() => (transportKind === 'webhid' ? connectWebHid() : connectBridge(false))}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-semibold text-slate-300 hover:border-white/25 hover:text-white disabled:opacity-40"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${busy ? 'animate-spin' : ''}`} />
              Reconnect
            </button>
          </div>
        </header>

        {/* Scrollable Content Canvas */}
        <main ref={mainScrollRef} className="relative flex-1 overflow-y-auto px-6 py-5">
          <div className="mx-auto max-w-6xl pb-12">
            {tab === 'overview' && (
              <OverviewView
                device={device}
                firmware={firmware}
                state={liveState}
                activeProfile={activeProfile}
                profile={profile}
                light={light}
                testMode={testMode}
                latestRelease={latestRelease}
                onSwitchProfile={handleSwitchProfile}
                onVibrate={(l, r, ms) => {
                  transportRef.current?.vibrate(l, r, ms).catch((e) => showToast(String(e), true));
                }}
                onPlayLights={() => {
                  transportRef.current?.playLights().catch((e) => showToast(String(e), true));
                }}
                onToggleTestMode={(v) => {
                  setTestMode(v);
                  transportRef.current?.setTestMode(v).catch((e) => showToast(String(e), true));
                }}
                onNavigate={(t) => setTab(t as NavTab)}
              />
            )}

            {tab === 'general' && (
              <GeneralRumbleView
                profileNum={editingProfileNum}
                profile={profile}
                canEditProfiles={canEditProfiles}
                canRumble={canRumble}
                onChange={(next) => {
                  setProfile(next);
                  setProfileDirty(true);
                }}
                onResetSection={requestResetProfile}
                onVibrate={(l, r, ms) => {
                  transportRef.current?.vibrate(l, r, ms).catch((e) => showToast(String(e), true));
                }}
              />
            )}

            {tab === 'sticks' && (
              <SticksTriggersView
                profile={profile}
                state={liveState}
                canEditProfiles={canEditProfiles}
                onChange={(next) => {
                  setProfile(next);
                  setProfileDirty(true);
                }}
                onResetSection={requestResetProfile}
              />
            )}

            {tab === 'buttons' && (
              <ButtonsMacrosView
                profile={profile}
                state={liveState}
                activeProfile={activeProfile}
                canEditProfiles={canEditProfiles}
                backButtonsSupported={backButtonsSupported}
                onChange={(next) => {
                  setProfile(next);
                  setProfileDirty(true);
                }}
                onResetSection={requestResetProfile}
                onMacroRecord={async (target, st) => {
                  try {
                    await transportRef.current?.setMacroRecording(target, st);
                    showToast(`Macro recording ${target.toUpperCase()} → ${st}`);
                    if (st === 'stop') {
                      const reloaded = await transportRef.current?.readProfile(editingProfileNum);
                      if (reloaded) {
                        setProfile(reloaded);
                        setProfileDirty(false);
                      }
                    }
                  } catch (e) {
                    showToast(e instanceof Error ? e.message : String(e), true);
                  }
                }}
              />
            )}

            {tab === 'gyro' && (
              <GyroView
                profile={profile}
                state={liveState}
                canEditProfiles={canEditProfiles}
                onChange={(next) => {
                  setProfile(next);
                  setProfileDirty(true);
                }}
                onResetSection={requestResetProfile}
              />
            )}

            {tab === 'lighting' && (
              <LightingPowerView
                light={light}
                state={liveState}
                activeProfile={activeProfile}
                hasProfiles={canEditProfiles}
                hasLighting={hasLighting}
                backButtonsSupported={backButtonsSupported}
                onChange={(next, autoPlay, immediate) => {
                  setLight(next);
                  setLightDirty(!immediate);
                  if ((autoPlay || immediate) && connected) {
                    transportRef.current
                      ?.writeLight(next, Boolean(autoPlay))
                      .then(() => {
                        setLightDirty(false);
                      })
                      .catch((e) => showToast(e instanceof Error ? e.message : String(e), true));
                  }
                }}
                onResetLight={requestResetLight}
                onPlayLights={() => {
                  transportRef.current?.playLights().catch((e) => showToast(String(e), true));
                }}
                onPreviewFrame={(idx) => {
                  transportRef.current?.showLightFrame(idx).catch((e) => showToast(String(e), true));
                }}
              />
            )}

            {tab === 'shortcuts' && <ShortcutsView device={device} />}

            {tab === 'firmware' && (
              <FirmwareBackupView
                transportKind={transportKind}
                device={device}
                firmware={firmware}
                ubootPresent={ubootPresent}
                busy={busy}
                latestRelease={latestRelease}
                cachedUfws={cachedUfws}
                selectedUfw={selectedUfw}
                lastProbe={lastProbe}
                fwLogs={fwLogs}
                onSelectUfw={setSelectedUfw}
                onCheckCdn={async () => {
                  setBusy(true);
                  appendLog('Checking official GameSir CDN (latest.yml)...');
                  try {
                    const rel = await fetchLatestRelease(transportRef.current?.bridgeUrl);
                    setLatestRelease(rel);
                    appendLog(`Latest GameSir Connect: v${rel.version} (${rel.release_date})`);
                    showToast(`GameSir Connect v${rel.version} available on CDN.`);
                  } catch (e) {
                    const m = e instanceof Error ? e.message : String(e);
                    appendLog(`CDN check failed: ${m}`);
                    showToast(m, true);
                  } finally {
                    setBusy(false);
                  }
                }}
                onFetchLatestUfws={() => {
                  transportRef.current?.fetchLatestUfws?.().catch((e) => showToast(String(e), true));
                }}
                onUploadUfwToBridge={async (fileName, bytes) => {
                  const res = await transportRef.current?.uploadUfwToCache?.(fileName, bytes);
                  if (res) {
                    setSelectedUfw({ path: res.path, info: res.info });
                    setCachedUfws((prev) => [res, ...prev.filter((p) => p.file_name !== res.file_name)]);
                    showToast(`Loaded and verified ${res.file_name}`);
                  }
                }}
                onProbeUboot={(already) => {
                  transportRef.current?.probeUboot?.(already).catch((e) => showToast(String(e), true));
                }}
                onBackupFlash={(already) => {
                  transportRef.current?.backupFlash?.(already).catch((e) => showToast(String(e), true));
                }}
                onFlashUfw={(path, dryRun, already) => {
                  transportRef.current?.flashUfw?.(path, dryRun, already).catch((e) => showToast(String(e), true));
                }}
                onExportJsonBackup={handleExportJson}
                onImportJsonBackup={handleImportJson}
                onCalibration={(st) => {
                  transportRef.current
                    ?.setCalibration(st)
                    .then(() =>
                      showToast(
                        st === 1
                          ? 'Calibration started — rotate sticks 3× and pull LT/RT 3×, then click Finish.'
                          : 'Hardware calibration finished.',
                      ),
                    )
                    .catch((e) => showToast(String(e), true));
                }}
              />
            )}
          </div>
        </main>
      </div>

      {/* Reset Confirmation Modal */}
      {resetConfirm && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
          onClick={() => setResetConfirm(null)}
        >
          <div
            className="studio-card w-full max-w-sm space-y-4 rounded-3xl border-rose-400/30 p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2 text-white">
              <AlertTriangle className="h-5 w-5 text-amber-300" />
              <h3 className="font-display text-base font-bold">Reset to Defaults?</h3>
            </div>
            <p className="text-xs text-slate-300">
              Restore <strong className="text-white">{resetConfirm.label}</strong> to factory defaults and write directly to the controller.
            </p>
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setResetConfirm(null)}
                className="rounded-xl border border-white/10 bg-white/[0.05] px-4 py-2 text-xs font-semibold text-slate-300 hover:text-white"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={executeReset}
                className="inline-flex items-center gap-1.5 rounded-xl bg-rose-500 px-4 py-2 text-xs font-bold text-white hover:bg-rose-400"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Reset
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Floating Toast Notification */}
      {toast && (
        <div
          className={`fixed bottom-5 right-5 z-50 max-w-md rounded-2xl border px-4 py-3 text-xs font-medium shadow-2xl backdrop-blur-xl ${
            toast.err
              ? 'border-rose-400/40 bg-rose-950/90 text-rose-100'
              : 'border-teal-400/40 bg-[#0d1822]/95 text-teal-100'
          }`}
        >
          {toast.msg}
        </div>
      )}
    </div>
  );
}
