import { useEffect } from 'react';
import { ArrowUpRight, AudioLines, Headphones, Mic, MicOff, Play, Plus, Power,
  Radio, RefreshCw, SlidersHorizontal, Smartphone, Square, Upload } from 'lucide-react';
import { PrecisionSlider } from '@/components/PrecisionSlider';
import { LevelMeter } from '@/components/LevelMeter';
import { SignalDisplay } from '@/components/SignalDisplay';
import { formatDuration } from '@/services/audioApi';
import type { usePhosphorous } from '@/hooks/usePhosphorous';
import type { AudioDeviceInfo, SoundClip, NavSection } from '@/types/audio';

type Studio = ReturnType<typeof usePhosphorous>;

function Device({ devices, value, label, select }: {
  devices: AudioDeviceInfo[]; value: string | null; label: string; select: (id: string) => void;
}) {
  const current = devices.find(d => d.id === value) ?? devices.find(d => d.isDefault) ?? devices[0];
  return <select className="select-field" aria-label={label} title={current?.name}
    value={current?.id ?? ''} disabled={!current} onChange={e => select(e.target.value)}>
    {!current && <option value="">No {label.toLowerCase()}</option>}
    {devices.map(d => <option key={d.id} value={d.id}>{d.name}</option>)}
  </select>;
}

function QuickPads({ app, pads }: { app: Studio; pads: SoundClip[] }) {
  const { telemetry, playClip, stopClip } = app;
  useEffect(() => {
    const keydown = (e: KeyboardEvent) => {
      if (e.repeat || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey ||
        (e.target instanceof HTMLElement && e.target.closest('input,select,textarea,[contenteditable]'))) return;
      const clip = pads[Number(e.key)-1];
      if (!clip) return;
      e.preventDefault();
      void (telemetry.activeClips.some(p => p.clipId === clip.id) ? stopClip : playClip)(clip.id);
    };
    window.addEventListener('keydown', keydown);
    return () => window.removeEventListener('keydown', keydown);
  }, [pads, telemetry.activeClips, playClip, stopClip]);

  if (!pads.length) return <div className="empty-pads"><button className="drop-pad" onClick={app.openImportDialog} disabled={app.importing}>
    <Upload size={19}/><span>{app.importing ? 'Importing…' : 'Drop audio here or browse files'}</span>
    <small>WAV, MP3, OGG, FLAC, M4A, AAC</small>
  </button>
    <button className="drop-pad starters" onClick={app.addStarterSounds} disabled={app.importing || app.loading}>
      <AudioLines size={20}/><span>Add starter sounds</span>
      <small>Four original chimes and beats</small>
    </button>
  </div>;
  return <div className="pad-bank">
    {pads.map((c,i) => {
      const active = telemetry.activeClips.find(p => p.clipId === c.id);
      const Icon = active ? Square : Play;
      return <button key={c.id} className="studio-pad" style={{'--pad-ink': c.accentColor} as React.CSSProperties} aria-pressed={!!active}
        title={c.name} aria-label={`${active ? 'Stop' : 'Play'} ${c.name}`} aria-keyshortcuts={String(i+1)}
        onClick={() => (active ? stopClip : playClip)(c.id)}>
        <span className="pad-line"><Icon size={12} fill="currentColor"/><b>{c.name}</b><kbd>{i+1}</kbd></span>
        <span className="mini-wave">
          {c.waveform.map((amp,n) => <i key={n} style={{height: Math.max(6,amp*100)+'%',
            opacity: !active || n/c.waveform.length <= active.progress ? 1 : 0.24}}/>)}
        </span>
        <span className="pad-line"><small>{c.category}</small><code>{formatDuration(active?.positionSecs ?? c.durationSecs)}</code></span>
      </button>;
    })}
    {pads.length < 4 && <button className="drop-pad" onClick={app.openImportDialog} disabled={app.importing}><Plus size={18}/>Add clip</button>}
  </div>;
}

