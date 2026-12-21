import { Mic, Radio, Smartphone, Speaker, Square } from 'lucide-react';
import type { AudioTelemetry, VoiceStatus } from '@/types/audio';

interface StatusBarProps {
  appInput?: string | null;
  hostName: string;
  selectedInput?: string;
  voice: VoiceStatus;
  telemetry: AudioTelemetry;
  onStopAllClips: () => void;
}

export function StatusBar({
  appInput, hostName, selectedInput,
  voice,
  telemetry,
  onStopAllClips,
}: StatusBarProps) {
  const input = telemetry.micActive ? voice.inputDeviceName ?? selectedInput : selectedInput;
  const rateKhz = ((voice.outputSampleRate || voice.inputSampleRate || 48000) / 1000).toFixed(1);
  const playingCount = telemetry.activeClips.length;

  return (
    <footer className="statusbar">
      <div className="statusbar-group">
        <span style={{ color: 'var(--text-secondary)' }}>
          {hostName} · {rateKhz} kHz
        </span>

        {telemetry.voiceSource === 'phone' ? (
          <span className="status-item" style={{ color: 'var(--accent)' }}>
            <Smartphone size={11} />
            <span>{telemetry.phoneMicConnected ? telemetry.phoneMicDevice ?? 'Phone mic' : 'Phone disconnected'}</span>
          </span>
        ) : (
          <span className="status-item" title={input ?? 'No input'}>
            <Mic size={11} />
            <span>{input ?? 'No Input'}</span>
          </span>
        )}

        <span className="status-item" title={voice.outputDeviceName ?? 'No output'}>
          <Speaker size={11} />
          <span>{voice.outputDeviceName ?? 'No Output'}</span>
        </span>

        {telemetry.virtualMicEnabled && appInput && (
          <span
            className="status-item"
            style={{ color: 'var(--sage)' }}
            title={appInput}
          >
            <Radio size={11} />
            <span>{appInput}</span>
          </span>
        )}
      </div>

      <div className="statusbar-group">
        {playingCount > 0 ? (
          <button className="status-stop-btn" onClick={onStopAllClips}>
            <Square size={9} fill="currentColor" />
            <span>Stop all ({playingCount})</span>
          </button>
        ) : (
          <span>{telemetry.voiceSource === 'phone' && !telemetry.micActive ? 'Voice paused' : telemetry.voiceSource === 'phone' && telemetry.phoneMuted ? 'Muted on phone' : !telemetry.micActive ? 'Mic off' : telemetry.micMuted ? 'Mic muted' : 'Mic active'}</span>
        )}
      </div>
    </footer>
  );
}
