import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  AppSettings,
  AudioDeviceList,
  ImportResult,
  PhoneMicStatus,
  SoundClip,
  StorageInfo,
  VirtualMicState,
  VoiceStatus,
} from '@/types/audio';

export const audioApi = {
  getAudioDevices: () => invoke<AudioDeviceList>('get_audio_devices'),

  getSettings: () => invoke<AppSettings>('get_settings'),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>('save_settings', { settings }),
  resetSettings: () => invoke<AppSettings>('reset_settings'),

  getStorageInfo: () => invoke<StorageInfo>('get_storage_info'),
  openClipsFolder: () => invoke<void>('open_clips_folder'),
  openExternalUrl: (url: string) => invoke<void>('open_external_url', { url }),

  setVirtualMicDevice: (deviceId: string | null) =>
    invoke<VoiceStatus>('set_virtual_mic_device', { deviceId }),
  setVirtualMicEnabled: (enabled: boolean) =>
    invoke<VoiceStatus>('set_virtual_mic_enabled', { enabled }),
  getVirtualMicState: () => invoke<VirtualMicState>('get_virtual_mic_state'),
  installVirtualMicDriver: () => invoke<string>('install_virtual_mic_driver'),
  renameVirtualMic: (current: string, name: string) =>
    invoke<void>('rename_virtual_mic', { current, name }),
  setVoiceSource: (source: 'hardware' | 'phone') =>
    invoke<VoiceStatus>('set_voice_source', { source }),

  getPhoneMicStatus: () => invoke<PhoneMicStatus>('get_phone_mic_status'),
  startPhoneMicServer: () => invoke<PhoneMicStatus>('start_phone_mic_server'),
  stopPhoneMicServer: () => invoke<PhoneMicStatus>('stop_phone_mic_server'),

  getVoiceStatus: () => invoke<VoiceStatus>('get_voice_status'),
  startMicrophone: (deviceId?: string | null) =>
    invoke<VoiceStatus>('start_microphone', { deviceId: deviceId ?? null }),
  stopMicrophone: () => invoke<VoiceStatus>('stop_microphone'),
  setInputDevice: (deviceId: string) =>
    invoke<VoiceStatus>('set_input_device', { deviceId }),
  setOutputDevice: (deviceId: string) =>
    invoke<VoiceStatus>('set_output_device', { deviceId }),
  setMicVolume: (volume: number) => invoke<void>('set_mic_volume', { volume }),
  setOutputVolume: (volume: number) =>
    invoke<void>('set_output_volume', { volume }),
  setMicMuted: (muted: boolean) =>
    invoke<VoiceStatus>('set_mic_muted', { muted }),
  setMonitoring: (enabled: boolean) =>
    invoke<VoiceStatus>('set_monitoring', { enabled }),

  startTestRecording: () => invoke<VoiceStatus>('start_test_recording'),
  stopTestRecording: () => invoke<VoiceStatus>('stop_test_recording'),
  playTestRecording: () => invoke<VoiceStatus>('play_test_recording'),
  stopTestPlayback: () => invoke<VoiceStatus>('stop_test_playback'),

  listClips: () => invoke<SoundClip[]>('list_clips'),
  addStarterSounds: () => invoke<ImportResult>('add_starter_sounds'),
  importClips: (paths: string[]) =>
    invoke<ImportResult>('import_clips', { paths }),
  updateClip: (params: {
    id: string;
    name: string;
    category: string;
    accentColor: string;
    volume: number;
  }) => invoke<SoundClip>('update_clip', params),
  deleteClip: (id: string) => invoke<void>('delete_clip', { id }),
  playClip: (id: string) => invoke<void>('play_clip', { id }),
  stopClip: (id: string) => invoke<void>('stop_clip', { id }),
  stopAllClips: () => invoke<void>('stop_all_clips'),
  setSoundboardVolume: (volume: number) =>
    invoke<void>('set_soundboard_volume', { volume }),

  pickAudioFiles: async (): Promise<string[]> => {
    const selected = await open({
      title: 'Import Audio Clips to Phosphorous',
      multiple: true,
      filters: [
        {
          name: 'Audio Files',
          extensions: ['wav', 'mp3', 'ogg', 'flac', 'm4a', 'aac'],
        },
      ],
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },
};

export function formatError(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message;
  return 'An unexpected audio engine error occurred.';
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00';
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function gainToDbString(gain: number): string {
  if (gain <= 0.001) return '-∞ dB';
  const db = 20 * Math.log10(gain);
  const sign = db > 0.05 ? '+' : '';
  return `${sign}${db.toFixed(1)} dB`;
}
