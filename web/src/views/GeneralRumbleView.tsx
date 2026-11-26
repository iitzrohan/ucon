import { Gauge, RotateCcw, Sliders, Square, Vibrate } from 'lucide-react';
import { useState } from 'react';
import { KeyPicker } from '../components/KeyPicker';
import { type GameProfile, MOTOR_LEVELS, type ProfileResetSection } from '../lib/types';

interface Props {
  profileNum: number;
  profile: GameProfile;
  canEditProfiles: boolean;
  canRumble: boolean;
  onChange: (next: GameProfile) => void;
  onResetSection: (section: ProfileResetSection) => void;
  onVibrate: (left: number, right: number, durationMs: number) => void;
}

const RATES = [
  { code: 0, hz: '250 Hz', ms: '4.0 ms', note: 'Power saving' },
  { code: 1, hz: '500 Hz', ms: '2.0 ms', note: 'Balanced' },
  { code: 2, hz: '1000 Hz', ms: '1.0 ms', note: 'Competitive' },
];

export function GeneralRumbleView({
  profileNum,
  profile,
  canEditProfiles,
  canRumble,
  onChange,
  onResetSection,
  onVibrate,
}: Props) {
  const [testL, setTestL] = useState(180);
  const [testR, setTestR] = useState(180);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-display text-xl font-bold text-white">General &amp; Haptics</h2>
        {canEditProfiles && (
          <button
            type="button"
            onClick={() => onResetSection('general')}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset General
          </button>
        )}
      </div>

      <div className="grid gap-5 lg:grid-cols-2">
        {/* Profile Performance & Layout */}
        <fieldset
          disabled={!canEditProfiles}
          className={`studio-card space-y-5 rounded-3xl p-5 transition ${!canEditProfiles ? 'opacity-50' : ''}`}
        >
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
            <Sliders className="h-3.5 w-3.5 text-teal-400" />
            {profileNum === 5 ? 'Shift Layer' : `Profile ${profileNum}`}
          </div>

          <div className="space-y-1.5 text-xs">
            <label className="text-slate-400">Profile Name</label>
            <input
              type="text"
              maxLength={31}
              value={profile.name}
              placeholder={`Profile ${profileNum}`}
              onChange={(e) => onChange({ ...profile, name: e.target.value })}
              className="w-full rounded-xl border border-white/10 bg-black/40 px-3.5 py-2.5 text-sm font-medium text-white outline-none focus:border-teal-400/60"
            />
          </div>

          <div className="space-y-2">
            <div className="flex items-center gap-1.5 text-xs text-slate-400">
              <Gauge className="h-3.5 w-3.5 text-sky-400" />
              Polling Rate
            </div>
            <div className="grid grid-cols-3 gap-2.5">
              {RATES.map((r) => {
                const active = profile.fun.report_rate === r.code;
                return (
                  <button
                    key={r.code}
                    type="button"
                    onClick={() => onChange({ ...profile, fun: { ...profile.fun, report_rate: r.code } })}
                    className={`rounded-2xl border p-3 text-left transition ${
                      active
                        ? 'border-teal-400/60 bg-teal-400/15 shadow-[0_0_20px_rgba(45,212,191,0.15)]'
                        : 'border-white/[0.07] bg-white/[0.03] hover:border-white/20'
                    }`}
                  >
                    <div className={`font-display text-base font-bold ${active ? 'text-teal-200' : 'text-white'}`}>
                      {r.hz}
                    </div>
                    <div className="font-mono-code text-[11px] text-slate-400">{r.ms}</div>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="space-y-2 text-xs">
            {(
              [
                ['dpad_diagonal_lock', 'D-Pad 4-Way Lock'],
                ['xinput_abxy_swap', 'Swap ABXY (XInput)'],
                ['switch_abxy_swap', 'Swap ABXY (Switch)'],
              ] as const
            ).map(([field, title]) => (
              <label
                key={field}
                className="studio-well flex cursor-pointer items-center justify-between rounded-2xl p-3.5"
              >
                <span className="font-semibold text-white">{title}</span>
                <input
                  type="checkbox"
                  checked={profile.fun[field]}
                  onChange={(e) =>
                    onChange({ ...profile, fun: { ...profile.fun, [field]: e.target.checked } })
                  }
                  className="h-4 w-4 accent-teal-400"
                />
              </label>
            ))}
          </div>

          <div className="studio-well flex flex-wrap items-center justify-between gap-3 rounded-2xl p-3.5 text-xs">
            <label className="flex cursor-pointer items-center gap-2 font-semibold text-white">
              <input
                type="checkbox"
                checked={profile.fun.shift.enabled}
                onChange={(e) =>
                  onChange({
                    ...profile,
                    fun: { ...profile.fun, shift: { ...profile.fun.shift, enabled: e.target.checked } },
                  })
                }
                className="h-4 w-4 accent-teal-400"
              />
              Enable Shift Layer Hold Key
            </label>
            <KeyPicker
              disabled={!canEditProfiles || !profile.fun.shift.enabled}
              value={profile.fun.shift.value}
              onChange={(value) =>
                onChange({
                  ...profile,
                  fun: { ...profile.fun, shift: { ...profile.fun.shift, value } },
                })
              }
            />
          </div>
        </fieldset>

        {/* Quad-Motor Vibration & Live Test */}
        <div className="studio-card space-y-5 rounded-3xl p-5">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
            <Vibrate className="h-3.5 w-3.5 text-purple-400" />
            4-Motor Haptic Intensity
          </div>

          <fieldset
            disabled={!canEditProfiles}
            className={`space-y-3 transition ${!canEditProfiles ? 'opacity-50' : ''}`}
          >
            {(
              [
                ['left', 'Left Grip Motor'],
                ['right', 'Right Grip Motor'],
                ['left_trigger', 'Left Trigger Impulse'],
                ['right_trigger', 'Right Trigger Impulse'],
              ] as const
            ).map(([key, label]) => (
              <div key={key} className="studio-well flex flex-wrap items-center justify-between gap-2 rounded-2xl p-3.5">
                <span className="text-xs font-semibold text-slate-200">{label}</span>
                <div className="flex gap-1">
                  {MOTOR_LEVELS.map((lvl) => (
                    <button
                      key={lvl}
                      type="button"
                      onClick={() =>
                        onChange({
                          ...profile,
                          fun: { ...profile.fun, motors: { ...profile.fun.motors, [key]: lvl } },
                        })
                      }
                      className={`rounded-lg px-2.5 py-1 font-mono-code text-[11px] font-semibold transition ${
                        profile.fun.motors[key] === lvl
                          ? 'bg-purple-400/25 text-purple-200 ring-1 ring-purple-400/45'
                          : 'bg-white/[0.04] text-slate-400 hover:text-white'
                      }`}
                    >
                      {lvl}%
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </fieldset>

          <fieldset
            disabled={!canRumble}
            className={`space-y-3 border-t border-white/[0.07] pt-4 ${!canRumble ? 'opacity-45' : ''}`}
          >
            <div className="text-xs font-semibold text-slate-300">Live Motor Test Pad (0–255)</div>
            <div className="space-y-2.5 text-xs">
              <div className="flex items-center gap-3">
                <span className="w-16 text-slate-400">Left</span>
                <input
                  type="range"
                  min={0}
                  max={255}
                  value={testL}
                  onChange={(e) => setTestL(Number(e.target.value))}
                  className="studio-slider flex-1"
                />
                <span className="w-9 text-right font-mono-code text-white">{testL}</span>
              </div>
              <div className="flex items-center gap-3">
                <span className="w-16 text-slate-400">Right</span>
                <input
                  type="range"
                  min={0}
                  max={255}
                  value={testR}
                  onChange={(e) => setTestR(Number(e.target.value))}
                  className="studio-slider flex-1"
                />
                <span className="w-9 text-right font-mono-code text-white">{testR}</span>
              </div>
            </div>
            <div className="flex flex-wrap gap-2 pt-1">
              <button
                type="button"
                onClick={() => onVibrate(testL, testR, 420)}
                className="inline-flex items-center gap-1.5 rounded-xl bg-teal-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-teal-300"
              >
                <Vibrate className="h-3.5 w-3.5" />
                Pulse Custom
              </button>
              <button
                type="button"
                onClick={() => onVibrate(90, 90, 220)}
                className="rounded-xl border border-white/10 bg-white/[0.05] px-3 py-2 text-xs text-slate-200 hover:border-white/25"
              >
                Light Tap
              </button>
              <button
                type="button"
                onClick={() => onVibrate(255, 255, 550)}
                className="rounded-xl border border-white/10 bg-white/[0.05] px-3 py-2 text-xs text-slate-200 hover:border-white/25"
              >
                Full Blast
              </button>
              <button
                type="button"
                onClick={() => onVibrate(0, 0, 0)}
                className="inline-flex items-center gap-1 rounded-xl border border-rose-400/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200 hover:bg-rose-500/20"
              >
                <Square className="h-3 w-3" />
                Stop
              </button>
            </div>
          </fieldset>
        </div>
      </div>
    </div>
  );
}
