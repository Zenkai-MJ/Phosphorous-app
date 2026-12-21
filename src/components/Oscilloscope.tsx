import { useEffect, useRef } from 'react';

interface OscilloscopeProps {
  waveform: number[];
  active: boolean;
  muted: boolean;
  monitoring: boolean;
  phoneConnected?: boolean;
}

export function Oscilloscope({
  waveform,
  active,
  muted,
  monitoring,
  phoneConnected = false,
}: OscilloscopeProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));

    if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
      canvas.width = w * dpr;
      canvas.height = h * dpr;
    }

    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, w, h);

    // Subtle baseline
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.06)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, h / 2);
    ctx.lineTo(w, h / 2);
    ctx.stroke();

    const points = waveform.length > 1 ? waveform : new Array(48).fill(0);
    const stepX = w / (points.length - 1);
    const midY = h / 2;
    const amp = h * 0.4;

    const strokeColor = muted
      ? '#f28b82'
      : phoneConnected || monitoring
        ? '#a8c7fa'
        : active
          ? '#81c995'
          : '#5f6368';

    ctx.beginPath();
    for (let i = 0; i < points.length; i++) {
      const x = i * stepX;
      const sample = active && !muted ? points[i] : 0;
      const y = midY - Math.max(-1, Math.min(1, sample)) * amp;
      if (i === 0) {
        ctx.moveTo(x, y);
      } else {
        const prevX = (i - 1) * stepX;
        const prevSample = active && !muted ? points[i - 1] : 0;
        const prevY = midY - Math.max(-1, Math.min(1, prevSample)) * amp;
        const cx = (prevX + x) / 2;
        ctx.quadraticCurveTo(prevX, prevY, cx, (prevY + y) / 2);
      }
    }

    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = active && !muted ? 2 : 1.3;
    ctx.lineCap = 'round';
    ctx.stroke();

    ctx.restore();
  }, [waveform, active, muted, monitoring, phoneConnected]);

  const tagClass = muted
    ? 'scope-tag muted'
    : phoneConnected || monitoring
      ? 'scope-tag blue'
      : active
        ? 'scope-tag live'
        : 'scope-tag';

  const label = !active ? 'Standby' : muted
    ? 'Muted'
    : phoneConnected
      ? 'Phone mic live'
      : monitoring
        ? 'Monitoring'
        : active
          ? 'PC mic live'
          : 'Standby';

  return (
    <div className="scope-frame">
      <canvas ref={canvasRef} className="scope-canvas" />
      <div className={tagClass}>
        <span
          className={`signal-dot ${
            muted ? 'danger' : phoneConnected || monitoring ? 'blue' : active ? 'active' : ''
          }`}
        />
        <span>{label}</span>
      </div>
    </div>
  );
}
