import { Circle, Plus, RotateCcw, Square, Trash2, XCircle } from 'lucide-react';
import { useState } from 'react';
import { CycloneSvg } from '../components/CycloneSvg';
import { KeyPicker } from '../components/KeyPicker';
import { MACRO_STEP_COUNT } from '../lib/codecs';
import { keyName } from '../lib/keycodes';
import {
  type Cyclone2State,
  type GameProfile,
  type KeyMapping,
  MAPPED_BUTTON_NAMES,
  type ProfileResetSection,
} from '../lib/types';

interface Props {
  profile: GameProfile;
  state: Cyclone2State;
  activeProfile: number;
  canEditProfiles: boolean;
  backButtonsSupported: boolean;
  onChange: (next: GameProfile) => void;
  onResetSection: (section: ProfileResetSection) => void;
  onMacroRecord: (target: 'l4' | 'r4', state: 'start' | 'stop' | 'cancel') => void;
}

const ALL_SELECTABLE = [...MAPPED_BUTTON_NAMES, 'L4', 'R4'] as const;

export function ButtonsMacrosView({
  profile,
  state,
  activeProfile,
  canEditProfiles,
  backButtonsSupported,
  onChange,
  onResetSection,
  onMacroRecord,
}: Props) {
  const [selected, setSelected] = useState<string>('L4');
  const [macroTab, setMacroTab] = useState<'l4' | 'r4'>('l4');

  const getMapping = (name: string): KeyMapping => {
    if (name === 'L4') return profile.l4.mapping;
    if (name === 'R4') return profile.r4.mapping;
    const idx = MAPPED_BUTTON_NAMES.indexOf(name as (typeof MAPPED_BUTTON_NAMES)[number]);
    return idx >= 0 ? profile.buttons[idx] : profile.l4.mapping;
  };

  const setMapping = (name: string, km: KeyMapping) => {
    if (name === 'L4') {
      const macro_cfg = km.map_enabled ? { ...profile.l4.macro_cfg, enabled: false } : profile.l4.macro_cfg;
      onChange({ ...profile, l4: { mapping: km, macro_cfg } });
      return;
    }
    if (name === 'R4') {
      const macro_cfg = km.map_enabled ? { ...profile.r4.macro_cfg, enabled: false } : profile.r4.macro_cfg;
      onChange({ ...profile, r4: { mapping: km, macro_cfg } });
      return;
    }
    const idx = MAPPED_BUTTON_NAMES.indexOf(name as (typeof MAPPED_BUTTON_NAMES)[number]);
    if (idx >= 0) {
      const buttons = profile.buttons.map((b, i) => (i === idx ? km : b));
      onChange({ ...profile, buttons });
    }
  };

  const km = getMapping(selected);
  const back = macroTab === 'l4' ? profile.l4 : profile.r4;
  const macro = back.macro_cfg;
  const updateMacro = (next: typeof macro) => {
    const clearMap = (m: KeyMapping): KeyMapping =>
      next.enabled ? { ...m, map_enabled: false, map_to: [0, 0, 0] } : m;
    if (macroTab === 'l4') {
      onChange({ ...profile, l4: { mapping: clearMap(profile.l4.mapping), macro_cfg: next } });
    } else {
      onChange({ ...profile, r4: { mapping: clearMap(profile.r4.mapping), macro_cfg: next } });
    }
  };

  const totalMacroMs = macro.steps.reduce((acc, s, i) => acc + s.hold_ms + (i + 1 < macro.steps.length ? s.delay_ms : 0), 0);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-display text-xl font-bold text-white">Buttons &amp; Macros</h2>
        {canEditProfiles && (
          <button
            type="button"
            onClick={() => onResetSection('mapping')}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset All Bindings
          </button>
        )}
      </div>

      {/* Top Interactive Remapper */}
      <div className="grid gap-5 lg:grid-cols-12">
        <div className="studio-card flex flex-col items-center justify-center rounded-3xl p-4 lg:col-span-7">
          <CycloneSvg
            state={state}
            activeProfile={activeProfile}
            selectedButton={selected}
            backButtonsSupported={backButtonsSupported}
            interactive
            onSelectButton={(name) => {
              if (ALL_SELECTABLE.includes(name as (typeof ALL_SELECTABLE)[number])) {
                setSelected(name);
                if (name === 'L4') setMacroTab('l4');
                if (name === 'R4') setMacroTab('r4');
              }
            }}
            className="w-full max-w-[490px]"
          />
          <div className="mt-2 flex flex-wrap justify-center gap-1.5">
            {ALL_SELECTABLE.map((name) => {
              const m = getMapping(name);
              const customized = m.map_enabled || m.turbo_enabled || m.toggle;
              const isSel = selected === name;
              return (
                <button
                  key={name}
                  type="button"
                  onClick={() => setSelected(name)}
                  className={`rounded-lg border px-2 py-1 font-mono-code text-[11px] transition ${
                    isSel
                      ? 'border-sky-400 bg-sky-400/20 font-semibold text-sky-100'
                      : customized
                        ? 'border-teal-400/40 bg-teal-400/10 text-teal-200'
                        : 'border-white/[0.06] bg-white/[0.03] text-slate-400 hover:text-white'
                  }`}
                >
                  {name}
                </button>
              );
            })}
          </div>
        </div>

        {/* Focused Binding Inspector */}
        <fieldset
          disabled={!canEditProfiles}
          className={`studio-card flex flex-col justify-between rounded-3xl p-5 lg:col-span-5 ${!canEditProfiles ? 'opacity-50' : ''}`}
        >
          <div className="space-y-5">
            <div className="flex items-center justify-between border-b border-white/[0.07] pb-3">
              <div>
                <div className="text-[11px] uppercase tracking-wider text-slate-500">Selected Input</div>
                <div className="font-display text-2xl font-bold text-teal-300">{selected}</div>
              </div>
              <button
                type="button"
                onClick={() =>
                  setMapping(selected, {
                    turbo_enabled: false,
                    turbo_speed: 0,
                    map_enabled: false,
                    map_to: [0, 0, 0],
                    toggle: false,
                  })
                }
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs text-slate-300 hover:border-white/25 hover:text-white"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Reset
              </button>
            </div>

            {/* Key Remapping (up to 3 simultaneous) */}
            <div className="space-y-3">
              <label className="flex cursor-pointer items-center gap-2 text-xs font-semibold text-white">
                <input
                  type="checkbox"
                  checked={km.map_enabled}
                  onChange={(e) => setMapping(selected, { ...km, map_enabled: e.target.checked })}
                  className="h-4 w-4 accent-teal-400"
                />
                Enable Key Remap (up to 3 simultaneous keys)
              </label>
              <div className="grid grid-cols-3 gap-2">
                {[0, 1, 2].map((slot) => (
                  <div key={slot} className="space-y-1">
                    <div className="text-[10px] uppercase text-slate-500">Key {slot + 1}</div>
                    <KeyPicker
                      compact
                      disabled={!km.map_enabled}
                      value={km.map_to[slot]}
                      onChange={(code) => {
                        const next: [number, number, number] = [...km.map_to] as [number, number, number];
                        next[slot] = code;
                        setMapping(selected, { ...km, map_to: next });
                      }}
                    />
                  </div>
                ))}
              </div>
            </div>

            {/* Turbo */}
            <div className="studio-well space-y-3 rounded-2xl p-4">
              <label className="flex cursor-pointer items-center justify-between text-xs font-semibold text-white">
                <span className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={km.turbo_enabled}
                    onChange={(e) =>
                      setMapping(selected, {
                        ...km,
                        turbo_enabled: e.target.checked,
                        turbo_speed: km.turbo_speed || 12,
                      })
                    }
                    className="h-4 w-4 accent-teal-400"
                  />
                  Rapid Fire (Turbo)
                </span>
                <span className="font-mono-code text-teal-300">{km.turbo_speed} Hz</span>
              </label>
              {km.turbo_enabled && (
                <input
                  type="range"
                  min={1}
                  max={30}
                  value={km.turbo_speed || 12}
                  onChange={(e) => setMapping(selected, { ...km, turbo_speed: Number(e.target.value) })}
                  className="studio-slider w-full"
                />
              )}
            </div>

            {/* Toggle Hold */}
            <label className="studio-well flex cursor-pointer items-center justify-between rounded-2xl p-4 text-xs font-semibold text-white">
              <span>Latch / Toggle Hold</span>
              <input
                type="checkbox"
                checked={km.toggle}
                onChange={(e) => setMapping(selected, { ...km, toggle: e.target.checked })}
                className="h-4 w-4 accent-teal-400"
              />
            </label>
          </div>

          {/* Active Remaps Summary */}
          <div className="mt-5 border-t border-white/[0.07] pt-3">
            <div className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-500">
              Active Custom Bindings
            </div>
            <div className="flex flex-wrap gap-1.5">
              {ALL_SELECTABLE.filter((n) => {
                const m = getMapping(n);
                return m.map_enabled || m.turbo_enabled || m.toggle;
              }).map((n) => {
                const m = getMapping(n);
                const targets = m.map_to.filter((c) => c !== 0).map(keyName).join('+');
                return (
                  <span
                    key={n}
                    className="rounded-md bg-teal-400/10 px-2 py-0.5 font-mono-code text-[10px] text-teal-200 ring-1 ring-teal-400/25"
                  >
                    {n}→{targets || 'Same'}
                    {m.turbo_enabled ? ` ${m.turbo_speed}Hz` : ''}
                    {m.toggle ? ' TGL' : ''}
                  </span>
                );
              })}
              {ALL_SELECTABLE.every((n) => {
                const m = getMapping(n);
                return !m.map_enabled && !m.turbo_enabled && !m.toggle;
              }) && <span className="text-xs text-slate-500">All buttons using factory defaults.</span>}
            </div>
          </div>
        </fieldset>
      </div>

      {/* Back Paddle 30-Step Macro Studio */}
      <fieldset
        disabled={!canEditProfiles}
        className={`studio-card space-y-4 rounded-3xl p-5 ${!canEditProfiles ? 'opacity-50' : ''}`}
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <h3 className="font-display text-base font-semibold text-white">
              Back Paddle Macro Timeline
            </h3>
            <div className="flex rounded-xl border border-white/[0.08] bg-black/40 p-0.5 text-xs">
              <button
                type="button"
                onClick={() => setMacroTab('l4')}
                className={`rounded-lg px-3 py-1 font-semibold transition ${
                  macroTab === 'l4' ? 'bg-teal-400 text-slate-950' : 'text-slate-400 hover:text-white'
                }`}
              >
                L4 Macro
              </button>
              <button
                type="button"
                onClick={() => setMacroTab('r4')}
                className={`rounded-lg px-3 py-1 font-semibold transition ${
                  macroTab === 'r4' ? 'bg-teal-400 text-slate-950' : 'text-slate-400 hover:text-white'
                }`}
              >
                R4 Macro
              </button>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => onMacroRecord(macroTab, 'start')}
              className="inline-flex items-center gap-1.5 rounded-xl border border-rose-400/35 bg-rose-500/15 px-3 py-1.5 text-xs font-medium text-rose-200 hover:bg-rose-500/25"
            >
              <Circle className="h-3 w-3 fill-rose-400 text-rose-400" />
              Record on Pad
            </button>
            <button
              type="button"
              onClick={() => onMacroRecord(macroTab, 'stop')}
              className="inline-flex items-center gap-1.5 rounded-xl border border-emerald-400/35 bg-emerald-500/15 px-3 py-1.5 text-xs font-medium text-emerald-200 hover:bg-emerald-500/25"
            >
              <Square className="h-3 w-3 fill-emerald-300 text-emerald-300" />
              Save Recording
            </button>
            <button
              type="button"
              onClick={() => onMacroRecord(macroTab, 'cancel')}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:text-white"
            >
              <XCircle className="h-3.5 w-3.5" />
              Cancel
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-4 text-xs">
          <label className="flex cursor-pointer items-center gap-2 font-medium text-white">
            <input
              type="checkbox"
              checked={macro.enabled}
              onChange={(e) => updateMacro({ ...macro, enabled: e.target.checked })}
              className="h-4 w-4 accent-teal-400"
            />
            Enable Macro
          </label>
          <label className="flex cursor-pointer items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={macro.hold_to_trigger}
              onChange={(e) => updateMacro({ ...macro, hold_to_trigger: e.target.checked })}
              className="h-4 w-4 accent-teal-400"
            />
            Play While Held
          </label>
          <label className="flex cursor-pointer items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={macro.loop_enabled}
              onChange={(e) => updateMacro({ ...macro, loop_enabled: e.target.checked })}
              className="h-4 w-4 accent-teal-400"
            />
            Loop
          </label>
          {macro.loop_enabled && (
            <div className="flex items-center gap-2">
              <span className="text-slate-400">Loop Delay</span>
              <input
                type="number"
                min={0}
                max={60000}
                value={macro.loop_ms}
                onChange={(e) => updateMacro({ ...macro, loop_ms: Math.max(0, Number(e.target.value) || 0) })}
                className="w-20 rounded-lg border border-white/10 bg-black/40 px-2 py-1 font-mono-code text-white"
              />
              <span className="text-slate-500">ms</span>
            </div>
          )}
          <div className="ml-auto flex items-center gap-2">
            <span className="font-mono-code text-[11px] text-slate-500">
              {macro.steps.length}/{MACRO_STEP_COUNT} steps • {totalMacroMs} ms total
            </span>
            {macro.steps.length > 0 && (
              <button
                type="button"
                onClick={() => updateMacro({ ...macro, enabled: false, steps: [] })}
                className="inline-flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-2.5 py-1.5 text-slate-300 hover:border-rose-400/40 hover:text-rose-200"
              >
                <Trash2 className="h-3 w-3" />
                Clear
              </button>
            )}
            <button
              type="button"
              disabled={macro.steps.length >= MACRO_STEP_COUNT}
              onClick={() =>
                updateMacro({
                  ...macro,
                  enabled: true,
                  steps: [...macro.steps, { key: 9, hold_ms: 50, delay_ms: 60 }],
                })
              }
              className="inline-flex items-center gap-1 rounded-xl bg-teal-400/20 px-3 py-1.5 font-semibold text-teal-200 ring-1 ring-teal-400/35 hover:bg-teal-400/30 disabled:opacity-40"
            >
              <Plus className="h-3.5 w-3.5" />
              Add Step
            </button>
          </div>
        </div>

        {/* Visual Horizontal Timeline Strip */}
        {macro.steps.length > 0 && (
          <div className="studio-well flex items-center gap-1 overflow-x-auto rounded-2xl p-3">
            {macro.steps.map((s, idx) => (
              <div key={idx} className="flex shrink-0 items-center gap-1">
                <div className="rounded-lg border border-teal-400/35 bg-teal-400/15 px-2.5 py-1.5 text-center">
                  <div className="font-mono-code text-[11px] font-semibold text-teal-100">
                    {keyName(s.key)}
                  </div>
                  <div className="font-mono-code text-[9px] text-teal-300/75">{s.hold_ms}ms</div>
                </div>
                {idx + 1 < macro.steps.length && (
                  <div className="font-mono-code text-[10px] text-slate-500">+{s.delay_ms}ms→</div>
                )}
              </div>
            ))}
          </div>
        )}

        {/* Step Rows Editor */}
        {macro.steps.length === 0 ? (
          <div className="studio-well rounded-2xl p-6 text-center text-xs text-slate-500">
            No macro steps yet. Click <strong className="text-slate-300">Add Step</strong> or{' '}
            <strong className="text-rose-300">Record on Pad</strong> to capture combos directly from your Cyclone 2.
          </div>
        ) : (
          <div className="max-h-60 space-y-1.5 overflow-y-auto pr-1">
            {macro.steps.map((step, i) => (
              <div
                key={i}
                className="studio-well flex flex-wrap items-center gap-3 rounded-xl px-3 py-2 text-xs"
              >
                <span className="w-6 font-mono-code text-slate-500">#{i + 1}</span>
                <KeyPicker
                  compact
                  value={step.key}
                  onChange={(key) => {
                    const steps = macro.steps.map((s, idx) => (idx === i ? { ...s, key } : s));
                    updateMacro({ ...macro, steps });
                  }}
                />
                <label className="flex items-center gap-1.5 text-slate-400">
                  Hold
                  <input
                    type="number"
                    min={0}
                    max={60000}
                    value={step.hold_ms}
                    onChange={(e) => {
                      const hold_ms = Math.max(0, Number(e.target.value) || 0);
                      const steps = macro.steps.map((s, idx) => (idx === i ? { ...s, hold_ms } : s));
                      updateMacro({ ...macro, steps });
                    }}
                    className="w-20 rounded-lg border border-white/10 bg-black/50 px-2 py-1 font-mono-code text-white"
                  />
                  ms
                </label>
                {i + 1 < macro.steps.length && (
                  <label className="flex items-center gap-1.5 text-slate-400">
                    Next Delay
                    <input
                      type="number"
                      min={0}
                      max={60000}
                      value={step.delay_ms}
                      onChange={(e) => {
                        const delay_ms = Math.max(0, Number(e.target.value) || 0);
                        const steps = macro.steps.map((s, idx) => (idx === i ? { ...s, delay_ms } : s));
                        updateMacro({ ...macro, steps });
                      }}
                      className="w-20 rounded-lg border border-white/10 bg-black/50 px-2 py-1 font-mono-code text-white"
                    />
                    ms
                  </label>
                )}
                <button
                  type="button"
                  onClick={() => updateMacro({ ...macro, steps: macro.steps.filter((_, idx) => idx !== i) })}
                  className="ml-auto rounded-lg p-1.5 text-slate-500 hover:bg-rose-500/15 hover:text-rose-300"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
          </div>
        )}
      </fieldset>
    </div>
  );
}
