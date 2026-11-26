import { RotateCcw } from 'lucide-react';
import { useState } from 'react';
import { CurveCanvas } from '../components/CurveCanvas';
import { KeyPicker } from '../components/KeyPicker';
import { StickRadar } from '../components/StickRadar';
import type {
  Cyclone2State,
  Deadzone,
  GameProfile,
  ProfileResetSection,
  StickConfig,
  TriggerConfig,
} from '../lib/types';

interface Props {
  profile: GameProfile;
  state: Cyclone2State;
  canEditProfiles: boolean;
  onChange: (next: GameProfile) => void;
  onResetSection: (section: ProfileResetSection) => void;
}

export function SticksTriggersView({
  profile,
  state,
  canEditProfiles,
  onChange,
  onResetSection,
}: Props) {
  const [sub, setSub] = useState<'sticks' | 'triggers'>('sticks');

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-display text-xl font-bold text-white">Sticks &amp; Triggers</h2>
        <div className="flex flex-wrap items-center gap-2">
          {canEditProfiles && (
            <button
              type="button"
              onClick={() => onResetSection(sub === 'sticks' ? 'sticks' : 'triggers')}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reset {sub === 'sticks' ? 'Sticks' : 'Triggers'}
            </button>
          )}
          <div className="flex rounded-2xl border border-white/[0.08] bg-black/40 p-1">
            <button
              type="button"
              onClick={() => setSub('sticks')}
              className={`rounded-xl px-4 py-1.5 text-xs font-semibold transition ${
                sub === 'sticks' ? 'bg-teal-400 text-slate-950' : 'text-slate-400 hover:text-white'
              }`}
            >
              Analog Sticks
            </button>
            <button
              type="button"
              onClick={() => setSub('triggers')}
              className={`rounded-xl px-4 py-1.5 text-xs font-semibold transition ${
                sub === 'triggers' ? 'bg-sky-400 text-slate-950' : 'text-slate-400 hover:text-white'
              }`}
            >
              Hall / Hair Triggers
            </button>
          </div>
        </div>
      </div>

      {sub === 'sticks' ? (
        <div className="grid gap-5 xl:grid-cols-2">
          <StickPanel
            title="Left Analog Stick"
            accent="#2dd4bf"
            stick={profile.left_stick}
            canEditProfiles={canEditProfiles}
            mx={state.mapped.left_stick.x}
            my={state.mapped.left_stick.y}
            px={state.physical.left_stick.x}
            py={state.physical.left_stick.y}
            onChange={(left_stick) => onChange({ ...profile, left_stick })}
          />
          <StickPanel
            title="Right Analog Stick"
            accent="#a78bfa"
            stick={profile.right_stick}
            canEditProfiles={canEditProfiles}
            mx={state.mapped.right_stick.x}
            my={state.mapped.right_stick.y}
            px={state.physical.right_stick.x}
            py={state.physical.right_stick.y}
            onChange={(right_stick) => onChange({ ...profile, right_stick })}
          />
        </div>
      ) : (
        <div className="grid gap-5 xl:grid-cols-2">
          <TriggerPanel
            title="Left Trigger (LT)"
            trig={profile.lt}
            canEditProfiles={canEditProfiles}
            liveVal={state.mapped.left_trigger}
            onChange={(lt) => onChange({ ...profile, lt })}
          />
          <TriggerPanel
            title="Right Trigger (RT)"
            trig={profile.rt}
            canEditProfiles={canEditProfiles}
            liveVal={state.mapped.right_trigger}
            onChange={(rt) => onChange({ ...profile, rt })}
          />
        </div>
      )}
    </div>
  );
}

function DeadzoneSliders({ dz, onChange }: { dz: Deadzone; onChange: (next: Deadzone) => void }) {
  const rows: { label: string; key: keyof Omit<Deadzone, 'enabled'>; color: string }[] = [
    { label: 'Inner Deadzone', key: 'start', color: 'text-amber-300' },
    { label: 'Outer Limit', key: 'end', color: 'text-sky-300' },
    { label: 'Anti-Deadzone Start', key: 'anti_start', color: 'text-slate-300' },
    { label: 'Anti-Deadzone End', key: 'anti_end', color: 'text-slate-300' },
  ];
  return (
    <div className="space-y-2.5">
      <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-slate-200">
        <input
          type="checkbox"
          checked={dz.enabled}
          onChange={(e) => onChange({ ...dz, enabled: e.target.checked })}
          className="h-3.5 w-3.5 accent-teal-400"
        />
        Enable Deadzone Shaping
      </label>
      {rows.map((r) => (
        <div key={r.key} className="flex items-center gap-3 text-xs">
          <span className="w-32 shrink-0 text-slate-400">{r.label}</span>
          <input
            type="range"
            min={0}
            max={100}
            value={dz[r.key]}
            onChange={(e) => onChange({ ...dz, [r.key]: Number(e.target.value) })}
            className="studio-slider flex-1"
          />
          <span className={`w-10 text-right font-mono-code font-medium ${r.color}`}>{dz[r.key]}%</span>
        </div>
      ))}
    </div>
  );
}

