import {
  AlertTriangle,
  Circle,
  Download,
  Headphones,
  Mic,
  MicOff,
  Play,
  Power,
  Radio,
  RefreshCw,
  Smartphone,
  Sparkles,
  Square,
  Volume2,
} from 'lucide-react';
import { LevelMeter } from '@/components/LevelMeter';
import { Oscilloscope } from '@/components/Oscilloscope';
import { PrecisionSlider } from '@/components/PrecisionSlider';
import type {
  AppSettings,
  AudioDeviceList,
  AudioTelemetry,
  VirtualMicState,
  VoiceStatus,
} from '@/types/audio';

interface VoiceViewProps {
  devices: AudioDeviceList;
  settings: AppSettings;
  voice: VoiceStatus;
  virtualMic: VirtualMicState | null;
  telemetry: AudioTelemetry;
  onRefreshDevices: () => void;
  onSelectInput: (id: string) => void;
  onSelectOutput: (id: string) => void;
  onSelectVirtualMic: (id: string | null) => void;
  onToggleVirtualMic: () => void;
  onSetVoiceSource: (source: 'hardware' | 'phone') => void;
  onInstallVirtualMic: () => void;
  onBrandVirtualMic: () => void;
  onToggleMic: () => void;
  onToggleMute: () => void;
  onToggleMonitoring: () => void;
  onMicVolumeChange: (v: number) => void;
  onOutputVolumeChange: (v: number) => void;
  onToggleTestRecord: () => void;
  onToggleTestPlayback: () => void;
}

