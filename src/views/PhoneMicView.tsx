import { RenameMic } from '@/components/RenameMic';
import { useState } from 'react';
import {
  Check,
  Copy,
  Download,
  Headphones,
  Mic,
  MicOff,
  Power,
  Radio,
  RefreshCw,
  Smartphone,
  Usb,
  Volume2,
  Wifi,
} from 'lucide-react';
import { LevelMeter } from '@/components/LevelMeter';
import { Oscilloscope } from '@/components/Oscilloscope';
import { PrecisionSlider } from '@/components/PrecisionSlider';
import type {
  AudioTelemetry,
  PhoneMicStatus,
  VirtualMicState,
  VoiceStatus,
} from '@/types/audio';

interface PhoneMicViewProps {
  phoneMic: PhoneMicStatus | null;
  voice: VoiceStatus;
  virtualMic: VirtualMicState | null;
  telemetry: AudioTelemetry;
  onUsePhone: () => void;
  onStartServer: () => void;
  onStopServer: () => void;
  onRefreshStatus: () => void;
  onToggleMute: () => void;
  onToggleMonitoring: () => void;
  onToggleVirtualMic: () => void;
  onInstallVirtualMic: () => void;
  onRenameMic: (current: string, name: string) => Promise<void>;
  onMicVolumeChange: (v: number) => void;
  onOutputVolumeChange: (v: number) => void;
}