export function DashboardView({ app, pads, navigate }: {
  app: Studio; pads: SoundClip[]; navigate: (section: NavSection) => void;
}) {
  const { devices, voice, settings, telemetry: t, virtualMic } = app;
  const phone = t.voiceSource === 'phone';
  const ready = phone ? t.phoneMicConnected : !!devices.inputs.length;
  const phoneMuted = phone && t.phoneMuted;
  const live = ready && t.micActive && !t.micMuted && !phoneMuted;
  const status = phone && !ready ? 'Phone disconnected' : phone && !t.micActive ? 'Waiting for audio'
    : !ready ? 'No PC mic' : !t.micActive ? 'Standby' : phoneMuted ? 'Muted on phone'
    : t.micMuted ? 'Mic muted' : !voice.micVolume ? 'Mic gain at zero' : phone ? 'Phone live' : 'PC mic live';
  const sendingVoice = live && voice.micVolume > 0;
  const send = !t.virtualMicEnabled ? 'Off' : sendingVoice
    ? (phone ? 'Phone mic' : 'PC mic') + (t.sendingClips ? ' + clips' : '')
    : t.sendingClips ? 'Clips only' : 'Idle · clips ready';
  const sending = t.virtualMicEnabled && (sendingVoice || t.sendingClips);
  const listening = sendingVoice && t.monitoring && voice.outputVolume > 0;
  const tone = !ready || (phone && !t.micActive) ? 'warning' : !t.micActive ? 'idle'
    : phoneMuted || t.micMuted ? 'muted' : !voice.micVolume ? 'warning' : 'live';
  const Source = phone ? Smartphone : Mic;
  return <div className="workspace studio">
    <div className="page-head">
      <div className="cluster">
        <h1 className="page-title">Studio</h1>
        <span className="live-tag" data-tone={app.loading ? 'idle' : tone} role="status"><i className="signal-dot"/>
          {app.loading ? 'Starting' : status}
        </span>
      </div>
      <div className="page-actions">
        <button className="btn" onClick={app.refreshDevices} title="Refresh devices" aria-label="Refresh devices"><RefreshCw size={14}/></button>
        <button className="btn btn-primary" onClick={app.openImportDialog} disabled={app.importing}><Plus size={16}/>Import clips</button>
      </div>
    </div>
    <div className="patch" data-input={sendingVoice} data-monitor={listening}
      data-flow={sendingVoice && t.inputLevel > .025}>
      <section className="module source">
        <i className="wire" aria-hidden="true"/>
        <h2><Source/>{phone ? 'Phone mic' : 'Microphone'}
          {phone ? <button className="icon-btn" onClick={() => navigate('phone-mic')} aria-label="Phone settings"><ArrowUpRight/></button> :
          <button className="icon-btn" aria-pressed={t.micActive} aria-label={t.micActive ? 'Disable microphone' : 'Enable microphone'}
            title={t.micActive ? 'Stop capture, monitoring and virtual mic routing' : 'Enable microphone'} disabled={!ready && !t.micActive} onClick={app.toggleMic}><Power/></button>}
        </h2>
        {phone ? <button className="btn" onClick={() => app.setVoiceSource('hardware')} disabled={!devices.inputs.length}>Switch to PC mic</button> :
          <Device label="Input device" devices={devices.inputs} value={settings.inputDeviceId ?? voice.inputDeviceId} select={app.selectInputDevice}/>}
        <PrecisionSlider label="Mic gain" value={voice.micVolume} onChange={app.setMicVolume} accent="sage"/>
        {!ready || (phone && !t.micActive) ? <button className="btn" onClick={() => navigate('phone-mic')}>
          <Smartphone size={14}/>{!phone ? 'Connect phone' : ready ? 'Check phone' : 'Reconnect phone'}
        </button>
          : !t.micActive ? <button className="btn btn-primary" onClick={app.toggleMic}>Enable mic</button>
          : <button className={`btn ${t.micMuted ? 'btn-danger' : ''}`} onClick={app.toggleMute}>
            {t.micMuted ? <Mic size={15}/> : <MicOff size={15}/>}{t.micMuted ? 'Unmute' : 'Mute'}{phoneMuted && ' in Studio'}</button>}
      </section>
      <section className="module signal">
        <h2><AudioLines/>Voice signal<button className="icon-btn" onClick={() => navigate('voice')} title="Voice controls" aria-label="Voice controls"><SlidersHorizontal/></button></h2>
        <SignalDisplay telemetry={t}/>
        <LevelMeter label="Input level" db={t.inputDb} level={t.inputLevel} clipping={t.clipping} inactive={!live}/>
      </section>
      <section className="module output">
        <i className="wire" aria-hidden="true"/>
        <h2><Headphones/>Local output
          <button className="icon-btn" onClick={() => navigate('settings')} title="Audio settings" aria-label="Audio settings"><ArrowUpRight/></button>
        </h2>
        <Device label="Output device" devices={devices.outputs} value={settings.outputDeviceId ?? voice.outputDeviceId} select={app.selectOutputDevice}/>
        <PrecisionSlider label="Monitor gain" value={voice.outputVolume} onChange={app.setOutputVolume}/>
        <button className={`btn ${t.monitoring ? 'btn-tonal' : ''}`} aria-pressed={t.monitoring}
          disabled={!t.monitoring && (!devices.outputs.length || !t.micActive)} onClick={app.toggleMonitoring}
          title="Hear your microphone through headphones"><Headphones size={15}/>{t.monitoring ? 'Stop monitoring' : 'Monitor'}</button>
      </section>
    </div>
    <div className="routing" data-sending={sending}>
      <Radio size={17}/><strong>Virtual mic</strong>
      <span title={virtualMic?.captureDeviceName ?? undefined}>{virtualMic?.driverInstalled
        ? `App input · ${virtualMic.captureDeviceName ?? 'Phosphorous Virtual Mic'}`
        : 'Route your voice and clips to other apps'}</span>
      {virtualMic?.driverInstalled && <div className="send-status" role="status" aria-label="Virtual mic output">
        <i className="signal-dot"/>
        {sending ? 'Sending · ' : ''}{send}
      </div>}
      {virtualMic?.driverInstalled ? <button role="switch" aria-checked={t.virtualMicEnabled} aria-label="Virtual microphone" className={`switch ${t.virtualMicEnabled ? 'on' : ''}`} onClick={app.toggleVirtualMic}/>
      : <button className="btn btn-sm" onClick={() => navigate('settings')}>Set up VMic <ArrowUpRight size={13}/></button>}
    </div>
    <section className="bank">
      <div className="section-row-head"><h2>Quick pads</h2>
        <button className="btn btn-ghost btn-sm" onClick={() => navigate('soundboard')}>Soundboard <ArrowUpRight size={14}/></button>
      </div>
      <QuickPads app={app} pads={pads}/>
    </section>
  </div>;
}
