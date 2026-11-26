import { useEffect, useRef } from 'react';

interface Props {
  label: string;
  mappedX: number;
  mappedY: number;
  physX: number;
  physY: number;
  deadzoneStart: number;
  deadzoneEnd: number;
  rawSquare: boolean;
  accent?: string;
  size?: number;
}

export function StickRadar({
  label,
  mappedX,
  mappedY,
  physX,
  physY,
  deadzoneStart,
  deadzoneEnd,
  rawSquare,
  accent = '#2dd4bf',
  size = 188,
}: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = size * dpr;
    canvas.height = size * dpr;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, size, size);

    const cx = size / 2;
    const cy = size / 2;
    const r = size * 0.42;

    // Background well
    ctx.fillStyle = '#080b12';
    ctx.beginPath();
    ctx.roundRect(0, 0, size, size, 14);
    ctx.fill();

    // Subtle concentric rings
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.1)';
    ctx.lineWidth = 1;
    for (const frac of [0.25, 0.5, 0.75]) {
      ctx.beginPath();
      ctx.arc(cx, cy, r * frac, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Crosshairs
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.14)';
    ctx.beginPath();
    ctx.moveTo(cx - r, cy);
    ctx.lineTo(cx + r, cy);
    ctx.moveTo(cx, cy - r);
    ctx.lineTo(cx, cy + r);
    ctx.stroke();

    // Outer boundary (Radial circle or Raw square)
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.22)';
    ctx.lineWidth = 1.5;
    if (rawSquare) {
      ctx.beginPath();
      ctx.roundRect(cx - r, cy - r, r * 2, r * 2, 6);
      ctx.stroke();
    } else {
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Outer active limit ring
    const endR = r * (deadzoneEnd / 100);
    if (deadzoneEnd < 100) {
      ctx.strokeStyle = 'rgba(56, 189, 248, 0.45)';
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.arc(cx, cy, endR, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Inner deadzone shaded disk
    const dzR = r * (deadzoneStart / 100);
    if (dzR > 1) {
      ctx.fillStyle = 'rgba(251, 191, 36, 0.12)';
      ctx.beginPath();
      ctx.arc(cx, cy, dzR, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = 'rgba(251, 191, 36, 0.7)';
      ctx.lineWidth = 1.2;
      ctx.stroke();
    }

    // Physical position hollow ring
    const px = cx + physX * r;
    const py = cy + physY * r;
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.65)';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(px, py, 6, 0, Math.PI * 2);
    ctx.stroke();

    // Mapped position glowing dot + vector line
    const mx = cx + mappedX * r;
    const my = cy + mappedY * r;
    ctx.strokeStyle = accent;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(mx, my);
    ctx.stroke();

    ctx.shadowColor = accent;
    ctx.shadowBlur = 12;
    ctx.fillStyle = accent;
    ctx.beginPath();
    ctx.arc(mx, my, 5.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.shadowBlur = 0;

    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }, [mappedX, mappedY, physX, physY, deadzoneStart, deadzoneEnd, rawSquare, accent, size]);

  return (
    <div className="flex flex-col items-center gap-2">
      <div className="flex w-full items-center justify-between text-xs">
        <span className="font-medium text-slate-300">{label}</span>
        <span className="rounded-md bg-white/5 px-1.5 py-0.5 font-mono-code text-[10px] text-slate-400">
          {rawSquare ? 'RAW' : 'RADIAL'}
        </span>
      </div>
      <canvas
        ref={canvasRef}
        style={{ width: size, height: size }}
        className="rounded-xl border border-white/[0.08]"
      />
      <div className="font-mono-code text-[11px] text-slate-400">
        X <span className="text-slate-200">{mappedX >= 0 ? `+${mappedX.toFixed(2)}` : mappedX.toFixed(2)}</span>
        <span className="mx-2 text-slate-600">•</span>
        Y <span className="text-slate-200">{mappedY >= 0 ? `+${mappedY.toFixed(2)}` : mappedY.toFixed(2)}</span>
      </div>
    </div>
  );
}
