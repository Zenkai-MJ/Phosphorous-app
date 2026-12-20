import {
  Download,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Sparkles,
} from 'lucide-react';
import { formatBytes } from '@/services/audioApi';
import type {
  AppSettings,
  AudioDeviceList,
  StorageInfo,
  VirtualMicState,
  VoiceStatus,
} from '@/types/audio';

interface SettingsViewProps {
  devices: AudioDeviceList;
  settings: AppSettings;
  voice: VoiceStatus;
  virtualMic: VirtualMicState | null;
  virtualEnabled: boolean;
  storageInfo: StorageInfo | null;
  onRefreshDevices: () => void;
  onSelectInput: (id: string) => void;
  onSelectOutput: (id: string) => void;
  onSelectVirtualMic: (id: string | null) => void;
  onToggleVirtualMic: () => void;
  onInstallVirtualMic: () => void;
  onBrandVirtualMic: () => void;
  onUpdateSettings: (patch: Partial<AppSettings>) => void;
  onResetSettings: () => void;
  onOpenClipsFolder: () => void;
}

export function SettingsView({
  devices,
  settings,
  voice,
  virtualMic, virtualEnabled,
  storageInfo,
  onRefreshDevices,
  onSelectInput,
  onSelectOutput,
  onSelectVirtualMic,
  onToggleVirtualMic,
  onInstallVirtualMic,
  onBrandVirtualMic,
  onUpdateSettings,
  onResetSettings,
  onOpenClipsFolder,
}: SettingsViewProps) {
  const currentInputId =
    settings.inputDeviceId ?? voice.inputDeviceId ?? devices.inputs[0]?.id ?? '';
  const currentOutputId =
    settings.outputDeviceId ?? voice.outputDeviceId ?? devices.outputs[0]?.id ?? '';
  const currentVirtualId =
    settings.virtualMicDeviceId ?? voice.virtualMicDeviceId ?? virtualMic?.renderDeviceId ?? '';
  const virtualOutputs = devices.outputs.filter((d) => d.isVirtual);

  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Settings</h1>
        </div>
        <div className="page-actions">
          <button className="btn btn-sm btn-ghost" onClick={onRefreshDevices}>
            <RefreshCw size={14} />
            <span>Refresh hardware</span>
          </button>
          <button className="btn btn-sm btn-danger" onClick={() => {
            if (window.confirm('Restore defaults and disconnect the phone, monitoring and virtual mic? Your clips will be kept.')) onResetSettings();
          }}>
            <RotateCcw size={14} />
            <span>Reset defaults</span>
          </button>
        </div>
      </div>

      {/* Audio Hardware */}
      <section className="surface">
        <span className="section-title">Audio hardware</span>

        <div className="flat-list" style={{ marginTop: 8 }}>
          <div className="flat-row">
            <div>
              <div className="flat-row-label">Input microphone</div>
              <div className="flat-row-sub">Primary desktop capture device</div>
            </div>
            <div className="flat-row-control">
              <select
                className="select-field"
                value={currentInputId}
                onChange={(e) => onSelectInput(e.target.value)}
                disabled={devices.inputs.length === 0}
              >
                {devices.inputs.length === 0 ? (
                  <option value="">No microphones detected</option>
                ) : (
                  devices.inputs.map((dev) => (
                    <option key={dev.id} value={dev.id}>
                      {dev.name} {dev.isDefault ? '(Default)' : ''}
                    </option>
                  ))
                )}
              </select>
            </div>
          </div>

          <div className="flat-row">
            <div>
              <div className="flat-row-label">Monitor output</div>
              <div className="flat-row-sub">Headphones or speakers for playback and testing</div>
            </div>
            <div className="flat-row-control">
              <select
                className="select-field"
                value={currentOutputId}
                onChange={(e) => onSelectOutput(e.target.value)}
                disabled={devices.outputs.length === 0}
              >
                {devices.outputs.length === 0 ? (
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
          </div>

          <div className="flat-row">
            <div>
              <div className="flat-row-label">Auto-enable microphone on launch</div>
              <div className="flat-row-sub">Start live level metering automatically</div>
            </div>
            <div className="flat-row-control">
              <button
                className={`switch ${settings.autoEnableMic ? 'on' : ''}`}
                role="switch"
                aria-checked={settings.autoEnableMic}
                onClick={() => onUpdateSettings({ autoEnableMic: !settings.autoEnableMic })}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Virtual Microphone */}
      <section className="surface">
        <div className="section-row-head" style={{ marginBottom: 8 }}>
          <span className="section-title">Phosphorous Virtual Mic</span>
          <div className="page-actions">
            {!virtualMic?.driverInstalled ? (
              <button className="btn btn-sm btn-primary" onClick={onInstallVirtualMic}>
                <Download size={13} />
                <span>Install Virtual Mic Driver</span>
              </button>
            ) : !virtualMic.brandedAsPhosphorous ? (
              <button className="btn btn-sm btn-tonal" onClick={onBrandVirtualMic}>
                <Sparkles size={13} />
                <span>Rename to &ldquo;Phosphorous Virtual Mic&rdquo;</span>
              </button>
            ) : (
              <span className="roadmap-pill" style={{ background: 'var(--sage-container)', color: 'var(--sage)' }}>
                Ready · Phosphorous Virtual Mic
              </span>
            )}
          </div>
        </div>

        <div className="flat-list">
          <div className="flat-row">
            <div>
              <div className="flat-row-label">Virtual audio bus</div>
              <div className="flat-row-sub">
                {virtualMic?.driverInstalled
                  ? `Apps see: "${virtualMic.captureDeviceName ?? 'Phosphorous Virtual Mic'}"`
                  : 'Not installed yet — click Install Virtual Mic Driver, approve UAC, then click Refresh hardware'}
              </div>
            </div>
            <div className="flat-row-control">
              <select
                className="select-field"
                value={currentVirtualId}
                onChange={(e) => onSelectVirtualMic(e.target.value || null)}
                disabled={virtualOutputs.length === 0}
              >
                {virtualOutputs.length === 0 ? (
                  <option value="">No virtual mic driver installed</option>
                ) : (
                  virtualOutputs.map((dev) => (
                    <option key={dev.id} value={dev.id}>
                      {dev.name}
                    </option>
                  ))
                )}
              </select>
            </div>
          </div>

          <div className="flat-row">
            <div>
              <div className="flat-row-label">Stream voice &amp; soundboard to Virtual Mic</div>
              <div className="flat-row-sub">
                Monitor gain affects local listening only. Choose &ldquo;{virtualMic?.captureDeviceName ?? 'Phosphorous Virtual Mic'}&rdquo; as your input in Discord, Valorant, or OBS
              </div>
            </div>
            <div className="flat-row-control">
              <button
                className={`switch ${virtualEnabled ? 'on' : ''}`}
                role="switch"
                aria-checked={virtualEnabled}
                onClick={onToggleVirtualMic}
                aria-label="Virtual microphone"
                disabled={!currentVirtualId && !virtualEnabled}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Storage & Engine */}
      <section className="surface">
        <span className="section-title">Library &amp; engine</span>

        <div className="flat-list" style={{ marginTop: 8 }}>
          <div className="flat-row">
            <div>
              <div className="flat-row-label">Soundboard storage</div>
              <div className="flat-row-sub" style={{ fontFamily: 'var(--font-mono)', fontSize: 11.5 }}>
                {storageInfo
                  ? `${storageInfo.clipCount} clips · ${formatBytes(storageInfo.totalBytes)}`
                  : 'Loading...'}
              </div>
            </div>
            <div className="flat-row-control">
              <button className="btn btn-sm" onClick={onOpenClipsFolder}>
                <FolderOpen size={14} />
                <span>Open folder</span>
              </button>
            </div>
          </div>

          <div className="flat-row">
            <div>
              <div className="flat-row-label">Audio backend</div>
              <div className="flat-row-sub">Native Rust engine</div>
            </div>
            <div
              className="flat-row-control"
              style={{ fontFamily: 'var(--font-mono)', fontSize: 12, color: 'var(--text-secondary)' }}
            >
              {devices.hostName} · {voice.inputSampleRate} / {voice.outputSampleRate} Hz
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
