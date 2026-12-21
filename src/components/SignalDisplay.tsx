import { useState } from 'react';
import { Activity, Waves } from 'lucide-react';
import type { AudioTelemetry } from '@/types/audio';
import { Oscilloscope } from './Oscilloscope';

// Reuse the line geometry. Only the envelope responds to input energy.
const ribbon = <svg viewBox="0 0 400 160" preserveAspectRatio="none" aria-hidden="true">
  <defs>
    <linearGradient id="ink">
      <stop stopColor="#ffa069"/><stop offset=".27" stopColor="#ffbb8b"/>
      <stop offset=".53" stopColor="#ff99b4"/><stop offset=".76" stopColor="#96e3ff"/>
      <stop offset="1" stopColor="#60aafa"/>
    </linearGradient>
  </defs>
  <g fill="none" stroke="url(#ink)" strokeWidth=".85" strokeOpacity=".62">
    {Array.from({length:38},(_,i) => {
      const t = i/37;
      return <path key={i} d={`M0 80 C70 ${110-45*t} 82 ${-83+195*t} 171 ${70+32*t}
        S260 ${160-224*t} 322 ${83-10*t} Q360 ${60+50*t} 400 80`}/>;
    })}
  </g>
</svg>;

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
  return <div className="signal-display">
    {scope ? <Oscilloscope waveform={t.waveform} active={t.micActive} muted={muted}
      monitoring={t.monitoring} phoneConnected={t.voiceSource === 'phone' && t.phoneMicConnected}/>
      : <div className="ribbon" style={{transform: `scaleY(${live ? 0.58 + t.inputLevel*0.34 : 0.68})`, opacity:live ? 1 : 0.55}}>{ribbon}</div>}
    <button className="mode" onClick={changeDisplay} title={label} aria-label={label}>
      {scope ? <Waves size={15}/> : <Activity size={15}/>}
    </button>
  </div>;
}