export function PhoneMicView({
  phoneMic,
  voice,
  virtualMic,
  telemetry,
  onUsePhone,
  onStartServer,
  onStopServer,
  onRefreshStatus,
  onToggleMute,
  onToggleMonitoring,
  onToggleVirtualMic,
  onInstallVirtualMic,
  onRenameMic,
  onMicVolumeChange,
  onOutputVolumeChange,
}: PhoneMicViewProps) {
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [showUsb, setShowUsb] = useState(false);

  const running = Boolean(phoneMic?.serverRunning);
  const connected = telemetry.phoneMicConnected;
  const selected = telemetry.voiceSource === 'phone';
  const receiving = selected && connected && telemetry.micActive;
  const deviceLabel = telemetry.phoneMicDevice ?? 'Phone';

  const copyLink = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedUrl(true);
      window.setTimeout(() => setCopiedUrl(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Phone mic</h1>
          <p className="page-subtitle">
            {selected ? 'If the phone disconnects, voice stays silent until you reconnect or switch to the PC mic.' : 'Connect your phone, then choose “Use phone mic” to replace the PC input.'}
          </p>
        </div>

        <div className="page-actions">
          <button className="btn btn-sm btn-ghost" onClick={onRefreshStatus}>
            <RefreshCw size={14} />
            <span>Refresh</span>
          </button>

          <button
            className={`btn btn-sm ${running ? 'btn-danger' : 'btn-primary'}`}
            onClick={running ? onStopServer : onStartServer}
          >
            <Power size={14} />
            <span>{running ? 'Stop bridge' : 'Start bridge'}</span>
          </button>
        </div>
      </div>

      {/* Live Waveform & Connection Strip */}
      {running && <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="section-row-head" style={{ marginBottom: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span
              className={`signal-dot ${
                receiving && !telemetry.micMuted && !telemetry.phoneMuted ? 'active' : connected ? 'blue' : ''
              }`}
            />
            <span className="section-title">
              {!connected ? selected ? 'Phone disconnected' : 'Waiting for phone'
                : !selected ? deviceLabel + ' connected · PC input selected'
                : !receiving ? 'Connected · Waiting for audio'
                : telemetry.phoneMuted ? 'Muted on phone'
                : telemetry.micMuted ? 'Muted in Studio' : deviceLabel + ' · Live'}
            </span>
          </div>

          <div className="page-actions">
            {connected && !selected && <button className="btn btn-sm btn-primary" onClick={onUsePhone}>Use phone mic</button>}
            {selected && !connected && <span className="section-meta">Voice paused · Reconnect to resume</span>}
          </div>
        </div>

        {selected && <>
        <Oscilloscope
          waveform={telemetry.waveform}
          active={receiving}
          muted={telemetry.micMuted || telemetry.phoneMuted}
          monitoring={telemetry.monitoring}
          phoneConnected={receiving}
        />

        <div className="cols-2">
          <LevelMeter
            label="Phone mic level"
            level={telemetry.inputLevel}
            db={telemetry.inputDb}
            clipping={telemetry.clipping}
            inactive={!receiving || telemetry.micMuted || telemetry.phoneMuted}
          />
          <LevelMeter
            label="Monitor level"
            level={telemetry.outputLevel}
            db={telemetry.outputDb}
            clipping={telemetry.clipping}
            inactive={!telemetry.monitoring || !receiving || telemetry.micMuted || telemetry.phoneMuted}
          />
        </div>
        </>}
      </section>}

      {/* Main Two-Column Setup & Controls */}
      <div className="cols-2">
        {/* Left: QR Code & Pairing */}
        <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div className="section-row-head" style={{ marginBottom: 0 }}>
            <span className="section-title">Connect your phone</span>
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                className={`cat-pill ${!showUsb ? 'active' : ''}`}
                onClick={() => setShowUsb(false)}
              >
                <Wifi size={11} style={{ marginRight: 5, verticalAlign: 'middle' }} />
                Wi-Fi
              </button>
              <button
                className={`cat-pill ${showUsb ? 'active' : ''}`}
                onClick={() => setShowUsb(true)}
              >
                <Usb size={11} style={{ marginRight: 5, verticalAlign: 'middle' }} />
                USB
              </button>
            </div>
          </div>

          {!running ? (
            <div className="qr-card" style={{ padding: '38px 22px', textAlign: 'center' }}>
              <Smartphone size={30} style={{ color: 'var(--accent)' }} />
              <div style={{ fontWeight: 500, fontSize: 14 }}>
                Start the local audio bridge
              </div>
              <p className="section-meta" style={{ maxWidth: 280 }}>
                {showUsb ? 'Connect an Android phone by USB, then start the bridge for setup instructions.' : 'Start the bridge on a trusted Wi-Fi network, then scan the QR code on your phone.'}
              </p>
              <button className="btn btn-primary btn-sm" onClick={onStartServer}>
                <Power size={13} />
                <span>Start bridge</span>
              </button>
            </div>
          ) : !showUsb && phoneMic ? (
            <div className="qr-card">
              <div
                className="qr-frame"
                dangerouslySetInnerHTML={{ __html: phoneMic.qrSvg }}
                aria-label="QR code to open Phosphorous Phone Mic on your phone"
              />

              <div className="url-pill">
                <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {phoneMic.connectUrl}
                </span>
                <button
                  className="icon-btn"
                  style={{ width: 26, height: 26 }}
                  onClick={() => void copyLink(phoneMic.connectUrl)}
                  title="Copy URL"
                >
                  {copiedUrl ? <Check size={13} style={{ color: 'var(--sage)' }} /> : <Copy size={13} />}
                </button>
              </div>

              <p className="section-meta" style={{ textAlign: 'center', fontSize: 11.5 }}>
                Check that the address matches this computer. Use the bridge only on a trusted network.
              </p>
            </div>
          ) : phoneMic ? (
            <div className="surface-inset" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              <div style={{ fontWeight: 500, fontSize: 13.5 }}>
                Android USB Bridge (No Certificate Prompt)
              </div>
              <div className="step-list">
                <div className="step-item">
                  <span className="step-num">1</span>
                  <span>Connect your Android phone via USB with USB Debugging enabled.</span>
                </div>
                <div className="step-item">
                  <span className="step-num">2</span>
                  <span>
                    Run in terminal:{' '}
                    <code style={{ fontFamily: 'var(--font-mono)', color: 'var(--accent)' }}>
                      adb reverse tcp:{phoneMic.usbPort} tcp:{phoneMic.usbPort}
                    </code>
                  </span>
                </div>
                <div className="step-item">
                  <span className="step-num">3</span>
                  <span>
                    Open <code style={{ fontFamily: 'var(--font-mono)', color: 'var(--accent)' }}>{phoneMic.usbUrl}</code> in Chrome on your phone.
                  </span>
                </div>
              </div>
            </div>
          ) : null}
        </section>

        {/* Right: Audio Routing & Controls */}
        <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
          <span className="section-title">{selected ? 'Phone audio' : 'PC mic controls'}</span>

          <PrecisionSlider
            label="Mic gain"
            icon={<Mic size={13} style={{ color: 'var(--sage)' }} />}
            value={voice.micVolume}
            min={0}
            max={2}
            defaultValue={1}
            accent="sage"
            onChange={onMicVolumeChange}
          />

          <PrecisionSlider
            label="Monitor gain"
            icon={<Volume2 size={13} style={{ color: 'var(--accent)' }} />}
            value={voice.outputVolume}
            min={0}
            max={2}
            defaultValue={1}
            accent="blue"
            onChange={onOutputVolumeChange}
          />

          <div style={{ display: 'flex', gap: 8 }}>
            <button
              className={`btn btn-sm ${telemetry.micMuted ? 'btn-danger' : ''}`}
              style={{ flex: 1 }}
              onClick={onToggleMute}
            >
              {telemetry.micMuted ? <MicOff size={13} /> : <Mic size={13} />}
              <span>{telemetry.micMuted ? 'Unmute' : 'Mute'}</span>
            </button>

            <button
              className={`btn btn-sm ${telemetry.monitoring ? 'btn-tonal' : ''}`}
              style={{ flex: 1 }}
              disabled={!telemetry.monitoring && !telemetry.micActive}
              onClick={onToggleMonitoring}
            >
              <Headphones size={13} />
              <span>{telemetry.monitoring ? 'Stop monitoring' : 'Monitor'}</span>
            </button>
          </div>

          <div className="divider" />

          <div className="surface-inset" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Radio
                  size={14}
                  style={{ color: telemetry.virtualMicEnabled ? 'var(--sage)' : 'var(--accent)' }}
                />
                <span style={{ fontWeight: 500, fontSize: 13 }}>Set up VMic</span>
              </div>

              {virtualMic?.driverInstalled ? (
                <button
                  className={`switch ${telemetry.virtualMicEnabled ? 'on' : ''}`}
                  role="switch"
                  aria-label="Virtual microphone"
                  aria-checked={telemetry.virtualMicEnabled}
                  onClick={onToggleVirtualMic}
                />
              ) : (
                <button className="btn btn-sm btn-primary" onClick={onInstallVirtualMic}>
                  <Download size={12} />
                  <span>Install driver</span>
                </button>
              )}
            </div>

            <span className="section-meta">
              {virtualMic?.driverInstalled
                ? `Choose “${virtualMic.captureDeviceName}” as the microphone in your app. The virtual mic carries the selected source and soundboard clips.`
                : 'Install the driver to use your voice and clips in other apps.'}
            </span>

            {virtualMic?.driverInstalled && <RenameMic mic={virtualMic} save={onRenameMic} />}
          </div>

          <div className="step-list" style={{ marginTop: 2 }}>
            <div className="step-item">
              <span className="step-num">1</span>
              <span>{showUsb ? 'Connect your phone to the PC using USB.' : 'Keep your phone and PC on the same Wi-Fi network.'}</span>
            </div>
            <div className="step-item">
              <span className="step-num">2</span>
              <span>{showUsb ? 'Follow the Android USB setup, then tap Connect Mic.' : 'Scan the QR code and tap Connect Mic on your phone.'}</span>
            </div>
            <div className="step-item">
              <span className="step-num">3</span>
              <span>Choose “Use phone mic” here. To switch back, select the PC mic in Studio.</span>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
