import { BookOpen, RotateCcw, Search, Sliders, Sparkles, Wifi, Wrench, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { DiscoveredDevice } from '../lib/types';

interface Props {
  device: DiscoveredDevice | null;
}

type ControllerGuideId = 'cyclone2' | 'ds4' | 'dualsense' | 'switch_8bitdo';
type CategoryId = 'all' | 'modes' | 'profiles' | 'controls' | 'lighting' | 'calibration';

interface ShortcutStep {
  keys: string[];
  hold?: string; // e.g. "2s", "3s", "5s", "2×", "While plugging USB"
}

interface ShortcutItem {
  id: string;
  category: Exclude<CategoryId, 'all'>;
  title: string;
  detail?: string;
  combo: ShortcutStep;
  ledDot?: { color: string; label: string };
}

interface LedLegendItem {
  color: string;
  glow: string;
  mode: string;
  platform: string;
}

interface ControllerGuide {
  id: ControllerGuideId;
  name: string;
  shortName: string;
  ledLegend?: LedLegendItem[];
  shortcuts: ShortcutItem[];
}

const CATEGORY_META: Record<
  Exclude<CategoryId, 'all'>,
  { label: string; icon: typeof Wifi; accent: string }
> = {
  modes: { label: 'Modes & Power', icon: Wifi, accent: 'text-teal-400' },
  profiles: { label: 'Profiles, Remap & Turbo', icon: Sliders, accent: 'text-sky-400' },
  controls: { label: 'Sticks, Triggers & Rumble', icon: RotateCcw, accent: 'text-purple-400' },
  lighting: { label: 'RGB & Battery', icon: Sparkles, accent: 'text-amber-400' },
  calibration: { label: 'Calibration & Reset', icon: Wrench, accent: 'text-rose-400' },
};

const GUIDES: ControllerGuide[] = [
  {
    id: 'cyclone2',
    name: 'GameSir Cyclone 2',
    shortName: 'Cyclone 2',
    ledLegend: [
      { color: '#22c55e', glow: 'rgba(34,197,94,0.45)', mode: 'XInput', platform: 'PC · 2.4G · ucon Full Config' },
      { color: '#38bdf8', glow: 'rgba(56,189,248,0.45)', mode: 'DS4', platform: 'macOS · iOS · Steam' },
      { color: '#ef4444', glow: 'rgba(239,68,68,0.45)', mode: 'Switch', platform: 'Nintendo Switch' },
      { color: '#eab308', glow: 'rgba(234,179,8,0.45)', mode: 'HID', platform: 'Android · BT Config' },
    ],
    shortcuts: [
      // Modes & Power
      {
        id: 'c2-check-mode',
        category: 'modes',
        title: 'Check Active Mode',
        detail: 'Home ring lights up in the current mode color.',
        combo: { keys: ['M'], hold: 'Hold' },
      },
      {
        id: 'c2-switch-wired',
        category: 'modes',
        title: 'Switch USB / 2.4G Mode',
        detail: 'Cycles XInput (Green), DS4 (Blue), and Switch (Red) live.',
        combo: { keys: ['View', 'Menu'], hold: '2s' },
      },
      {
        id: 'c2-boot-xinput',
        category: 'modes',
        title: 'Boot XInput / 2.4G Mode',
        detail: 'Connects to 2.4G receiver or PC XInput.',
        combo: { keys: ['Home', 'X'], hold: '2s' },
        ledDot: { color: '#22c55e', label: 'Green' },
      },
      {
        id: 'c2-boot-ds4',
        category: 'modes',
        title: 'Boot Bluetooth DS4 Mode',
        detail: 'For macOS, iOS, and PC DS4 (gyro + rumble).',
        combo: { keys: ['Home', 'B'], hold: '2s' },
        ledDot: { color: '#38bdf8', label: 'Blue' },
      },
      {
        id: 'c2-boot-switch',
        category: 'modes',
        title: 'Boot Nintendo Switch Mode',
        detail: 'Bluetooth pairing & native gyro for Switch.',
        combo: { keys: ['Home', 'Y'], hold: '2s' },
        ledDot: { color: '#ef4444', label: 'Red' },
      },
      {
        id: 'c2-boot-hid',
        category: 'modes',
        title: 'Boot Android HID Mode',
        detail: 'Standard Android HID + Bluetooth config channel.',
        combo: { keys: ['Home', 'A'], hold: '2s' },
        ledDot: { color: '#eab308', label: 'Yellow' },
      },
      {
        id: 'c2-pair',
        category: 'modes',
        title: 'Enter Pairing Mode',
        detail: 'Home ring flashes rapidly until paired.',
        combo: { keys: ['Home', 'Capture'], hold: '2s' },
      },
      {
        id: 'c2-power-off',
        category: 'modes',
        title: 'Power Off',
        combo: { keys: ['Home'], hold: '5s' },
      },
      {
        id: 'c2-bootloader',
        category: 'modes',
        title: 'Force Firmware Recovery (UBOOT)',
        detail: 'Hold while plugging in USB-C cable.',
        combo: { keys: ['Home', 'Menu'], hold: 'Plug USB' },
      },

      // Profiles, Remap & Turbo
      {
        id: 'c2-switch-profile',
        category: 'profiles',
        title: 'Switch Onboard Profile (P1–P4)',
        detail: 'Cycles saved onboard profiles live.',
        combo: { keys: ['M', 'RS ↑ / ↓'] },
      },
      {
        id: 'c2-swap-abxy',
        category: 'profiles',
        title: 'Swap ABXY Layout (Xbox ↔ Switch)',
        detail: 'Flips A↔B and X↔Y; saved across restarts.',
        combo: { keys: ['M', 'A'], hold: '2s' },
      },
      {
        id: 'c2-map-back',
        category: 'profiles',
        title: 'Quick-Map Back Paddle (L4 / R4)',
        detail: 'Hold until white flash → press button(s) → tap L4/R4 to save.',
        combo: { keys: ['M', 'L4 / R4'], hold: 'Hold' },
      },
      {
        id: 'c2-clear-back',
        category: 'profiles',
        title: 'Clear Back Paddle (L4 / R4)',
        detail: 'Hold until white flash → immediately tap L4/R4 again.',
        combo: { keys: ['M', 'L4 / R4'], hold: 'Hold → Tap' },
      },
      {
        id: 'c2-turbo-set',
        category: 'profiles',
        title: 'Set Turbo Speed',
        detail: 'Cycles Slow (8 Hz) → Med (12 Hz) → Fast (20 Hz) → Off. Works on A/B/X/Y/LB/RB/LT/RT.',
        combo: { keys: ['M', 'Button'] },
      },
      {
        id: 'c2-turbo-clear',
        category: 'profiles',
        title: 'Clear All Turbo',
        combo: { keys: ['M'], hold: '2×' },
      },

      // Sticks, Triggers & Rumble
      {
        id: 'c2-zero-dz',
        category: 'controls',
        title: 'Toggle 0% Stick Deadzone',
        detail: 'Per-stick toggle for Left (LS) or Right (RS); persists after reboot.',
        combo: { keys: ['M', 'LS / RS'], hold: '2s' },
      },
      {
        id: 'c2-hair-trigger',
        category: 'controls',
        title: 'Toggle Software Hair Trigger',
        detail: 'Instant digital pull on LT or RT (or use physical rear trigger locks).',
        combo: { keys: ['M', 'LT / RT'], hold: '2s' },
      },
      {
        id: 'c2-rumble',
        category: 'controls',
        title: 'Adjust Rumble Intensity',
        detail: 'Steps through 0% · 25% · 50% · 75% (default) · 100%.',
        combo: { keys: ['M', 'D-Pad ↑ / ↓'] },
      },

      // Lighting
      {
        id: 'c2-rgb-slot',
        category: 'lighting',
        title: 'Cycle RGB Lighting Slot (1–4)',
        detail: 'Switches between your 4 saved lighting animations.',
        combo: { keys: ['M', 'LS ← / →'] },
      },
      {
        id: 'c2-rgb-bright',
        category: 'lighting',
        title: 'Adjust RGB Brightness',
        combo: { keys: ['M', 'LS ↑ / ↓'] },
      },

      // Calibration & Reset
      {
        id: 'c2-cal-sticks',
        category: 'calibration',
        title: 'Calibrate Sticks & Triggers',
        detail: 'Wait for white flash → release & tap A → full-pull LT/RT 3× & spin sticks 3× → tap A.',
        combo: { keys: ['View', 'Menu', 'Home'], hold: '2s' },
      },
      {
        id: 'c2-cal-gyro',
        category: 'calibration',
        title: 'Calibrate Gyroscope',
        detail: 'Set flat on a desk; wait for rapid red/blue flash to turn solid.',
        combo: { keys: ['M', 'Capture'], hold: '3s' },
      },
      {
        id: 'c2-hard-reset',
        category: 'calibration',
        title: 'Hardware Force Reboot',
        detail: 'Press a pin into the rear Reset pinhole if frozen.',
        combo: { keys: ['Rear Reset Pin'], hold: '2s' },
      },
    ],
  },
  {
    id: 'ds4',
    name: 'Sony DualShock 4',
    shortName: 'DualShock 4',
    shortcuts: [
      {
        id: 'ds4-pair',
        category: 'modes',
        title: 'Bluetooth Pairing Mode',
        detail: 'Lightbar double-blinks white when discoverable.',
        combo: { keys: ['PS', 'Share'], hold: '3s' },
      },
      {
        id: 'ds4-power-off',
        category: 'modes',
        title: 'Power Off (Bluetooth)',
        combo: { keys: ['PS'], hold: '10s' },
      },
      {
        id: 'ds4-reset',
        category: 'calibration',
        title: 'Hardware Reset',
        detail: 'Pin in the rear pinhole next to the L2 screw.',
        combo: { keys: ['Rear Reset Pin'], hold: '5s' },
      },
    ],
  },
  {
    id: 'dualsense',
    name: 'Sony DualSense',
    shortName: 'DualSense',
    shortcuts: [
      {
        id: 'ds5-pair',
        category: 'modes',
        title: 'Bluetooth Pairing Mode',
        detail: 'Touchpad lightbar flashes blue in bursts.',
        combo: { keys: ['PS', 'Create'], hold: '3s' },
      },
      {
        id: 'ds5-power-off',
        category: 'modes',
        title: 'Power Off (Bluetooth)',
        combo: { keys: ['PS'], hold: '10s' },
      },
      {
        id: 'ds5-mute-mic',
        category: 'controls',
        title: 'Mute Built-in Microphone',
        detail: 'Orange LED turns solid.',
        combo: { keys: ['Mute'], hold: 'Tap' },
      },
      {
        id: 'ds5-mute-all',
        category: 'controls',
        title: 'Mute Mic & All Audio',
        detail: 'Orange LED flashes; tap again to unmute.',
        combo: { keys: ['Mute'], hold: '1s' },
      },
      {
        id: 'ds5-reset',
        category: 'calibration',
        title: 'Hardware Reset',
        detail: 'Pin in the rear pinhole next to the Sony logo.',
        combo: { keys: ['Rear Reset Pin'], hold: '5s' },
      },
    ],
  },
  {
    id: 'switch_8bitdo',
    name: 'Switch Pro / 8BitDo',
    shortName: 'Switch / 8BitDo',
    shortcuts: [
      {
        id: 'sw-pair',
        category: 'modes',
        title: 'Switch Pro Pairing Mode',
        detail: 'Top edge button beside USB-C port; player LEDs cycle.',
        combo: { keys: ['Sync'], hold: '3s' },
      },
      {
        id: '8b-xinput',
        category: 'modes',
        title: '8BitDo: Boot XInput Mode',
        detail: 'PC / Windows / macOS XInput mode.',
        combo: { keys: ['Start', 'X'], hold: '1s' },
      },
      {
        id: '8b-switch',
        category: 'modes',
        title: '8BitDo: Boot Switch Mode',
        combo: { keys: ['Start', 'Y'], hold: '1s' },
      },
      {
        id: '8b-dinput',
        category: 'modes',
        title: '8BitDo: Boot DirectInput / Android',
        combo: { keys: ['Start', 'B'], hold: '1s' },
      },
      {
        id: '8b-macos',
        category: 'modes',
        title: '8BitDo: Boot Apple / macOS Mode',
        combo: { keys: ['Start', 'A'], hold: '1s' },
      },
      {
        id: '8b-power-off',
        category: 'modes',
        title: '8BitDo: Power Off',
        combo: { keys: ['Start'], hold: '3s' },
      },
      {
        id: '8b-force-off',
        category: 'calibration',
        title: '8BitDo: Force Shutdown',
        combo: { keys: ['Start'], hold: '8s' },
      },
    ],
  },
];

function detectGuideId(device: DiscoveredDevice | null): ControllerGuideId {
  if (!device) return 'cyclone2';
  const id = (device.driver_id || '').toLowerCase();
  const vendor = (device.vendor_name || '').toLowerCase();
  if (id.includes('cyclone') || vendor.includes('gamesir')) return 'cyclone2';
  if (id.includes('dualsense') || device.mode === 'dual_sense') return 'dualsense';
  if (id.includes('ds4') || (device.mode === 'dual_shock4' && vendor.includes('sony'))) return 'ds4';
  if (device.mode === 'switch_pro' || vendor.includes('nintendo') || vendor.includes('8bitdo')) {
    return 'switch_8bitdo';
  }
  return 'cyclone2';
}

function isModifierKey(label: string): boolean {
  return label === 'M' || label === 'Home' || label === 'PS' || label === 'Start';
}

export function ShortcutsView({ device }: Props) {
  const detectedGuide = detectGuideId(device);
  const [selectedGuideId, setSelectedGuideId] = useState<ControllerGuideId>(detectedGuide);
  const [category, setCategory] = useState<CategoryId>('all');
  const [query, setQuery] = useState('');

  useEffect(() => {
    setSelectedGuideId(detectedGuide);
    setCategory('all');
  }, [detectedGuide]);

  const guide = useMemo(
    () => GUIDES.find((g) => g.id === selectedGuideId) ?? GUIDES[0],
    [selectedGuideId],
  );

  const availableCategories = useMemo(() => {
    const present = new Set(guide.shortcuts.map((s) => s.category));
    return (Object.keys(CATEGORY_META) as Exclude<CategoryId, 'all'>[]).filter((c) => present.has(c));
  }, [guide]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return guide.shortcuts.filter((item) => {
      if (category !== 'all' && item.category !== category) return false;
      if (!q) return true;
      return (
        item.title.toLowerCase().includes(q) ||
        (item.detail?.toLowerCase().includes(q) ?? false) ||
        item.combo.keys.some((k) => k.toLowerCase().includes(q)) ||
        CATEGORY_META[item.category].label.toLowerCase().includes(q)
      );
    });
  }, [guide, category, query]);

  const grouped = useMemo(() => {
    const order = availableCategories.filter((cat) => filtered.some((s) => s.category === cat));
    return order.map((cat) => ({
      cat,
      meta: CATEGORY_META[cat],
      items: filtered.filter((s) => s.category === cat),
    }));
  }, [availableCategories, filtered]);

  return (
    <div className="space-y-5">
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <h2 className="font-display text-xl font-bold text-white">Hardware Shortcuts</h2>
          <span className="rounded-full border border-white/10 bg-white/[0.04] px-2.5 py-0.5 font-mono-code text-[11px] text-slate-400">
            {guide.shortcuts.length} combos
          </span>
        </div>

        {/* Controller Guide Switcher */}
        <div className="flex flex-wrap items-center gap-1 rounded-2xl border border-white/[0.08] bg-black/40 p-1">
          {GUIDES.map((g) => {
            const active = g.id === selectedGuideId;
            const isConnectedMatch = Boolean(device) && g.id === detectedGuide;
            return (
              <button
                key={g.id}
                type="button"
                onClick={() => {
                  setSelectedGuideId(g.id);
                  setCategory('all');
                }}
                className={`inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
                  active
                    ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                    : 'text-slate-400 hover:text-white'
                }`}
              >
                {isConnectedMatch && (
                  <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_6px_#34d399]" />
                )}
                {g.shortName}
              </button>
            );
          })}
        </div>
      </div>

      {/* Mode LED Color Reference (Cyclone 2) */}
      {guide.ledLegend && (
        <div className="studio-card rounded-3xl p-4">
          <div className="mb-2.5 flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            <span>Home Ring Mode Colors</span>
            <span className="font-mono-code text-[10px] font-normal normal-case text-slate-500">
              Hold M to check active mode
            </span>
          </div>
          <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
            {guide.ledLegend.map((item) => (
              <div
                key={item.mode}
                className="studio-well flex items-center gap-3 rounded-2xl px-3.5 py-2.5"
              >
                <span
                  className="h-3 w-3 shrink-0 rounded-full"
                  style={{ backgroundColor: item.color, boxShadow: `0 0 10px ${item.glow}` }}
                />
                <div className="min-w-0">
                  <div className="text-xs font-bold text-white">{item.mode}</div>
                  <div className="truncate text-[11px] text-slate-400">{item.platform}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Search & Category Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={() => setCategory('all')}
            className={`rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
              category === 'all'
                ? 'bg-white/10 text-white ring-1 ring-white/20'
                : 'border border-white/[0.07] bg-white/[0.02] text-slate-400 hover:text-white'
            }`}
          >
            All
          </button>
          {availableCategories.map((cat) => {
            const meta = CATEGORY_META[cat];
            const active = category === cat;
            return (
              <button
                key={cat}
                type="button"
                onClick={() => setCategory(cat)}
                className={`rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
                  active
                    ? 'bg-teal-400/15 text-teal-200 ring-1 ring-teal-400/35'
                    : 'border border-white/[0.07] bg-white/[0.02] text-slate-400 hover:text-white'
                }`}
              >
                {meta.label}
              </button>
            );
          })}
        </div>

        <div className="relative w-full sm:w-64">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter shortcuts..."
            className="w-full rounded-xl border border-white/10 bg-black/40 py-1.5 pl-8 pr-8 text-xs text-white placeholder-slate-500 outline-none focus:border-teal-400/60"
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery('')}
              aria-label="Clear search"
              className="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-500 hover:text-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Grouped Shortcut Cards */}
      {grouped.length === 0 ? (
        <div className="studio-card flex flex-col items-center justify-center gap-2 rounded-3xl py-12 text-center">
          <BookOpen className="h-6 w-6 text-slate-600" />
          <div className="text-sm font-semibold text-slate-300">No shortcuts match "{query}"</div>
        </div>
      ) : (
        <div className="grid gap-5 lg:grid-cols-2">
          {grouped.map(({ cat, meta, items }) => {
            const Icon = meta.icon;
            return (
              <section key={cat} className="studio-card flex flex-col rounded-3xl p-5">
                <div className="mb-3.5 flex items-center justify-between">
                  <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-300">
                    <Icon className={`h-3.5 w-3.5 ${meta.accent}`} />
                    {meta.label}
                  </div>
                  <span className="font-mono-code text-[10px] text-slate-500">{items.length}</span>
                </div>

                <div className="space-y-2">
                  {items.map((item) => (
                    <div
                      key={item.id}
                      className="studio-well flex flex-col justify-between gap-2.5 rounded-2xl px-3.5 py-3 sm:flex-row sm:items-center"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          {item.ledDot && (
                            <span
                              title={item.ledDot.label}
                              className="h-2 w-2 shrink-0 rounded-full"
                              style={{
                                backgroundColor: item.ledDot.color,
                                boxShadow: `0 0 8px ${item.ledDot.color}`,
                              }}
                            />
                          )}
                          <span className="text-xs font-semibold text-white">{item.title}</span>
                        </div>
                        {item.detail && (
                          <div className="mt-0.5 text-[11px] leading-snug text-slate-400">
                            {item.detail}
                          </div>
                        )}
                      </div>

                      <div className="flex shrink-0 flex-wrap items-center gap-1">
                        {item.combo.keys.map((key, i) => (
                          <span key={`${item.id}-${key}-${i}`} className="inline-flex items-center gap-1">
                            {i > 0 && <span className="text-[10px] font-bold text-slate-600">+</span>}
                            <kbd
                              className={`inline-flex items-center rounded-lg border px-2 py-0.5 font-mono-code text-[11px] font-semibold shadow-[inset_0_-1px_0_rgba(0,0,0,0.5)] ${
                                isModifierKey(key)
                                  ? 'border-teal-400/40 bg-teal-400/15 text-teal-200'
                                  : 'border-white/15 bg-white/[0.07] text-slate-100'
                              }`}
                            >
                              {key}
                            </kbd>
                          </span>
                        ))}
                        {item.combo.hold && (
                          <span className="ml-1 rounded-md border border-white/10 bg-black/50 px-1.5 py-0.5 font-mono-code text-[10px] text-slate-400">
                            {item.combo.hold}
                          </span>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