function StickPanel({
  title,
  accent,
  stick,
  canEditProfiles,
  mx,
  my,
  px,
  py,
  onChange,
}: {
  title: string;
  accent: string;
  stick: StickConfig;
  canEditProfiles: boolean;
  mx: number;
  my: number;
  px: number;
  py: number;
  onChange: (next: StickConfig) => void;
}) {
  const mag = Math.min(1, Math.hypot(mx, my));
  return (
    <div className="studio-card space-y-5 rounded-3xl p-5">
      <div className="flex items-center justify-between">
        <h3 className="font-display text-base font-semibold text-white">{title}</h3>
        <div
          className={`flex rounded-xl border border-white/[0.08] bg-black/40 p-0.5 text-[11px] font-medium ${!canEditProfiles ? 'pointer-events-none opacity-50' : ''}`}
        >
          <button
            type="button"
            disabled={!canEditProfiles}
            onClick={() => onChange({ ...stick, square: 0 })}
            className={`rounded-lg px-2.5 py-1 transition ${
              stick.square === 0 ? 'bg-teal-400/20 text-teal-200' : 'text-slate-400 hover:text-white'
            }`}
          >
            Radial (Circle)
          </button>
          <button
            type="button"
            disabled={!canEditProfiles}
            onClick={() => onChange({ ...stick, square: 1 })}
            className={`rounded-lg px-2.5 py-1 transition ${
              stick.square !== 0 ? 'bg-teal-400/20 text-teal-200' : 'text-slate-400 hover:text-white'
            }`}
          >
            Raw (Square)
          </button>
        </div>
      </div>

      <div className="flex flex-col items-center gap-5 sm:flex-row sm:items-start">
        <StickRadar
          label="Live Position"
          mappedX={mx}
          mappedY={my}
          physX={px}
          physY={py}
          deadzoneStart={stick.deadzone.start}
          deadzoneEnd={stick.deadzone.end}
          rawSquare={stick.square !== 0}
          accent={accent}
          size={172}
        />
        <fieldset
          disabled={!canEditProfiles}
          className={`w-full flex-1 ${!canEditProfiles ? 'opacity-50' : ''}`}
        >
          <DeadzoneSliders dz={stick.deadzone} onChange={(deadzone) => onChange({ ...stick, deadzone })} />
        </fieldset>
      </div>

      <fieldset
        disabled={!canEditProfiles}
        className={`border-t border-white/[0.07] pt-4 ${!canEditProfiles ? 'pointer-events-none opacity-50' : ''}`}
      >
        <CurveCanvas
          curve={stick.curve}
          onChange={(curve) => onChange({ ...stick, curve })}
          liveInput={mag}
          accent={accent}
        />
      </fieldset>

      <fieldset
        disabled={!canEditProfiles}
        className={`space-y-3 border-t border-white/[0.07] pt-4 ${!canEditProfiles ? 'opacity-50' : ''}`}
      >
        <label className="flex cursor-pointer items-center gap-2 text-xs font-semibold text-slate-200">
          <input
            type="checkbox"
            checked={stick.map.enabled}
            onChange={(e) => onChange({ ...stick, map: { ...stick.map, enabled: e.target.checked } })}
            className="h-3.5 w-3.5 accent-teal-400"
          />
          Axis Output Remapping (Swap Sticks / Mouse / WASD)
        </label>
        {stick.map.enabled && (
          <div className="studio-well space-y-3 rounded-2xl p-3.5 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              {[
                [1, 'Left Stick'],
                [2, 'Right Stick'],
                [3, 'Keyboard Keys'],
                [4, 'Mouse'],
              ].map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => onChange({ ...stick, map: { ...stick.map, output: id as number } })}
                  className={`rounded-lg px-2.5 py-1 font-medium transition ${
                    stick.map.output === id
                      ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                      : 'bg-white/[0.04] text-slate-400 hover:text-white'
                  }`}
                >
                  {label}
                </button>
              ))}
              <label className="ml-auto flex cursor-pointer items-center gap-1.5 text-slate-300">
                <input
                  type="checkbox"
                  checked={stick.map.flip_x}
                  onChange={(e) => onChange({ ...stick, map: { ...stick.map, flip_x: e.target.checked } })}
                  className="accent-teal-400"
                />
                Flip X
              </label>
              <label className="flex cursor-pointer items-center gap-1.5 text-slate-300">
                <input
                  type="checkbox"
                  checked={stick.map.flip_y}
                  onChange={(e) => onChange({ ...stick, map: { ...stick.map, flip_y: e.target.checked } })}
                  className="accent-teal-400"
                />
                Flip Y
              </label>
            </div>
            <div className="flex items-center gap-3">
              <span className="w-24 text-slate-400">Axis Ratio</span>
              <input
                type="range"
                min={0}
                max={100}
                value={stick.map.axis_ratio}
                onChange={(e) => onChange({ ...stick, map: { ...stick.map, axis_ratio: Number(e.target.value) } })}
                className="studio-slider flex-1"
              />
              <span className="w-9 text-right font-mono-code">{stick.map.axis_ratio}</span>
            </div>
            {stick.map.output === 4 && (
              <div className="flex items-center gap-3">
                <span className="w-24 text-slate-400">Mouse DPI</span>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={stick.map.mouse_dpi}
                  onChange={(e) => onChange({ ...stick, map: { ...stick.map, mouse_dpi: Number(e.target.value) } })}
                  className="studio-slider flex-1"
                />
                <span className="w-9 text-right font-mono-code">{stick.map.mouse_dpi}</span>
              </div>
            )}
            {stick.map.output === 3 && (
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                {(['up', 'down', 'left', 'right'] as const).map((dir) => (
                  <div key={dir} className="space-y-1">
                    <div className="text-[10px] uppercase text-slate-500">{dir}</div>
                    <KeyPicker
                      compact
                      value={stick.map[dir]}
                      onChange={(code) => onChange({ ...stick, map: { ...stick.map, [dir]: code } })}
                    />
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </fieldset>
    </div>
  );
}

function TriggerPanel({
  title,
  trig,
  canEditProfiles,
  liveVal,
  onChange,
}: {
  title: string;
  trig: TriggerConfig;
  canEditProfiles: boolean;
  liveVal: number;
  onChange: (next: TriggerConfig) => void;
}) {
  const pct = Math.round((liveVal / 255) * 100);
  return (
    <div className="studio-card space-y-5 rounded-3xl p-5">
      <div className="flex items-center justify-between">
        <h3 className="font-display text-base font-semibold text-white">{title}</h3>
        <span className="font-mono-code text-xs text-sky-300">
          {liveVal}/255 ({pct}%)
        </span>
      </div>

      {/* Live Trigger Travel Bar */}
      <div className="h-3 w-full overflow-hidden rounded-full bg-black/50 ring-1 ring-white/[0.08]">
        <div
          className="h-full rounded-full bg-gradient-to-r from-teal-400 to-sky-400 transition-all duration-75"
          style={{ width: `${pct}%` }}
        />
      </div>

      <fieldset
        disabled={!canEditProfiles}
        className={`space-y-5 ${!canEditProfiles ? 'pointer-events-none opacity-50' : ''}`}
      >
      <DeadzoneSliders dz={trig.deadzone} onChange={(deadzone) => onChange({ ...trig, deadzone })} />

      {/* Hair Trigger Section */}
      <div className="studio-well space-y-3 rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <label className="flex cursor-pointer items-center gap-2 text-xs font-semibold text-white">
            <input
              type="checkbox"
              checked={trig.hair_trigger.enabled}
              onChange={(e) =>
                onChange({ ...trig, hair_trigger: { ...trig.hair_trigger, enabled: e.target.checked } })
              }
              className="h-3.5 w-3.5 accent-sky-400"
            />
            Hair Trigger (Instant Actuation)
          </label>
          {trig.hair_trigger.enabled && (
            <div className="flex rounded-lg bg-black/40 p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => onChange({ ...trig, hair_trigger: { ...trig.hair_trigger, mode: 1 } })}
                className={`rounded-md px-2.5 py-0.5 font-medium ${
                  trig.hair_trigger.mode === 1 ? 'bg-sky-400/25 text-sky-200' : 'text-slate-400'
                }`}
              >
                Rapid (Dynamic)
              </button>
              <button
                type="button"
                onClick={() => onChange({ ...trig, hair_trigger: { ...trig.hair_trigger, mode: 2 } })}
                className={`rounded-md px-2.5 py-0.5 font-medium ${
                  trig.hair_trigger.mode === 2 ? 'bg-sky-400/25 text-sky-200' : 'text-slate-400'
                }`}
              >
                Fixed Point
              </button>
            </div>
          )}
        </div>
        {trig.hair_trigger.enabled && (
          <div className="space-y-2 text-xs">
            <div className="flex items-center gap-3">
              <span className="w-28 text-slate-400">Actuation Point</span>
              <input
                type="range"
                min={1}
                max={100}
                value={trig.hair_trigger.start}
                onChange={(e) =>
                  onChange({ ...trig, hair_trigger: { ...trig.hair_trigger, start: Number(e.target.value) } })
                }
                className="studio-slider flex-1"
              />
              <span className="w-10 text-right font-mono-code text-sky-200">{trig.hair_trigger.start}%</span>
            </div>
            <div className="flex items-center gap-3">
              <span className="w-28 text-slate-400">Release Point</span>
              <input
                type="range"
                min={1}
                max={100}
                value={trig.hair_trigger.end}
                onChange={(e) =>
                  onChange({ ...trig, hair_trigger: { ...trig.hair_trigger, end: Number(e.target.value) } })
                }
                className="studio-slider flex-1"
              />
              <span className="w-10 text-right font-mono-code text-sky-200">{trig.hair_trigger.end}%</span>
            </div>
          </div>
        )}
      </div>

      <div className="border-t border-white/[0.07] pt-4">
        <CurveCanvas
          curve={trig.curve}
          onChange={(curve) => onChange({ ...trig, curve })}
          liveInput={liveVal / 255}
          accent="#38bdf8"
        />
      </div>

      {/* Trigger Turbo & Remap */}
      <div className="space-y-2.5 border-t border-white/[0.07] pt-4 text-xs">
        <div className="flex flex-wrap items-center gap-4">
          <label className="flex cursor-pointer items-center gap-2 text-slate-200">
            <input
              type="checkbox"
              checked={trig.mapping.turbo_enabled}
              onChange={(e) =>
                onChange({ ...trig, mapping: { ...trig.mapping, turbo_enabled: e.target.checked } })
              }
              className="accent-teal-400"
            />
            Turbo
          </label>
          {trig.mapping.turbo_enabled && (
            <div className="flex flex-1 items-center gap-2">
              <input
                type="range"
                min={1}
                max={30}
                value={trig.mapping.turbo_speed || 10}
                onChange={(e) =>
                  onChange({ ...trig, mapping: { ...trig.mapping, turbo_speed: Number(e.target.value) } })
                }
                className="studio-slider flex-1"
              />
              <span className="font-mono-code text-teal-300">{trig.mapping.turbo_speed} Hz</span>
            </div>
          )}
          <label className="flex cursor-pointer items-center gap-2 text-slate-200">
            <input
              type="checkbox"
              checked={trig.mapping.toggle}
              onChange={(e) => onChange({ ...trig, mapping: { ...trig.mapping, toggle: e.target.checked } })}
              className="accent-teal-400"
            />
            Toggle Hold
          </label>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex cursor-pointer items-center gap-2 text-slate-200">
            <input
              type="checkbox"
              checked={trig.mapping.map_enabled}
              onChange={(e) =>
                onChange({ ...trig, mapping: { ...trig.mapping, map_enabled: e.target.checked } })
              }
              className="accent-teal-400"
            />
            Remap
          </label>
          <KeyPicker
            compact
            disabled={!trig.mapping.map_enabled}
            value={trig.mapping.map_to[0]}
            onChange={(c) =>
              onChange({
                ...trig,
                mapping: { ...trig.mapping, map_to: [c, trig.mapping.map_to[1], trig.mapping.map_to[2]] },
              })
            }
          />
          <KeyPicker
            compact
            disabled={!trig.mapping.map_enabled}
            value={trig.mapping.map_to[1]}
            onChange={(c) =>
              onChange({
                ...trig,
                mapping: { ...trig.mapping, map_to: [trig.mapping.map_to[0], c, trig.mapping.map_to[2]] },
              })
            }
          />
          <KeyPicker
            compact
            disabled={!trig.mapping.map_enabled}
            value={trig.mapping.map_to[2]}
            onChange={(c) =>
              onChange({
                ...trig,
                mapping: { ...trig.mapping, map_to: [trig.mapping.map_to[0], trig.mapping.map_to[1], c] },
              })
            }
          />
        </div>
      </div>
      </fieldset>
    </div>
  );
}
