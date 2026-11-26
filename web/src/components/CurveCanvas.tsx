import { useEffect, useRef, useState } from 'react';
import type { Curve } from '../lib/types';

interface Props {
  curve: Curve;
  onChange: (next: Curve) => void;
  liveInput?: number; // 0..1 optional live crosshair
  accent?: string;
}

const PRESETS: { id: number; name: string; points: Curve['points'] }[] = [
  { id: 0, name: 'Linear', points: [[0, 0], [64, 64], [128, 128], [192, 192], [255, 255]] },
  { id: 1, name: 'Precision', points: [[0, 0], [64, 34], [128, 92], [192, 168], [255, 255]] },
  { id: 2, name: 'S-Curve', points: [[0, 0], [64, 38], [128, 128], [192, 218], [255, 255]] },
  { id: 3, name: 'Custom', points: [[0, 0], [64, 64], [128, 128], [192, 192], [255, 255]] },
];

export function CurveCanvas({ curve, onChange, liveInput, accent = '#2dd4bf' }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const pad = 18;
  const w = 320;
  const h = 178;

  const toCanvas = (pt: [number, number]) => ({
    x: pad + (pt[0] / 255) * (w - pad * 2),
    y: h - pad - (pt[1] / 255) * (h - pad * 2),
  });

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = w * dpr;
    canvas.height = h * dpr;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, w, h);

    ctx.fillStyle = '#080b12';
    ctx.beginPath();
    ctx.roundRect(0, 0, w, h, 12);
    ctx.fill();

    // Grid
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.1)';
    ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
      const x = pad + (i / 4) * (w - pad * 2);
      const y = pad + (i / 4) * (h - pad * 2);
      ctx.beginPath();
      ctx.moveTo(x, pad);
      ctx.lineTo(x, h - pad);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(pad, y);
      ctx.lineTo(w - pad, y);
      ctx.stroke();
    }

    // Linear diagonal guide
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.22)';
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(pad, h - pad);
    ctx.lineTo(w - pad, pad);
    ctx.stroke();
    ctx.setLineDash([]);

    const pts = curve.points.map(toCanvas);

    // Area gradient under curve
    const grad = ctx.createLinearGradient(0, pad, 0, h - pad);
    grad.addColorStop(0, curve.enabled ? 'rgba(45, 212, 191, 0.28)' : 'rgba(148, 163, 184, 0.12)');
    grad.addColorStop(1, 'rgba(45, 212, 191, 0.0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.moveTo(pts[0].x, h - pad);
    for (const p of pts) ctx.lineTo(p.x, p.y);
    ctx.lineTo(pts[pts.length - 1].x, h - pad);
    ctx.closePath();
    ctx.fill();

    // Live vertical indicator
    if (liveInput !== undefined && liveInput > 0.01) {
      const lx = pad + Math.min(1, liveInput) * (w - pad * 2);
      ctx.strokeStyle = 'rgba(56, 189, 248, 0.5)';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(lx, pad);
      ctx.lineTo(lx, h - pad);
      ctx.stroke();
    }

    // Main curve stroke
    ctx.strokeStyle = curve.enabled ? accent : '#64748b';
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    pts.forEach((p, idx) => (idx === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
    ctx.stroke();

    // Nodes
    pts.forEach((p, idx) => {
      const active = dragIdx === idx;
      ctx.beginPath();
      ctx.arc(p.x, p.y, active ? 6.5 : 5, 0, Math.PI * 2);
      ctx.fillStyle = curve.enabled ? accent : '#94a3b8';
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = '#07090e';
      ctx.stroke();
    });
  }, [curve, dragIdx, liveInput, accent]);

  const getPointerPos = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * w,
      y: ((e.clientY - rect.top) / rect.height) * h,
    };
  };

  const handleDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const pos = getPointerPos(e);
    let bestI = -1;
    let bestD = 26;
    curve.points.forEach((pt, idx) => {
      const cp = toCanvas(pt);
      const d = Math.hypot(cp.x - pos.x, cp.y - pos.y);
      if (d < bestD) {
        bestD = d;
        bestI = idx;
      }
    });
    if (bestI >= 0) {
      e.currentTarget.setPointerCapture(e.pointerId);
      setDragIdx(bestI);
    }
  };

  const handleMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (dragIdx === null) return;
    const pos = getPointerPos(e);
    const nx = Math.round(Math.max(0, Math.min(1, (pos.x - pad) / (w - pad * 2))) * 255);
    const ny = Math.round(Math.max(0, Math.min(1, (h - pad - pos.y) / (h - pad * 2))) * 255);
    const nextPts = curve.points.map((p, i) => (i === dragIdx ? ([nx, ny] as [number, number]) : p)) as Curve['points'];
    onChange({ ...curve, enabled: true, curve_type: 3, points: nextPts });
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-slate-200">
          <input
            type="checkbox"
            checked={curve.enabled}
            onChange={(e) => onChange({ ...curve, enabled: e.target.checked })}
            className="h-3.5 w-3.5 accent-teal-400"
          />
          Custom Response Curve
        </label>
        <div className="flex items-center gap-1 rounded-lg bg-black/30 p-0.5">
          {PRESETS.map((p) => (
            <button
              key={p.id}
              type="button"
              onClick={() =>
                onChange({
                  ...curve,
                  enabled: true,
                  curve_type: p.id,
                  points: p.id === 3 ? curve.points : (structuredClone(p.points) as Curve['points']),
                })
              }
              className={`rounded-md px-2 py-1 text-[11px] font-medium transition ${
                curve.curve_type === p.id
                  ? 'bg-teal-400/20 text-teal-300 ring-1 ring-teal-400/40'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {p.name}
            </button>
          ))}
        </div>
      </div>

      <canvas
        ref={canvasRef}
        onPointerDown={handleDown}
        onPointerMove={handleMove}
        onPointerUp={() => setDragIdx(null)}
        onPointerCancel={() => setDragIdx(null)}
        className="w-full max-w-[340px] cursor-crosshair rounded-xl border border-white/[0.08] touch-none"
        style={{ aspectRatio: `${w} / ${h}` }}
      />

      <div className="flex items-center gap-3 text-xs text-slate-400">
        <span className="w-20 shrink-0">Curvature</span>
        <input
          type="range"
          min={0}
          max={100}
          value={curve.curvature}
          onChange={(e) => onChange({ ...curve, curvature: Number(e.target.value) })}
          className="studio-slider flex-1"
        />
        <span className="w-9 text-right font-mono-code text-slate-200">{curve.curvature}%</span>
      </div>
    </div>
  );
}
