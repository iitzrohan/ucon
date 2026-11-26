import { Compass, RotateCcw } from 'lucide-react';
import { CurveCanvas } from '../components/CurveCanvas';
import { KeyPicker } from '../components/KeyPicker';
import type { Cyclone2State, GameProfile, MotionConfig, ProfileResetSection } from '../lib/types';

interface Props {
  profile: GameProfile;
  state: Cyclone2State;
  canEditProfiles: boolean;
  onChange: (next: GameProfile) => void;
  onResetSection: (section: ProfileResetSection) => void;
}

const ACTIVATIONS = [
  [0, 'Off'],
  [1, 'Hold Key'],
  [2, 'Toggle Key'],
  [3, 'Always On'],
] as const;

export function GyroView({ profile, state, canEditProfiles, onChange, onResetSection }: Props) {
  // Compute roll/pitch from raw accelerometer for live artificial horizon
  const roll = Math.max(-45, Math.min(45, (state.imu.accel.x / 8192) * 45));
  const pitch = Math.max(-30, Math.min(30, (state.imu.accel.y / 8192) * 30));

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-display text-xl font-bold text-white">Gyroscope &amp; Motion</h2>
        {canEditProfiles && (
          <button
            type="button"
            onClick={() => onResetSection('motion')}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset Motion
          </button>
        )}
      </div>

      {/* Live Attitude Horizon + Axis Bars */}
      <div className="studio-card grid gap-6 rounded-3xl p-5 md:grid-cols-12">
        <div className="flex flex-col items-center justify-center md:col-span-4">
          <div className="relative h-36 w-36 overflow-hidden rounded-full border border-white/15 bg-[#080c14] shadow-inner">
            <div
              className="absolute inset-0 transition-transform duration-75"
              style={{ transform: `translateY(${pitch}px) rotate(${roll}deg)` }}
            >
              <div className="h-1/2 w-full bg-gradient-to-b from-sky-500/20 to-teal-400/25" />
              <div className="h-[2px] w-full bg-teal-400 shadow-[0_0_10px_#2dd4bf]" />
              <div className="h-1/2 w-full bg-gradient-to-b from-purple-500/15 to-slate-950/60" />
            </div>
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
              <Compass className="h-5 w-5 text-white/40" />
            </div>
          </div>
          <div className="mt-2 font-mono-code text-[11px] text-slate-400">
            Roll {roll.toFixed(1)}° • Pitch {pitch.toFixed(1)}°
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2 md:col-span-8">
          <ImuBarGroup
            title="Gyroscope (Angular Velocity)"
            color="from-purple-500 to-fuchsia-400"
            vals={[
              ['X', state.imu.gyro.x],
              ['Y', state.imu.gyro.y],
              ['Z', state.imu.gyro.z],
            ]}
          />
          <ImuBarGroup
            title="Accelerometer (Gravity / Tilt)"
            color="from-sky-500 to-teal-400"
            vals={[
              ['X', state.imu.accel.x],
              ['Y', state.imu.accel.y],
              ['Z', state.imu.accel.z],
            ]}
          />
        </div>
      </div>

      <div className="grid gap-5 xl:grid-cols-2">
        <MotionCard
          title="Gyro Aim"
          subtitle="Rotation"
          accent="#a78bfa"
          cfg={profile.gyro_aim}
          canEditProfiles={canEditProfiles}
          onChange={(gyro_aim) => onChange({ ...profile, gyro_aim })}
        />
        <MotionCard
          title="Gyro Tilt"
          subtitle="Steering / Lean"
          accent="#38bdf8"
          cfg={profile.gyro_tilt}
          canEditProfiles={canEditProfiles}
          onChange={(gyro_tilt) => onChange({ ...profile, gyro_tilt })}
        />
      </div>
    </div>
  );
}

