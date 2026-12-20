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
  Sparkles,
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
  onStartServer: () => void;
  onStopServer: () => void;
  onRefreshStatus: () => void;
  onToggleMute: () => void;
  onToggleMonitoring: () => void;
  onToggleVirtualMic: () => void;
  onInstallVirtualMic: () => void;
  onBrandVirtualMic: () => void;
  onMicVolumeChange: (v: number) => void;
  onOutputVolumeChange: (v: number) => void;
}

export function PhoneMicView({
  phoneMic,
  voice,
  virtualMic,
  telemetry,
  onStartServer,
  onStopServer,
  onRefreshStatus,
  onToggleMute,
  onToggleMonitoring,
  onToggleVirtualMic,
  onInstallVirtualMic,
  onBrandVirtualMic,
  onMicVolumeChange,
  onOutputVolumeChange,
}: PhoneMicViewProps) {
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [showUsb, setShowUsb] = useState(false);

  const running = Boolean(phoneMic?.serverRunning);
  const connected = telemetry.phoneMicConnected;
  const selected = connected && telemetry.voiceSource === 'phone';
  const deviceLabel = telemetry.phoneMicDevice ?? phoneMic?.deviceName ?? 'Phone';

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
          <h1 className="page-title">Phone Mic</h1>
          <p className="page-subtitle">
            Use any iPhone or Android phone as a live wireless microphone — no app install required.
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
            <span>{running ? 'Stop Bridge' : 'Start Phone Bridge'}</span>
          </button>
        </div>
      </div>

      {/* Live Waveform & Connection Strip */}
      {running && <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="section-row-head" style={{ marginBottom: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span
              className={`signal-dot ${
                connected ? 'blue' : running ? 'active' : ''
              }`}
            />
            <span className="section-title">
              {connected
                ? `Connected · ${deviceLabel}`
                : running
                  ? 'Waiting for phone connection'
                  : 'Bridge stopped'}
            </span>
          </div>

          <div className="page-actions">
            <span className="section-meta" style={{ fontFamily: 'var(--font-mono)' }}>
              {connected
                ? `${((phoneMic?.sampleRate ?? 48000) / 1000).toFixed(1)} kHz · ${telemetry.phonePackets} frames`
                : running && phoneMic
                  ? `${phoneMic.localIp}:${phoneMic.httpsPort}`
                  : 'Idle'}
            </span>
          </div>
        </div>

        <Oscilloscope
          waveform={telemetry.waveform}
          active={selected}
          muted={telemetry.micMuted}
          monitoring={telemetry.monitoring}
          phoneConnected={selected}
        />

        <div className="cols-2">
          <LevelMeter
            label="Phone Input Level"
            level={telemetry.inputLevel}
            db={telemetry.inputDb}
            clipping={telemetry.clipping}
            inactive={!selected || telemetry.micMuted}
          />
          <LevelMeter
            label="Monitor level"
            level={telemetry.outputLevel}
            db={telemetry.outputDb}
            clipping={telemetry.clipping}
            inactive={!telemetry.monitoring || !selected || telemetry.micMuted}
          />
        </div>
      </section>}

      {/* Main Two-Column Setup & Controls */}
      <div className="cols-2">
        {/* Left: QR Code & Pairing */}
        <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div className="section-row-head" style={{ marginBottom: 0 }}>
            <span className="section-title">Connect Your Phone</span>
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
                <span>Start Phone Bridge</span>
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
          <span className="section-title">{selected ? 'Phone audio' : 'Voice controls'}</span>

          <PrecisionSlider
            label="Mic gain"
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
              onClick={onToggleMonitoring}
            >
              <Headphones size={13} />
              <span>{telemetry.monitoring ? 'Stop Monitor' : 'Hear on PC'}</span>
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
                <span style={{ fontWeight: 500, fontSize: 13 }}>Send to Discord / Valorant</span>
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
                  <span>Install Driver</span>
                </button>
              )}
            </div>

            <span className="section-meta">
              {virtualMic?.driverInstalled
                ? telemetry.virtualMicEnabled
                  ? `Active — pick "${virtualMic.captureDeviceName ?? 'Phosphorous Virtual Mic'}" as your Input Device in Discord or Valorant.`
                  : `Driver ready ("${virtualMic.captureDeviceName ?? 'CABLE Output'}"). Turn on to stream your phone mic to apps.`
                : 'Install the virtual mic driver so apps see Phosphorous Virtual Mic as an input device.'}
            </span>

            {virtualMic?.driverInstalled && !virtualMic.brandedAsPhosphorous && (
              <button
                className="btn btn-sm btn-tonal"
                style={{ alignSelf: 'flex-start' }}
                onClick={onBrandVirtualMic}
              >
                <Sparkles size={12} />
                <span>Rename to &ldquo;Phosphorous Virtual Mic&rdquo;</span>
              </button>
            )}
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
              <span>When connected, Phosphorous automatically uses your phone as the active microphone.</span>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
