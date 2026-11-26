import {
  Activity,
  BatteryCharging,
  BatteryFull,
  Radio,
  Sparkles,
  Vibrate,
  Zap,
} from 'lucide-react';
import { useState } from 'react';
import { CycloneSvg } from '../components/CycloneSvg';
import type {
  ConnectRelease,
  Cyclone2State,
  DiscoveredDevice,
  FirmwareVersion,
  GameProfile,
  LightProfile,
} from '../lib/types';
import { rgbToHex } from '../lib/types';

interface Props {
  device: DiscoveredDevice | null;
  firmware: FirmwareVersion | null;
  state: Cyclone2State;
  activeProfile: number;
  profile: GameProfile;
  light: LightProfile;
  testMode: boolean;
  latestRelease: ConnectRelease | null;
  onSwitchProfile: (num: number) => void;
  onVibrate: (l: number, r: number, ms: number) => void;
  onPlayLights: () => void;
  onToggleTestMode: (v: boolean) => void;
  onNavigate: (tab: string) => void;
}

const REPORT_LABELS = ['250 Hz', '500 Hz', '1000 Hz'];

export function OverviewView({
  device,
  firmware,
  state,
  activeProfile,
  profile,
  light,
  testMode,
  latestRelease,
  onSwitchProfile,
  onVibrate,
  onPlayLights,
  onToggleTestMode,
  onNavigate,
}: Props) {
  const [tiltWithImu, setTiltWithImu] = useState(true);
  const home = state.leds.home;
  const ambientColor =
    home.r + home.g + home.b > 18
      ? `rgba(${home.r}, ${home.g}, ${home.b}, 0.16)`
      : 'rgba(45, 212, 191, 0.12)';

  const b = state.physical.buttons;
  const heldButtons = [
    ['A', b.a],
    ['B', b.b],
    ['X', b.x],
    ['Y', b.y],
    ['LB', b.lb],
    ['RB', b.rb],
    ['LS', b.ls],
    ['RS', b.rs],
    ['View', b.view],
    ['Menu', b.menu],
    ['Home', b.home],
    ['Cap', b.capture],
    ['L4', b.l4],
    ['R4', b.r4],
    ['M', b.m],
  ] as const;

  const isGameSir =
    device?.vendor_name === 'GameSir' || device?.driver_id === 'gamesir.cyclone2';
  const isUpdateHint =
    isGameSir &&
    firmware?.controller &&
    firmware.controller.startsWith('3.') &&
    firmware.controller !== '3.5.6';

  const hasProfiles = device?.capabilities?.profiles !== false;
  const hasRumble = device?.capabilities?.rumble !== false;
  const hasLighting = device?.capabilities?.lighting !== false;
  const backButtonsSupported = device?.capabilities?.back_buttons_telemetry !== false;

  return (
    <div className="space-y-5">
      {/* Hero Hardware Stage */}
      <div className="studio-card relative overflow-hidden rounded-3xl p-6">
        <div
          className="pointer-events-none absolute -top-28 left-1/2 h-80 w-[560px] -translate-x-1/2 rounded-full blur-3xl transition-colors duration-300"
          style={{ background: `radial-gradient(circle, ${ambientColor} 0%, transparent 72%)` }}
        />

        <div className="relative flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="flex items-center gap-2.5">
              <h2 className="font-display text-2xl font-bold tracking-tight text-white">
                {device?.product || 'ucon'}
              </h2>
              {hasProfiles && (
                <span className="rounded-full border border-teal-400/30 bg-teal-400/10 px-2.5 py-0.5 font-mono-code text-[11px] font-medium text-teal-300">
                  {REPORT_LABELS[profile.fun.report_rate] ?? '1000 Hz'}
                </span>
              )}
              {firmware?.controller && firmware.controller !== '0.0.0' && (
                <button
                  type="button"
                  onClick={() => onNavigate('firmware')}
                  className={`rounded-full border px-2.5 py-0.5 font-mono-code text-[11px] font-medium transition ${
                    isUpdateHint
                      ? 'border-amber-400/40 bg-amber-400/10 text-amber-200 hover:bg-amber-400/20'
                      : 'border-white/10 bg-white/5 text-slate-300 hover:border-white/25'
                  }`}
                >
                  FW v{firmware.controller}
                  {isUpdateHint ? ' · Update available' : ''}
                </button>
              )}
            </div>
            <p className="mt-1 font-mono-code text-xs text-slate-400">
              {device
                ? `${device.bus === 'bluetooth' ? 'Bluetooth' : device.bus === 'dongle24_g' ? '2.4G' : 'USB'} · ${device.description}${device.serial ? ` · ${device.serial}` : ''}`
                : 'Connect any controller via USB, 2.4G dongle, or Bluetooth'}
            </p>
          </div>

          {/* Active Profile Pill Switcher (shown when onboard profile protocol is available) */}
          {hasProfiles ? (
            <div className="flex items-center gap-1 rounded-2xl border border-white/[0.08] bg-black/40 p-1">
              {[1, 2, 3, 4].map((n) => (
                <button
                  key={n}
                  type="button"
                  onClick={() => onSwitchProfile(n)}
                  className={`rounded-xl px-3.5 py-1.5 text-xs font-semibold transition ${
                    activeProfile === n
                      ? 'bg-teal-400 text-slate-950 shadow-[0_0_20px_rgba(45,212,191,0.35)]'
                      : 'text-slate-400 hover:bg-white/[0.05] hover:text-white'
                  }`}
                >
                  P{n}
                </button>
              ))}
            </div>
          ) : (
            <span className="rounded-full border border-sky-400/30 bg-sky-400/10 px-3 py-1 text-[11px] font-medium text-sky-200">
              {isGameSir
                ? 'Live Mode · Hold View + Menu 2s for onboard profiles'
                : 'Live Telemetry Mode'}
            </span>
          )}
        </div>

        {/* Center Interactive Controller Visualization */}
        <div className="relative mx-auto my-2 max-w-[540px]">
          <CycloneSvg
            state={state}
            activeProfile={activeProfile}
            tiltWithImu={tiltWithImu}
            backButtonsSupported={backButtonsSupported}
            interactive
            onSelectButton={() => onNavigate('buttons')}
          />
        </div>

        {/* Floating Bottom Quick Controls Bar */}
        <div className="relative flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.07] pt-4">
          <div className="flex flex-wrap items-center gap-2">
            {hasRumble && (
              <button
                type="button"
                onClick={() => onVibrate(185, 185, 380)}
                className="inline-flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-medium text-slate-200 transition hover:border-teal-400/50 hover:bg-teal-400/10 hover:text-white"
              >
                <Vibrate className="h-3.5 w-3.5 text-teal-300" />
                Test Rumble
              </button>
            )}
            {hasLighting && (
              <button
                type="button"
                onClick={onPlayLights}
                className="inline-flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-medium text-slate-200 transition hover:border-purple-400/50 hover:bg-purple-400/10 hover:text-white"
              >
                <Sparkles className="h-3.5 w-3.5 text-purple-300" />
                Play RGB
              </button>
            )}
            {hasProfiles && (
              <label className="inline-flex cursor-pointer items-center gap-2 rounded-xl border border-white/10 bg-white/[0.04] px-3.5 py-2 text-xs font-medium text-slate-300 hover:border-white/20">
                <input
                  type="checkbox"
                  checked={testMode}
                  onChange={(e) => onToggleTestMode(e.target.checked)}
                  className="h-3.5 w-3.5 accent-teal-400"
                />
                Button Test Mode
              </label>
            )}
            <label className="inline-flex cursor-pointer items-center gap-2 rounded-xl border border-white/10 bg-white/[0.04] px-3.5 py-2 text-xs font-medium text-slate-300 hover:border-white/20">
              <input
                type="checkbox"
                checked={tiltWithImu}
                onChange={(e) => setTiltWithImu(e.target.checked)}
                className="h-3.5 w-3.5 accent-sky-400"
              />
              3D IMU Tilt
            </label>
          </div>

          <div className="flex items-center gap-3 text-xs text-slate-400">
            <span className="inline-flex items-center gap-1.5">
              {state.charge_state === 1 ? (
                <BatteryCharging className="h-4 w-4 text-amber-300" />
              ) : (
                <BatteryFull className="h-4 w-4 text-emerald-400" />
              )}
              <strong className="font-mono-code text-slate-100">{state.battery_level}%</strong>
            </span>
            {hasProfiles && (
              <>
                <span className="text-slate-600">|</span>
                <span>
                  Sleep:{' '}
                  <strong className="text-slate-200">
                    {light.standby_minutes === 0 ? 'Never' : `${light.standby_minutes}m`}
                  </strong>
                </span>
              </>
            )}
            {isGameSir && latestRelease && (
              <>
                <span className="text-slate-600">|</span>
                <span className="text-sky-300">Connect v{latestRelease.version}</span>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Live Telemetry Bento Grid */}
      <div className="grid gap-4 lg:grid-cols-3">
        {/* Card 1: Live Buttons Matrix */}
        <div className="studio-card rounded-2xl p-5">
          <div className="mb-3 flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
              <Zap className="h-3.5 w-3.5 text-teal-400" />
              Live Inputs
            </div>
            <span className="font-mono-code text-[11px] text-slate-500">
              D-Pad: <span className="text-slate-200">{state.mapped.hat}</span>
            </span>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {heldButtons.map(([name, on]) => {
              const isBackKey = name === 'L4' || name === 'R4' || name === 'M';
              const unsupported = isBackKey && !backButtonsSupported;
              return (
                <span
                  key={name}
                  title={
                    unsupported
                      ? `${name} press telemetry is unavailable in DS4 / generic HID mode — switch to XInput or Bluetooth HID`
                      : undefined
                  }
                  className={`rounded-lg border px-2.5 py-1 font-mono-code text-[11px] font-semibold transition ${
                    on
                      ? 'border-teal-400 bg-teal-400/20 text-teal-100 shadow-[0_0_12px_rgba(45,212,191,0.3)]'
                      : unsupported
                        ? 'border-dashed border-white/[0.08] bg-white/[0.01] text-slate-600'
                        : 'border-white/[0.06] bg-white/[0.03] text-slate-500'
                  }`}
                >
                  {name}
                </span>
              );
            })}
          </div>
          {!backButtonsSupported && (
            <p className="mt-2.5 text-[10px] text-slate-500">
              L4 / R4 / M live telemetry requires XInput or Bluetooth HID mode.
            </p>
          )}
        </div>

        {/* Card 2: Live 6-Axis IMU */}
        <div className="studio-card rounded-2xl p-5">
          <div className="mb-3 flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
              <Activity className="h-3.5 w-3.5 text-purple-400" />
              6-Axis IMU
            </div>
            <button
              type="button"
              onClick={() => onNavigate('gyro')}
              className="text-[11px] font-medium text-teal-300 hover:underline"
            >
              {hasProfiles ? 'Configure →' : 'Monitor →'}
            </button>
          </div>
          <div className="space-y-2.5 font-mono-code text-xs">
            <div className="studio-well flex items-center justify-between rounded-xl px-3 py-2">
              <span className="text-purple-300">GYRO</span>
              <span className="text-slate-200">
                {state.imu.gyro.x}, {state.imu.gyro.y}, {state.imu.gyro.z}
              </span>
            </div>
            <div className="studio-well flex items-center justify-between rounded-xl px-3 py-2">
              <span className="text-sky-300">ACCEL</span>
              <span className="text-slate-200">
                {state.imu.accel.x}, {state.imu.accel.y}, {state.imu.accel.z}
              </span>
            </div>
          </div>
        </div>

        {/* Card 3: Live RGB Zones / Lightbar */}
        <div className="studio-card rounded-2xl p-5">
          <div className="mb-3 flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
              <Radio className="h-3.5 w-3.5 text-sky-400" />
              {hasProfiles ? 'Live RGB Zones' : hasLighting ? 'Lightbar' : 'Controller Mode'}
            </div>
            {hasLighting && (
              <button
                type="button"
                onClick={() => onNavigate('lighting')}
                className="text-[11px] font-medium text-teal-300 hover:underline"
              >
                RGB Studio →
              </button>
            )}
          </div>
          {hasProfiles ? (
            <div className="grid grid-cols-2 gap-2">
              {(
                [
                  ['Home Ring', state.leds.home],
                  ['Left Grip', state.leds.lower_left],
                  ['Right Grip', state.leds.lower_right],
                  ['Profile Bar', state.leds.upper_right],
                ] as const
              ).map(([zone, rgb]) => (
                <div key={zone} className="studio-well flex items-center gap-2.5 rounded-xl px-3 py-2">
                  <span
                    className="h-3.5 w-3.5 shrink-0 rounded-full ring-2 ring-white/20"
                    style={{
                      backgroundColor: rgbToHex(rgb),
                      boxShadow: `0 0 10px ${rgbToHex(rgb)}88`,
                    }}
                  />
                  <div className="min-w-0">
                    <div className="truncate text-[11px] font-medium text-slate-200">{zone}</div>
                    <div className="font-mono-code text-[10px] text-slate-500">{rgbToHex(rgb)}</div>
                  </div>
                </div>
              ))}
            </div>
          ) : hasLighting ? (
            <div className="space-y-2.5">
              <div className="studio-well flex items-center gap-3 rounded-xl px-3.5 py-3">
                <span
                  className="h-5 w-5 shrink-0 rounded-full ring-2 ring-white/20"
                  style={{
                    backgroundColor: rgbToHex(state.leds.home),
                    boxShadow: `0 0 14px ${rgbToHex(state.leds.home)}99`,
                  }}
                />
                <div className="min-w-0">
                  <div className="text-xs font-medium text-slate-200">Live Lightbar / Home Ring</div>
                  <div className="font-mono-code text-[11px] text-slate-400">{rgbToHex(state.leds.home)}</div>
                </div>
              </div>
              <p className="text-[10px] text-slate-500">
                Single-zone live RGB via standard controller output report.
              </p>
            </div>
          ) : (
            <div className="studio-well rounded-xl px-3.5 py-3 text-xs text-slate-400">
              Standard HID live input stream active.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
