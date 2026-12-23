import { useEffect, useRef, useState } from 'react';
import { Activity, Waves } from 'lucide-react';
import type { AudioTelemetry } from '@/types/audio';
import { Oscilloscope } from './Oscilloscope';

// Three envelopes with progressively longer releases make speech travel
// across the display. A steady level (including silence) needs no frame loop.
function Ribbon({ level, live }: { level: number; live: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const update = useRef<(level: number, live: boolean) => void>(() => {});

  useEffect(() => {
    const node = canvas.current!;
    const ctx = node.getContext('2d');
    if (!ctx) return;
    const reduce = matchMedia('(prefers-reduced-motion: reduce)');
    let target = 0, front = 0, middle = 0, tail = 0;
    let frame = 0, last = 0;

    function draw(c: CanvasRenderingContext2D) {
      c.clearRect(0, 0, 400, 160);
      const ink = c.createLinearGradient(0, 0, 400, 0);
      const light = document.documentElement.classList.contains('light');
      ink.addColorStop(0, light ? '#137760' : '#86e5bc');
      ink.addColorStop(.28, light ? '#008374' : '#a4ffe0');
      ink.addColorStop(.57, light ? '#225798' : '#93ceff');
      ink.addColorStop(.84, light ? '#c44d32' : '#ffb798');
      ink.addColorStop(1, light ? '#ac6214' : '#ffcf94');
      c.strokeStyle = ink;
      c.lineWidth = .9;
      const a = 10 + 99 * front, b = 9 + 85 * middle, d = 6 + 65 * tail;
      for (let i = 0; i < 34; i++) {
        const t = i / 33;
        c.globalAlpha = i === 0 || i === 33 ? .93 : .35;
        c.beginPath();
        c.moveTo(0, 80);
        // Match each tangent across the seams, even on abrupt level changes.
        const first = 80 + a * (.28 - .49*t);
        const second = 80 + b * (.13 - .29*t);
        const rise = a * (1.45*t - 1.01);
        const fall = b * (1.43*t - .77);
        c.bezierCurveTo(55, 80 + a * (.52 - .88*t), 98, first + rise, 151, first);
        c.bezierCurveTo(204, first - rise, 232, second + fall, 275, second);
        c.bezierCurveTo(318, second - fall, 348, 80 + d * (1.63*t - .98), 400, 80);
        c.stroke();
      }
    }

    const tick = (now: number) => {
      frame = 0;
      const dt = Math.min(64, now - last);
      last = now;
      const follow = (from: number, to: number, ms: number) => to + (from - to) * Math.exp(-dt/ms);
      front = follow(front, target, front < target ? 38 : 145);
      middle = follow(middle, front, 72);
      tail = follow(tail, middle, 98);
      if (Math.max(Math.abs(front-target), Math.abs(middle-target), Math.abs(tail-target)) > .003) {
        frame = requestAnimationFrame(tick);
      } else front = middle = tail = target;
      draw(ctx);
    };
    const settle = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      front = middle = tail = target;
      draw(ctx);
    };
    update.current = (value, active) => {
      const next = active ? Math.min(1, Math.max(0, value)) : 0;
      if (next === target && (active || !frame)) return;
      target = next;
      if (!active || reduce.matches) settle();
      else if (!frame) {
        last = performance.now();
        frame = requestAnimationFrame(tick);
      }
    };
    const observer = new ResizeObserver(() => {
      node.width = Math.round(node.clientWidth * devicePixelRatio);
      node.height = Math.round(node.clientHeight * devicePixelRatio);
      ctx.setTransform(node.width / 400, 0, 0, node.height / 160, 0, 0);
      draw(ctx);
    });
    observer.observe(node);
    const theme = new MutationObserver(() => draw(ctx));
    theme.observe(document.documentElement, { attributes:true, attributeFilter:['class'] });
    reduce.addEventListener('change', settle);
    return () => {
      observer.disconnect();
      theme.disconnect();
      cancelAnimationFrame(frame);
      reduce.removeEventListener('change', settle);
    };
  }, []);
  useEffect(() => update.current(level, live), [level, live]);
  return <canvas ref={canvas} className="ribbon" aria-hidden="true"/>;
}

export function SignalDisplay({ telemetry: t }: { telemetry: AudioTelemetry }) {
  const [scope, setScope] = useState(() => {
    try { return localStorage.getItem('studio.scope') === 'true'; } catch { return false; }
  });
  function changeDisplay() {
    setScope(!scope);
    try { localStorage.setItem('studio.scope', String(!scope)); } catch { /* Session only */ }
  }
  const muted = t.micMuted || (t.voiceSource === 'phone' && t.phoneMuted);
  const live = t.micActive && !muted;
  const label = scope ? 'Show level artwork' : 'Show waveform';
  return <div className="signal-display" data-state={!t.micActive ? 'idle' : muted ? 'muted' : 'live'}>
    {scope ? <Oscilloscope waveform={t.waveform} active={t.micActive} muted={muted}
      monitoring={t.monitoring} phoneConnected={t.voiceSource === 'phone' && t.phoneMicConnected}/>
      : <Ribbon level={t.inputLevel} live={live}/>}
    <button className="mode" onClick={changeDisplay} title={label} aria-label={label}>
      {scope ? <Waves size={15}/> : <Activity size={15}/>}
    </button>
  </div>;
}