export function VoiceView({
  devices,
  settings,
  voice,
  virtualMic,
  telemetry,
  onRefreshDevices,
  onSelectInput,
  onSelectOutput,
  onSelectVirtualMic,
  onToggleVirtualMic,
  onSetVoiceSource,
  onInstallVirtualMic,
  onBrandVirtualMic,
  onToggleMic,
  onToggleMute,
  onToggleMonitoring,
  onMicVolumeChange,
  onOutputVolumeChange,
  onToggleTestRecord,
  onToggleTestPlayback,
}: VoiceViewProps) {
  const currentInputId =
    settings.inputDeviceId ?? voice.inputDeviceId ?? devices.inputs[0]?.id ?? '';
  const currentOutputId =
    settings.outputDeviceId ?? voice.outputDeviceId ?? devices.outputs[0]?.id ?? '';
  const currentVirtualId =
    settings.virtualMicDeviceId ??
    voice.virtualMicDeviceId ??
    virtualMic?.renderDeviceId ??
    '';

  const activeSource = telemetry.voiceSource === 'phone' ? 'phone' : 'hardware';
  const hasMic = activeSource === 'phone' ? telemetry.phoneMicConnected : devices.inputs.length > 0;
  const hasOutput = devices.outputs.length > 0;
  const driverInstalled = Boolean(virtualMic?.driverInstalled);
  const captureName = virtualMic?.captureDeviceName ?? 'Phosphorous Virtual Mic';

  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Voice</h1>
        </div>
        <div className="page-actions">
          <button className="btn btn-sm btn-ghost" onClick={onRefreshDevices}>
            <RefreshCw size={14} />
            <span>Refresh</span>
          </button>
          <button
            className={`btn btn-sm ${telemetry.micMuted ? 'btn-danger' : ''}`}
            onClick={onToggleMute}
            disabled={!telemetry.micActive}
          >
            {telemetry.micMuted ? <MicOff size={14} /> : <Mic size={14} />}
            <span>{telemetry.micMuted ? 'Unmute' : 'Mute'}</span>
          </button>
          <button
            className={`btn btn-sm ${telemetry.micActive ? 'btn-sage' : 'btn-primary'}`}
            onClick={onToggleMic}
            disabled={!hasMic || activeSource === 'phone'}
          >
            <Power size={14} />
            <span>{telemetry.micActive ? 'Mic Active' : 'Enable Mic'}</span>
          </button>
        </div>
      </div>

      {(!hasMic || voice.lastError) && (
        <div
          className="surface-tight"
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 10,
            fontSize: 12.5,
            color: 'var(--amber)',
          }}
        >
          <AlertTriangle size={16} />
          <span>
            {!hasMic
              ? 'No microphone detected. Connect a mic, or use Phone mic.'
              : voice.lastError}
          </span>
        </div>
      )}

      {/* Waveform & Meters */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <Oscilloscope
          waveform={telemetry.waveform}
          active={telemetry.micActive}
          muted={telemetry.micMuted}
          monitoring={telemetry.monitoring}
          phoneConnected={activeSource === 'phone' && telemetry.phoneMicConnected}
        />

        <div className="cols-2">
          <LevelMeter
            label={telemetry.virtualMicEnabled ? "Mic signal · sent to virtual mic" : "Input signal"}
            level={telemetry.inputLevel}
            db={telemetry.inputDb}
            clipping={telemetry.clipping}
            inactive={!telemetry.micActive || telemetry.micMuted}
          />
          <LevelMeter
            label={telemetry.testPlaying ? "Test playback" : "Monitor level"}
            level={telemetry.outputLevel}
            db={telemetry.outputDb}
            clipping={telemetry.clipping}
            inactive={(!telemetry.monitoring || !telemetry.micActive || telemetry.micMuted) && !telemetry.testPlaying}
          />
        </div>
      </div>

      {/* Levels & Voice Source | Playback Test & Virtual Mic */}
      <div className="cols-2">
        <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
          <div className="section-row-head" style={{ marginBottom: 0 }}>
            <span className="section-title">Voice source &amp; levels</span>
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                className={`cat-pill ${activeSource === 'hardware' ? 'active' : ''}`}
                onClick={() => onSetVoiceSource('hardware')}
              >
                <Mic size={11} style={{ marginRight: 5, verticalAlign: 'middle' }} />
                PC Mic
              </button>
              <button
                className={`cat-pill ${activeSource === 'phone' ? 'active' : ''}`}
                disabled={!telemetry.phoneMicConnected} title={telemetry.phoneMicConnected ? 'Use phone' : 'Connect a phone in Phone mic first'}
                onClick={() => onSetVoiceSource('phone')}
              >
                <Smartphone size={11} style={{ marginRight: 5, verticalAlign: 'middle' }} />
                Phone
              </button>
            </div>
          </div>

          <PrecisionSlider
            label="Microphone volume"
            icon={<Mic size={13} style={{ color: 'var(--accent)' }} />}
            value={voice.micVolume}
            min={0}
            max={2}
            defaultValue={1}
            accent="blue"
            onChange={onMicVolumeChange}
          />

          <PrecisionSlider
            label="Monitor gain"
            icon={<Volume2 size={13} style={{ color: 'var(--sage)' }} />}
            value={voice.outputVolume}
            min={0}
            max={2}
            defaultValue={1}
            accent="sage"
            onChange={onOutputVolumeChange}
          />

          <div className="divider" />

          <div>
            <label className="field-label" htmlFor="voice-input-select">
              PC input microphone
            </label>
            <select
              id="voice-input-select"
              className="select-field"
              value={currentInputId}
              onChange={(e) => onSelectInput(e.target.value)}
              disabled={activeSource === 'phone' || devices.inputs.length === 0}
            >
              {devices.inputs.length === 0 ? (
                <option value="">No hardware microphones</option>
              ) : (
                devices.inputs.map((dev) => (
                  <option key={dev.id} value={dev.id}>
                    {dev.name} {dev.isDefault ? '(Default)' : ''}
                  </option>
                ))
              )}
            </select>
          </div>

          <div>
            <label className="field-label" htmlFor="voice-output-select">
              Headphones / monitor output
            </label>
            <select
              id="voice-output-select"
              className="select-field"
              value={currentOutputId}
              onChange={(e) => onSelectOutput(e.target.value)}
              disabled={!hasOutput}
            >
              {!hasOutput ? (
                <option value="">No outputs detected</option>
              ) : (
                devices.outputs.map((dev) => (
                  <option key={dev.id} value={dev.id}>
                    {dev.name} {dev.isDefault ? '(Default)' : ''}
                  </option>
                ))
              )}
            </select>
          </div>
        </section>

        <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
          {/* Phosphorous Virtual Mic (For Discord / Valorant / OBS) */}
          <div className="surface-inset" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Radio
                  size={15}
                  style={{ color: telemetry.virtualMicEnabled ? 'var(--sage)' : 'var(--accent)' }}
                />
                <span style={{ fontWeight: 500, fontSize: 13.5 }}>Phosphorous Virtual Mic</span>
              </div>
              {driverInstalled && (
                <button
                  className={`switch ${telemetry.virtualMicEnabled ? 'on' : ''}`}
                  role="switch"
                  aria-checked={telemetry.virtualMicEnabled}
                  onClick={onToggleVirtualMic}
                  aria-label="Virtual microphone"
                  disabled={!currentVirtualId && !telemetry.virtualMicEnabled}
                />
              )}
            </div>

            {!driverInstalled ? (
              <>
                <p className="section-meta" style={{ lineHeight: 1.45 }}>
                  Install the virtual audio driver so Discord and games show <strong style={{ color: 'var(--text-primary)' }}>Phosphorous Virtual Mic</strong> as an input device.
                </p>
                <div style={{ display: 'flex', gap: 8 }}>
                  <button className="btn btn-sm btn-primary" onClick={onInstallVirtualMic}>
                    <Download size={13} />
                    <span>Install Virtual Mic Driver</span>
                  </button>
                  <button className="btn btn-sm" onClick={onRefreshDevices}>
                    <RefreshCw size={13} />
                    <span>Refresh</span>
                  </button>
                </div>
              </>
            ) : (
              <>
                <p className="section-meta" style={{ lineHeight: 1.45 }}>
                  {telemetry.virtualMicEnabled
                    ? `Select "${captureName}" as your app’s input. Mic gain controls your voice there. Monitor gain only changes what you hear.`
                    : `Driver ready ("${captureName}"). Turn the switch on to stream your selected voice source and soundboard into apps.`}
                </p>

                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  {!virtualMic?.brandedAsPhosphorous && (
                    <button className="btn btn-sm btn-tonal" onClick={onBrandVirtualMic}>
                      <Sparkles size={13} />
                      <span>Rename to &ldquo;Phosphorous Virtual Mic&rdquo;</span>
                    </button>
                  )}

                  {devices.outputs.filter((d) => d.isVirtual).length > 1 && (
                    <select
                      className="select-field"
                      value={currentVirtualId}
                      onChange={(e) => onSelectVirtualMic(e.target.value || null)}
                    >
                      {devices.outputs
                        .filter((d) => d.isVirtual)
                        .map((dev) => (
                          <option key={dev.id} value={dev.id}>
                            {dev.name}
                          </option>
                        ))}
                    </select>
                  )}
                </div>
              </>
            )}
          </div>

          <div className="divider" />

          <span className="section-title">Local playback test</span>

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
            <div>
              <div style={{ fontWeight: 500, fontSize: 13 }}>Hear yourself live</div>
              <div className="section-meta">Plays your mic on your headphones</div>
            </div>
            <button
              className={`btn btn-sm ${telemetry.monitoring ? 'btn-tonal' : ''}`}
              onClick={onToggleMonitoring}
              disabled={!hasMic || !hasOutput}
            >
              <Headphones size={13} />
              <span>{telemetry.monitoring ? 'Stop' : 'Listen'}</span>
            </button>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <span style={{ fontWeight: 500, fontSize: 13 }}>Record &amp; play back</span>
              <span
                className="section-meta"
                style={{
                  fontFamily: 'var(--font-mono)',
                  color: telemetry.testRecording ? 'var(--coral)' : undefined,
                }}
              >
                {telemetry.testRecording
                  ? `Recording ${telemetry.testRecordingSecs.toFixed(1)}s`
                  : telemetry.hasTestRecording
                    ? `${telemetry.testRecordingSecs.toFixed(1)}s ready`
                    : 'Up to 6s'}
              </span>
            </div>

            <div style={{ display: 'flex', gap: 8 }}>
              <button
                className={`btn btn-sm ${telemetry.testRecording ? 'btn-danger' : ''}`}
                style={{ flex: 1 }}
                onClick={onToggleTestRecord}
                disabled={!hasMic}
              >
                {telemetry.testRecording ? (
                  <>
                    <Square size={10} fill="currentColor" />
                    <span>Stop</span>
                  </>
                ) : (
                  <>
                    <Circle size={10} fill="#f28b82" color="#f28b82" />
                    <span>Record</span>
                  </>
                )}
              </button>

              <button
                className={`btn btn-sm ${telemetry.testPlaying ? 'btn-sage' : 'btn-primary'}`}
                style={{ flex: 1 }}
                onClick={onToggleTestPlayback}
                disabled={!telemetry.hasTestRecording || telemetry.testRecording || !hasOutput}
              >
                {telemetry.testPlaying ? (
                  <>
                    <Square size={10} fill="currentColor" />
                    <span>Stop</span>
                  </>
                ) : (
                  <>
                    <Play size={11} fill="currentColor" />
                    <span>Play back</span>
                  </>
                )}
              </button>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
