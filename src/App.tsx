import { useState } from 'react';
import { Upload } from 'lucide-react';
import { usePads } from '@/hooks/usePads';
import { StatusBar } from '@/components/StatusBar';
import { TitleBar } from '@/components/TitleBar';
import { ToastContainer } from '@/components/ToastContainer';
import { usePhosphorous } from '@/hooks/usePhosphorous';
import type { NavSection } from '@/types/audio';
import { HomeView } from '@/views/HomeView';
import { DashboardView } from '@/views/DashboardView';
import { PhoneMicView } from '@/views/PhoneMicView';
import { SettingsView } from '@/views/SettingsView';
import { SoundboardView } from '@/views/SoundboardView';
import { VoiceView } from '@/views/VoiceView';

export function App() {
  const [section, setSection] = useState<NavSection>('home');
  const app = usePhosphorous();

  const pads = usePads(app.clips);

  return (
    <div className="app-shell" data-section={section}>
      <TitleBar section={section} navigate={setSection} telemetry={app.telemetry} toggleMute={app.toggleMute} />
      <main key={section} className="main-content">
          {section === 'home' && <HomeView app={app} navigate={setSection} />}
          {section === 'dashboard' && <DashboardView app={app} pads={pads.items} navigate={setSection} />}
          {section === 'soundboard' && (
            <SoundboardView
              pins={pads.pins}
              onPin={pads.toggle}
              clips={app.clips}
              activeClips={app.telemetry.activeClips}
              masterVolume={app.settings.soundboardVolume}
              importing={app.importing}
              onStarter={app.addStarterSounds}
              onImport={() => void app.openImportDialog()}
              onPlay={(id) => void app.playClip(id)}
              onStop={(id) => void app.stopClip(id)}
              onStopAll={() => void app.stopAllClips()}
              onMasterVolumeChange={app.setSoundboardVolume}
              onUpdateClip={app.updateClip}
              onDeleteClip={app.deleteClip}
            />
          )}

          {section === 'voice' && (
            <VoiceView
              devices={app.devices}
              settings={app.settings}
              voice={app.voice}
              virtualMic={app.virtualMic}
              telemetry={app.telemetry}
              onRefreshDevices={() => void app.refreshDevices()}
              onSelectInput={(id) => void app.selectInputDevice(id)}
              onSelectOutput={(id) => void app.selectOutputDevice(id)}
              onSelectVirtualMic={(id) => void app.selectVirtualMicDevice(id)}
              onToggleVirtualMic={() => void app.toggleVirtualMic()}
              onSetVoiceSource={(src) => void app.setVoiceSource(src)}
              onInstallVirtualMic={() => void app.installVirtualMicDriver()}
              onRenameMic={app.renameVirtualMic}
              onToggleMic={() => void app.toggleMic()}
              onToggleMute={() => void app.toggleMute()}
              onToggleMonitoring={() => void app.toggleMonitoring()}
              onMicVolumeChange={app.setMicVolume}
              onOutputVolumeChange={app.setOutputVolume}
              onToggleTestRecord={() => void app.toggleTestRecord()}
              onToggleTestPlayback={() => void app.toggleTestPlayback()}
            />
          )}

          {section === 'phone-mic' && (
            <PhoneMicView
              phoneMic={app.phoneMic}
              voice={app.voice}
              virtualMic={app.virtualMic}
              telemetry={app.telemetry}
              onUsePhone={() => void app.setVoiceSource('phone')}
              onStartServer={() => void app.startPhoneMicServer()}
              onStopServer={() => void app.stopPhoneMicServer()}
              onRefreshStatus={() => void app.refreshPhoneMicStatus()}
              onToggleMute={() => void app.toggleMute()}
              onToggleMonitoring={() => void app.toggleMonitoring()}
              onToggleVirtualMic={() => void app.toggleVirtualMic()}
              onInstallVirtualMic={() => void app.installVirtualMicDriver()}
              onRenameMic={app.renameVirtualMic}
              onMicVolumeChange={app.setMicVolume}
              onOutputVolumeChange={app.setOutputVolume}
            />
          )}

          {section === 'settings' && (
            <SettingsView
              virtualEnabled={app.telemetry.virtualMicEnabled}
              devices={app.devices}
              settings={app.settings}
              voice={app.voice}
              virtualMic={app.virtualMic}
              storageInfo={app.storageInfo}
              onRefreshDevices={() => void app.refreshDevices()}
              onSelectInput={(id) => void app.selectInputDevice(id)}
              onSelectOutput={(id) => void app.selectOutputDevice(id)}
              onSelectVirtualMic={(id) => void app.selectVirtualMicDevice(id)}
              onToggleVirtualMic={() => void app.toggleVirtualMic()}
              onInstallVirtualMic={() => void app.installVirtualMicDriver()}
              onRenameMic={app.renameVirtualMic}
              onUpdateSettings={(patch) => void app.updateSettings(patch)}
              onResetSettings={() => void app.resetSettings()}
              onOpenClipsFolder={() => void app.openClipsFolder()}
            />
          )}
      </main>

      {section !== 'home' && <StatusBar
        appInput={app.virtualMic?.captureDeviceName}
        hostName={app.devices.hostName}
        selectedInput={app.devices.inputs.find(d => d.id === app.settings.inputDeviceId)?.name ?? app.devices.inputs[0]?.name}
        voice={app.voice}
        telemetry={app.telemetry}
        onStopAllClips={() => void app.stopAllClips()}
      />}

      {app.isDragHovering && (
        <div className="drag-overlay">
          <Upload size={26} style={{ color: 'var(--accent)' }} />
          <div style={{ fontSize: 15, fontWeight: 500 }}>Drop audio clips to import</div>
          <div className="section-meta">WAV, MP3, OGG, FLAC, M4A, or AAC</div>
        </div>
      )}

      <ToastContainer toasts={app.toasts} onDismiss={app.dismissToast} />
    </div>
  );
}

export default App;