function ImuBarGroup({
  title,
  color,
  vals,
}: {
  title: string;
  color: string;
  vals: [string, number][];
}) {
  return (
    <div className="studio-well space-y-2.5 rounded-2xl p-4">
      <div className="text-xs font-semibold text-slate-300">{title}</div>
      {vals.map(([axis, v]) => {
        const pct = Math.max(0, Math.min(100, ((v / 16384) * 0.5 + 0.5) * 100));
        return (
          <div key={axis} className="space-y-1">
            <div className="flex justify-between font-mono-code text-[11px]">
              <span className="text-slate-400">{axis}-Axis</span>
              <span className="text-slate-200">{v}</span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.06]">
              <div className={`h-full rounded-full bg-gradient-to-r ${color}`} style={{ width: `${pct}%` }} />
            </div>
          </div>
        );
      })}
    </div>
  );
}

function MotionCard({
  title,
  subtitle,
  accent,
  cfg,
  canEditProfiles,
  onChange,
}: {
  title: string;
  subtitle: string;
  accent: string;
  cfg: MotionConfig;
  canEditProfiles: boolean;
  onChange: (next: MotionConfig) => void;
}) {
  const rollOn = (cfg.active_axis & 1) !== 0;
  const yawOn = (cfg.active_axis & 2) !== 0;

  return (
    <fieldset
      disabled={!canEditProfiles}
      className={`studio-card space-y-4 rounded-3xl p-5 ${!canEditProfiles ? 'pointer-events-none opacity-50' : ''}`}
    >
      <div>
        <h3 className="font-display text-base font-semibold text-white">{title}</h3>
        <p className="text-xs text-slate-500">{subtitle}</p>
      </div>

      {/* Activation Mode */}
      <div className="space-y-2">
        <div className="text-xs font-medium text-slate-400">Activation Mode</div>
        <div className="grid grid-cols-4 gap-1.5">
          {ACTIVATIONS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => onChange({ ...cfg, activation: id })}
              className={`rounded-xl py-2 text-xs font-semibold transition ${
                cfg.activation === id
                  ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                  : 'bg-white/[0.04] text-slate-400 hover:text-white'
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {(cfg.activation === 1 || cfg.activation === 2) && (
        <div className="flex items-center justify-between text-xs">
          <span className="text-slate-400">Activation Trigger Key</span>
          <KeyPicker value={cfg.activation_key} onChange={(activation_key) => onChange({ ...cfg, activation_key })} />
        </div>
      )}

      {/* Axes & Output */}
      <div className="studio-well space-y-3 rounded-2xl p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-slate-400">Active Rotation Axes</span>
          <div className="flex gap-2">
            <label className="flex cursor-pointer items-center gap-1.5 rounded-lg bg-white/[0.05] px-2.5 py-1 text-slate-200">
              <input
                type="checkbox"
                checked={rollOn}
                onChange={(e) => onChange({ ...cfg, active_axis: (cfg.active_axis & ~1) | (e.target.checked ? 1 : 0) })}
                className="accent-teal-400"
              />
              Roll
            </label>
            <label className="flex cursor-pointer items-center gap-1.5 rounded-lg bg-white/[0.05] px-2.5 py-1 text-slate-200">
              <input
                type="checkbox"
                checked={yawOn}
                onChange={(e) => onChange({ ...cfg, active_axis: (cfg.active_axis & ~2) | (e.target.checked ? 2 : 0) })}
                className="accent-teal-400"
              />
              Yaw
            </label>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {[
            [1, 'Left Stick'],
            [2, 'Right Stick'],
            [4, 'Mouse'],
            [3, 'Keys'],
          ].map(([out, lbl]) => (
            <button
              key={out}
              type="button"
              onClick={() => onChange({ ...cfg, map: { ...cfg.map, enabled: true, output: out as number } })}
              className={`rounded-lg px-2.5 py-1 font-medium ${
                cfg.map.output === out
                  ? 'bg-purple-400/25 text-purple-200 ring-1 ring-purple-400/40'
                  : 'bg-white/[0.04] text-slate-400 hover:text-white'
              }`}
            >
              {lbl}
            </button>
          ))}
          <label className="ml-auto flex cursor-pointer items-center gap-1.5 text-slate-300">
            <input
              type="checkbox"
              checked={cfg.map.flip_x}
              onChange={(e) => onChange({ ...cfg, map: { ...cfg.map, flip_x: e.target.checked } })}
              className="accent-teal-400"
            />
            Flip X
          </label>
          <label className="flex cursor-pointer items-center gap-1.5 text-slate-300">
            <input
              type="checkbox"
              checked={cfg.map.flip_y}
              onChange={(e) => onChange({ ...cfg, map: { ...cfg.map, flip_y: e.target.checked } })}
              className="accent-teal-400"
            />
            Flip Y
          </label>
        </div>

        <div className="flex items-center gap-3">
          <span className="w-24 text-slate-400">Sensitivity</span>
          <input
            type="range"
            min={0}
            max={100}
            value={cfg.map.axis_ratio}
            onChange={(e) => onChange({ ...cfg, map: { ...cfg.map, axis_ratio: Number(e.target.value) } })}
            className="studio-slider flex-1"
          />
          <span className="w-9 text-right font-mono-code">{cfg.map.axis_ratio}</span>
        </div>

        {cfg.map.output === 4 && (
          <div className="flex items-center gap-3">
            <span className="w-24 text-slate-400">Mouse DPI</span>
            <input
              type="range"
              min={0}
              max={100}
              value={cfg.map.mouse_dpi}
              onChange={(e) => onChange({ ...cfg, map: { ...cfg.map, mouse_dpi: Number(e.target.value) } })}
              className="studio-slider flex-1"
            />
            <span className="w-9 text-right font-mono-code">{cfg.map.mouse_dpi}</span>
          </div>
        )}

        {cfg.map.output === 3 && (
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {(['up', 'down', 'left', 'right'] as const).map((dir) => (
              <div key={dir} className="space-y-1">
                <div className="text-[10px] uppercase text-slate-500">{dir}</div>
                <KeyPicker
                  compact
                  value={cfg.map[dir]}
                  onChange={(code) => onChange({ ...cfg, map: { ...cfg.map, [dir]: code } })}
                />
              </div>
            ))}
          </div>
        )}

        <div className="space-y-2 border-t border-white/[0.06] pt-2.5">
          <label className="flex cursor-pointer items-center gap-2 font-medium text-slate-200">
            <input
              type="checkbox"
              checked={cfg.deadzone.enabled}
              onChange={(e) => onChange({ ...cfg, deadzone: { ...cfg.deadzone, enabled: e.target.checked } })}
              className="h-3.5 w-3.5 accent-teal-400"
            />
            Deadzone Shaping
          </label>
          {(
            [
              ['Inner Deadzone', 'start', 'text-amber-300'],
              ['Outer Limit', 'end', 'text-sky-300'],
              ['Anti-DZ Start', 'anti_start', 'text-slate-300'],
              ['Anti-DZ End', 'anti_end', 'text-slate-300'],
            ] as const
          ).map(([lbl, key, col]) => (
            <div key={key} className="flex items-center gap-3">
              <span className="w-24 text-slate-400">{lbl}</span>
              <input
                type="range"
                min={0}
                max={100}
                value={cfg.deadzone[key]}
                onChange={(e) => onChange({ ...cfg, deadzone: { ...cfg.deadzone, [key]: Number(e.target.value) } })}
                className="studio-slider flex-1"
              />
              <span className={`w-9 text-right font-mono-code ${col}`}>{cfg.deadzone[key]}%</span>
            </div>
          ))}
        </div>
      </div>

      <CurveCanvas curve={cfg.curve} onChange={(curve) => onChange({ ...cfg, curve })} accent={accent} />
    </fieldset>
  );
}
