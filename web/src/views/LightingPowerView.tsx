import {
  ArrowLeft,
  ArrowRight,
  Copy,
  Pause,
  Play,
  Power,
  RotateCcw,
  Sparkles,
  Star,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { CycloneSvg } from '../components/CycloneSvg';
import {
  FRAME_COUNT,
  LIGHT_PRESETS,
  type LightPresetName,
  buildPresetAnimation,
  solidFrame,
} from '../lib/codecs';
import {
  type Cyclone2State,
  type LightFrame,
  type LightProfile,
  STANDBY_PRESETS,
  hexToRgb,
  rgbToHex,
} from '../lib/types';

interface Props {
  light: LightProfile;
  state: Cyclone2State;
  activeProfile: number;
  hasProfiles: boolean;
  hasLighting: boolean;
  backButtonsSupported: boolean;
  onChange: (next: LightProfile, autoPlay?: boolean, immediate?: boolean) => void;
  onResetLight: () => void;
  onPlayLights: () => void;
  onPreviewFrame: (frameIdx: number) => void;
}

const ZONE_META: { key: keyof LightFrame; label: string; desc: string }[] = [
  { key: 'home', label: 'Home Ring', desc: 'Center logo' },
  { key: 'lower_left', label: 'Left Grip', desc: 'Left strip' },
  { key: 'lower_right', label: 'Right Grip', desc: 'Right strip' },
  { key: 'upper_right', label: 'Profile Bar', desc: '4-LED status bar' },
  { key: 'upper_left', label: 'Aux Channel', desc: 'Unused on Cyclone 2' },
];

const LIGHTBAR_SWATCHES = [
  { label: 'Teal', hex: '#2DD4BF' },
  { label: 'Sky', hex: '#38BDF8' },
  { label: 'Violet', hex: '#A855F7' },
  { label: 'Crimson', hex: '#F43F5E' },
  { label: 'Amber', hex: '#F59E0B' },
  { label: 'Emerald', hex: '#22C55E' },
  { label: 'White', hex: '#FFFFFF' },
  { label: 'Off', hex: '#000000' },
];

export function LightingPowerView({
  light,
  state,
  activeProfile,
  hasProfiles,
  hasLighting,
  backButtonsSupported,
  onChange,
  onResetLight,
  onPlayLights,
  onPreviewFrame,
}: Props) {
  const [slot, setSlot] = useState<number>(light.active_animation);
  const [frameIdx, setFrameIdx] = useState<number>(0);
  const [solidHex, setSolidHex] = useState<string>('#2DD4BF');
  const [copyMenuOpen, setCopyMenuOpen] = useState(false);

  useEffect(() => {
    setSlot(light.active_animation);
    setFrameIdx(0);
  }, [light.active_animation]);

  if (!hasLighting) {
    return (
      <div className="space-y-5">
        <h2 className="font-display text-xl font-bold text-white">RGB Lighting &amp; Power</h2>
        <div className="studio-card rounded-3xl p-6 text-sm text-slate-400">
          RGB lighting control is not exposed by this controller in its current HID mode.
        </div>
      </div>
    );
  }

  // Dedicated single-zone Live Lightbar studio for DS4 / DualSense modes
  if (!hasProfiles) {
    const curAnim = light.animations[0];
    const curRgb = curAnim?.frames[0]?.home ?? state.leds.home;
    const curHex = rgbToHex(curRgb);
    const brightness = curAnim?.brightness ?? 100;

    const applyLiveColor = (hex: string, br = brightness) => {
      const rgb = hexToRgb(hex);
      const next: LightProfile = {
        ...light,
        active_animation: 0,
        animations: light.animations.map((a, i) =>
          i === 0
            ? {
                ...a,
                keyframe_count: 1,
                brightness: br,
                frames: a.frames.map(() => solidFrame(rgb)),
              }
            : a,
        ),
      };
      onChange(next, false, true);
    };

    return (
      <div className="space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="font-display text-xl font-bold text-white">Lightbar RGB</h2>
          <button
            type="button"
            onClick={onResetLight}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset Color
          </button>
        </div>

        <div className="grid gap-5 lg:grid-cols-12">
          <div className="studio-card space-y-5 rounded-3xl p-5 lg:col-span-7">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
                <Sparkles className="h-3.5 w-3.5 text-teal-400" />
                Live Lightbar Color
              </div>
              <button
                type="button"
                onClick={onPlayLights}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-purple-400/50 hover:text-white"
              >
                <Play className="h-3.5 w-3.5 text-purple-300" />
                Play RGB Pulse
              </button>
            </div>

            <div className="grid grid-cols-4 gap-2">
              {LIGHTBAR_SWATCHES.map((sw) => {
                const active = curHex.toUpperCase() === sw.hex;
                return (
                  <button
                    key={sw.label}
                    type="button"
                    onClick={() => applyLiveColor(sw.hex)}
                    className={`studio-well flex items-center gap-2.5 rounded-2xl px-3 py-2.5 text-left transition ${
                      active ? 'ring-1 ring-teal-400/60 bg-teal-400/10' : 'hover:border-white/20'
                    }`}
                  >
                    <span
                      className="h-4 w-4 shrink-0 rounded-full ring-1 ring-white/25"
                      style={{ backgroundColor: sw.hex }}
                    />
                    <span className="text-xs font-medium text-slate-200">{sw.label}</span>
                  </button>
                );
              })}
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <label className="studio-well flex cursor-pointer items-center justify-between rounded-2xl px-3.5 py-2.5">
                <div className="flex items-center gap-3">
                  <input
                    type="color"
                    value={curHex}
                    onChange={(e) => applyLiveColor(e.target.value)}
                    className="h-8 w-8 cursor-pointer rounded-lg border border-white/15 bg-transparent p-0.5"
                  />
                  <span className="text-xs font-medium text-white">Custom Color</span>
                </div>
                <span className="font-mono-code text-xs text-slate-400">{curHex}</span>
              </label>

              <div className="studio-well space-y-2 rounded-2xl px-3.5 py-2.5 text-xs">
                <div className="flex justify-between">
                  <span className="text-slate-400">Brightness</span>
                  <span className="font-mono-code text-sky-300">{brightness}%</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={brightness}
                  onChange={(e) => applyLiveColor(curHex, Number(e.target.value))}
                  className="studio-slider w-full"
                />
              </div>
            </div>

            <p className="text-[11px] text-slate-500">
              In DS4 / DualSense mode, output reports control a single RGB lightbar channel live. Multi-zone animations, standby sleep, and raise-to-wake require Cyclone 2 XInput or Bluetooth HID mode.
            </p>
          </div>

          <div className="studio-card flex flex-col items-center justify-center rounded-3xl p-4 lg:col-span-5">
            <CycloneSvg
              state={state}
              activeProfile={activeProfile}
              backButtonsSupported={backButtonsSupported}
              className="w-full max-w-[340px]"
            />
            <div className="mt-1 font-mono-code text-[11px] text-slate-500">
              Live Output • {curHex} ({brightness}%)
            </div>
          </div>
        </div>
      </div>
    );
  }

  const safeSlot = Math.max(0, Math.min(4, slot));
  const anim = light.animations[safeSlot] ?? light.animations[0];
  const activeCount = Math.max(1, Math.min(FRAME_COUNT, anim.keyframe_count));
  const safeFrame = Math.min(frameIdx, activeCount - 1);
  const currentFrame = anim.frames[safeFrame];

  const updateAnim = (nextAnim: typeof anim, setActive = false) => {
    const animations = light.animations.map((a, i) => (i === safeSlot ? nextAnim : a));
    onChange(
      {
        ...light,
        active_animation: setActive && safeSlot < 4 ? safeSlot : light.active_animation,
        animations,
      },
      setActive,
      setActive,
    );
  };

  const applyPreset = (name: LightPresetName) => {
    updateAnim(buildPresetAnimation(name, anim.brightness), true);
    setFrameIdx(0);
  };

  const applySolid = () => {
    const c = hexToRgb(solidHex);
    const frames = anim.frames.map((f, i) => (i === 0 ? solidFrame(c) : f));
    updateAnim({ ...anim, keyframe_count: 1, effect_count: 5, frames }, true);
    setFrameIdx(0);
  };

  const swapFrames = (a: number, b: number) => {
    if (a < 0 || b < 0 || a >= activeCount || b >= activeCount) return;
    const frames = anim.frames.map((f) => ({ ...f }));
    const tmp = frames[a];
    frames[a] = frames[b];
    frames[b] = tmp;
    updateAnim({ ...anim, frames });
    setFrameIdx(b);
  };

  const copySlotTo = (targetSlot: number) => {
    const animations = light.animations.map((a, i) =>
      i === targetSlot ? structuredClone(anim) : a,
    );
    onChange(
      {
        ...light,
        active_animation: targetSlot < 4 ? targetSlot : light.active_animation,
        animations,
      },
      true,
      true,
    );
    setSlot(targetSlot);
    setCopyMenuOpen(false);
  };

  // Preview state overriding controller LEDs with the selected keyframe for instant visual feedback
  const previewState: Cyclone2State = {
    ...state,
    leds: {
      home: currentFrame.home,
      lower_left: currentFrame.lower_left,
      lower_right: currentFrame.lower_right,
      upper_left: currentFrame.upper_left,
      upper_right: currentFrame.upper_right,
    },
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-display text-xl font-bold text-white">RGB Lighting &amp; Power</h2>
        <button
          type="button"
          onClick={onResetLight}
          className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-1.5 text-xs font-medium text-slate-300 hover:border-white/25 hover:text-white"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Reset Lighting
        </button>
      </div>

      {/* Top Row: Preset Gallery + Live Preview */}
      <div className="grid gap-5 lg:grid-cols-12">
        <div className="studio-card space-y-4 rounded-3xl p-5 lg:col-span-7">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
              <Sparkles className="h-3.5 w-3.5 text-teal-400" />
              Official Presets
            </div>
            <div className="flex items-center gap-2">
              <input
                type="color"
                value={solidHex}
                onChange={(e) => setSolidHex(e.target.value)}
                className="h-7 w-7 cursor-pointer rounded-lg border border-white/15 bg-transparent p-0.5"
              />
              <button
                type="button"
                onClick={applySolid}
                className="rounded-xl border border-white/10 bg-white/[0.06] px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-teal-400/50 hover:text-white"
              >
                Apply Solid {solidHex.toUpperCase()}
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
            {LIGHT_PRESETS.map((p) => (
              <button
                key={p.name}
                type="button"
                onClick={() => applyPreset(p.name)}
                className="studio-well group flex flex-col gap-2 rounded-2xl p-3 text-left transition hover:border-teal-400/45 hover:bg-white/[0.05]"
              >
                <div
                  className="h-3 w-full rounded-full"
                  style={{
                    background: `linear-gradient(90deg, ${p.swatch.join(', ')})`,
                  }}
                />
                <div>
                  <div className="text-xs font-semibold text-white group-hover:text-teal-200">
                    {p.name}
                  </div>
                  <div className="text-[10px] text-slate-500">{p.desc}</div>
                </div>
              </button>
            ))}
          </div>
        </div>

        <div className="studio-card flex flex-col items-center justify-center rounded-3xl p-4 lg:col-span-5">
          <CycloneSvg
            state={previewState}
            activeProfile={activeProfile}
            backButtonsSupported={backButtonsSupported}
            className="w-full max-w-[340px]"
          />
          <div className="mt-1 font-mono-code text-[11px] text-slate-500">
            Previewing {safeSlot === 4 ? 'Charging' : `Slot ${safeSlot + 1}`} • Frame {safeFrame + 1}/{activeCount}
          </div>
        </div>
      </div>

      {/* Bottom Row: Keyframe & 5-Zone Studio + Power Settings */}
      <div className="grid gap-5 lg:grid-cols-12">
        <div className="studio-card space-y-5 rounded-3xl p-5 lg:col-span-8">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1 rounded-2xl border border-white/[0.08] bg-black/40 p-1 text-xs">
              {[0, 1, 2, 3, 4].map((s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => {
                    setSlot(s);
                    setFrameIdx(0);
                    setCopyMenuOpen(false);
                  }}
                  className={`inline-flex items-center gap-1 rounded-xl px-3 py-1.5 font-semibold transition ${
                    safeSlot === s
                      ? 'bg-teal-400 text-slate-950'
                      : 'text-slate-400 hover:text-white'
                  }`}
                >
                  {s === 4 ? 'Charging' : `Slot ${s + 1}`}
                  {light.active_animation === s && s < 4 && <Star className="h-3 w-3 fill-current" />}
                </button>
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {safeSlot < 4 && light.active_animation !== safeSlot && (
                <button
                  type="button"
                  onClick={() => onChange({ ...light, active_animation: safeSlot }, true, true)}
                  className="rounded-xl border border-teal-400/35 bg-teal-400/10 px-3 py-1.5 text-xs font-medium text-teal-200 hover:bg-teal-400/20"
                >
                  Set Active
                </button>
              )}
              <div className="relative">
                <button
                  type="button"
                  onClick={() => setCopyMenuOpen((v) => !v)}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-white/25"
                >
                  <Copy className="h-3.5 w-3.5 text-slate-400" />
                  Copy Slot
                </button>
                {copyMenuOpen && (
                  <div className="absolute right-0 z-20 mt-1.5 flex gap-1 rounded-xl border border-white/15 bg-[#0e131f] p-1.5 shadow-xl">
                    {[0, 1, 2, 3]
                      .filter((s) => s !== safeSlot)
                      .map((s) => (
                        <button
                          key={s}
                          type="button"
                          onClick={() => copySlotTo(s)}
                          className="rounded-lg bg-white/[0.06] px-2.5 py-1 text-[11px] font-semibold text-slate-200 hover:bg-teal-400/20 hover:text-teal-200"
                        >
                          → S{s + 1}
                        </button>
                      ))}
                  </div>
                )}
              </div>
              <button
                type="button"
                onClick={onPlayLights}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-teal-400/45"
              >
                <Play className="h-3.5 w-3.5 text-teal-300" />
                Play
              </button>
              <button
                type="button"
                onClick={() => onPreviewFrame(safeFrame)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-sky-400/45"
              >
                <Pause className="h-3.5 w-3.5 text-sky-300" />
                Freeze Frame
              </button>
            </div>
          </div>

          {/* Sliders: Keyframes, Speed, Brightness */}
          <div className="grid gap-3 sm:grid-cols-3 text-xs">
            <div className="studio-well space-y-2 rounded-2xl p-3">
              <div className="flex justify-between">
                <span className="text-slate-400">Keyframes</span>
                <span className="font-mono-code text-white">{activeCount}</span>
              </div>
              <input
                type="range"
                min={1}
                max={FRAME_COUNT}
                value={activeCount}
                onChange={(e) => {
                  const nextCount = Number(e.target.value);
                  updateAnim({ ...anim, keyframe_count: nextCount });
                  if (frameIdx >= nextCount) setFrameIdx(nextCount - 1);
                }}
                className="studio-slider w-full"
              />
            </div>

            <div className="studio-well space-y-2 rounded-2xl p-3">
              <div className="flex justify-between">
                <span className="text-slate-400">Speed</span>
                <span className="font-mono-code text-teal-300">{anim.speed}/20</span>
              </div>
              <input
                type="range"
                min={0}
                max={20}
                value={anim.speed}
                onChange={(e) => updateAnim({ ...anim, speed: Number(e.target.value) })}
                className="studio-slider w-full"
              />
            </div>

            <div className="studio-well space-y-2 rounded-2xl p-3">
              <div className="flex justify-between">
                <span className="text-slate-400">Brightness</span>
                <span className="font-mono-code text-sky-300">{anim.brightness}%</span>
              </div>
              <input
                type="range"
                min={0}
                max={100}
                value={anim.brightness}
                onChange={(e) => updateAnim({ ...anim, brightness: Number(e.target.value) })}
                className="studio-slider w-full"
              />
            </div>
          </div>

          {/* Keyframe Filmstrip + Reorder */}
          <div className="flex flex-wrap items-center gap-2">
            {Array.from({ length: activeCount }, (_, i) => {
              const f = anim.frames[i];
              const isSel = i === safeFrame;
              return (
                <button
                  key={i}
                  type="button"
                  onClick={() => setFrameIdx(i)}
                  className={`flex items-center gap-2 rounded-xl border px-3 py-2 text-xs font-semibold transition ${
                    isSel
                      ? 'border-teal-400 bg-teal-400/15 text-white shadow-[0_0_16px_rgba(45,212,191,0.2)]'
                      : 'border-white/[0.07] bg-white/[0.03] text-slate-400 hover:text-white'
                  }`}
                >
                  <span>F{i + 1}</span>
                  <span className="flex -space-x-1">
                    {[f.lower_left, f.home, f.lower_right].map((c, j) => (
                      <span
                        key={j}
                        className="h-3 w-3 rounded-full ring-1 ring-black/70"
                        style={{ backgroundColor: rgbToHex(c) }}
                      />
                    ))}
                  </span>
                </button>
              );
            })}
            {activeCount > 1 && (
              <div className="ml-auto flex items-center gap-1">
                <button
                  type="button"
                  disabled={safeFrame === 0}
                  title="Move frame left"
                  onClick={() => swapFrames(safeFrame, safeFrame - 1)}
                  className="rounded-lg border border-white/10 bg-white/[0.04] p-1.5 text-slate-300 hover:text-white disabled:opacity-30"
                >
                  <ArrowLeft className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  disabled={safeFrame >= activeCount - 1}
                  title="Move frame right"
                  onClick={() => swapFrames(safeFrame, safeFrame + 1)}
                  className="rounded-lg border border-white/10 bg-white/[0.04] p-1.5 text-slate-300 hover:text-white disabled:opacity-30"
                >
                  <ArrowRight className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </div>

          {/* 5-Zone Color Swatches */}
          <div className="grid gap-2.5 sm:grid-cols-2">
            {ZONE_META.map((z) => {
              const hex = rgbToHex(currentFrame[z.key]);
              return (
                <label
                  key={z.key}
                  className="studio-well flex cursor-pointer items-center justify-between rounded-2xl px-3.5 py-2.5 hover:border-white/15"
                >
                  <div className="flex items-center gap-3">
                    <input
                      type="color"
                      value={hex}
                      onChange={(e) => {
                        const rgb = hexToRgb(e.target.value);
                        const frames = anim.frames.map((fr, idx) =>
                          idx === safeFrame ? { ...fr, [z.key]: rgb } : fr,
                        );
                        updateAnim({ ...anim, frames });
                      }}
                      className="h-8 w-8 cursor-pointer rounded-lg border border-white/15 bg-transparent p-0.5"
                    />
                    <div>
                      <div className="text-xs font-medium text-white">{z.label}</div>
                      <div className="text-[10px] text-slate-500">{z.desc}</div>
                    </div>
                  </div>
                  <span className="font-mono-code text-xs text-slate-400">{hex}</span>
                </label>
              );
            })}
          </div>
        </div>

        {/* Power & Sensors Panel */}
        <div className="studio-card space-y-5 rounded-3xl p-5 lg:col-span-4">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
            <Power className="h-3.5 w-3.5 text-amber-300" />
            Power &amp; Wake Behavior
          </div>

          <div className="space-y-2.5 text-xs">
            <div className="text-slate-400">Auto-Sleep Standby Timeout</div>
            <div className="grid grid-cols-5 gap-1.5">
              {STANDBY_PRESETS.map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => onChange({ ...light, standby_minutes: m })}
                  className={`rounded-xl py-2 font-mono-code text-[11px] font-semibold transition ${
                    light.standby_minutes === m
                      ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                      : 'bg-white/[0.04] text-slate-400 hover:text-white'
                  }`}
                >
                  {m === 0 ? 'Off' : `${m}m`}
                </button>
              ))}
            </div>
            <div className="flex items-center gap-3 pt-1">
              <input
                type="range"
                min={0}
                max={60}
                value={light.standby_minutes}
                onChange={(e) => onChange({ ...light, standby_minutes: Number(e.target.value) })}
                className="studio-slider flex-1"
              />
              <span className="w-12 text-right font-mono-code text-slate-200">
                {light.standby_minutes === 0 ? 'Never' : `${light.standby_minutes}m`}
              </span>
            </div>
          </div>

          <div className="space-y-2.5 text-xs">
            <label className="studio-well flex cursor-pointer items-center justify-between rounded-2xl p-3.5">
              <div>
                <div className="font-semibold text-white">Raise-to-Wake</div>
                <div className="text-[10px] text-slate-500">Wake controller when lifted</div>
              </div>
              <input
                type="checkbox"
                checked={light.raise_to_wake}
                onChange={(e) => onChange({ ...light, raise_to_wake: e.target.checked })}
                className="h-4 w-4 accent-teal-400"
              />
            </label>

            <label className="studio-well flex cursor-pointer items-center justify-between rounded-2xl p-3.5">
              <div>
                <div className="font-semibold text-white">Audio-Reactive Mode</div>
                <div className="text-[10px] text-slate-500">Sync LED intensity with audio</div>
              </div>
              <input
                type="checkbox"
                checked={light.audio_reactive}
                onChange={(e) => onChange({ ...light, audio_reactive: e.target.checked })}
                className="h-4 w-4 accent-teal-400"
              />
            </label>

            <label className="studio-well flex cursor-pointer items-center justify-between rounded-2xl p-3.5">
              <div>
                <div className="font-semibold text-white">Profile Indicator LED</div>
                <div className="text-[10px] text-slate-500">Aux LED tint (model-dependent)</div>
              </div>
              <div className="flex items-center gap-2">
                <span className="font-mono-code text-[11px] text-slate-400">
                  {rgbToHex(light.profile_led)}
                </span>
                <input
                  type="color"
                  value={rgbToHex(light.profile_led)}
                  onChange={(e) => onChange({ ...light, profile_led: hexToRgb(e.target.value) })}
                  className="h-7 w-7 cursor-pointer rounded-lg border border-white/15 bg-transparent p-0.5"
                />
              </div>
            </label>
          </div>
        </div>
      </div>
    </div>
  );
}
