import { ArrowUpRight, Mic, MicOff, Power, Smartphone, Square } from 'lucide-react';
import { PrecisionSlider } from '@/components/PrecisionSlider';
import type { usePhosphorous } from '@/hooks/usePhosphorous';
import type { NavSection } from '@/types/audio';

export function HomeView({ app, navigate }: {
  app: ReturnType<typeof usePhosphorous>;
  navigate: (section: NavSection) => void;
}) {
  const { telemetry: t, voice, devices, loading } = app;
  const phone = t.voiceSource === 'phone';
  const source = phone ? 'Phone mic' : 'PC mic';
  const noInput = !phone && !devices.inputs.length && !t.micActive;
  const checkPhone = phone && (!t.phoneMicConnected || !t.micActive);
  const mutedOnPhone = phone && t.phoneMuted;
  const muted = t.micMuted || mutedOnPhone;
  const live = !loading && !checkPhone && t.micActive && !muted && voice.micVolume > 0;

  const status = loading ? 'Starting…' : noInput ? 'No microphone found'
    : checkPhone ? (t.phoneMicConnected ? 'Waiting for phone audio' : 'Phone disconnected')
    : !t.micActive ? 'PC mic is off'
    : mutedOnPhone ? (t.micMuted ? 'Muted here and on your phone' : 'Unmute on your phone')
    : t.micMuted ? source + ' muted'
    : !voice.micVolume ? 'Mic volume is at zero'
    : source + (t.virtualMicEnabled ? ' · Sending to virtual mic' : ' on · Virtual mic off');

  const label = loading ? 'Starting…' : noInput ? 'Find a mic'
    : checkPhone ? (t.phoneMicConnected ? 'Check phone' : 'Connect phone')
    : !t.micActive ? 'Turn on mic'
    : (t.micMuted ? 'Unmute' : 'Mute') + (mutedOnPhone ? ' here' : '');
  const Icon = checkPhone ? Smartphone : !t.micActive ? Power : muted ? MicOff : Mic;
  const action = noInput ? () => navigate('voice') : checkPhone ? () => navigate('phone-mic')
    : t.micActive ? app.toggleMute : app.toggleMic;
  const level = live ? Math.min(1, Math.sqrt(Math.max(0, t.inputLevel))) : 0;
  const clips = t.activeClips.length;

  return <section className="home" data-tone={live ? 'live' : muted && t.micActive && !checkPhone ? 'muted' : 'idle'}>
    <h1>Phosphorous</h1>
    <div className="home-dial">
      <svg viewBox="0 0 240 240" aria-hidden="true">
        <circle cx="120" cy="120" r="108" pathLength="96" />
        <circle cx="120" cy="120" r="108" pathLength="96" style={{clipPath:'inset(' + (100 - level * 100) + '% 0 0)'}} />
      </svg>
      <button className="home-mic" onClick={action} disabled={loading} aria-describedby="home-status">
        <Icon strokeWidth={1.45} aria-hidden="true"/>{label}
      </button>
    </div>
    <div className="home-state">
      <span id="home-status" role="status"><i/>{status}</span>
      {live && !t.virtualMicEnabled && <button onClick={() => navigate('dashboard')}>Open Studio <ArrowUpRight size={14}/></button>}
    </div>
    <div className="home-volume">
      <PrecisionSlider percentOnly label="Mic volume" accent="sage" value={voice.micVolume}
        disabled={loading} onChange={app.setMicVolume}/>
      <div className="home-scale" aria-hidden="true"><span>0%</span><span>100%</span><span>200%</span></div>
    </div>
    {clips > 0 && <button className="btn home-stop" onClick={app.stopAllClips}>
      <Square size={12} fill="currentColor"/> Stop all clips ({clips})
    </button>}
  </section>;
}
