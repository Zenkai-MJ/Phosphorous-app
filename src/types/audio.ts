export type NavSection =
  | 'home'
  | 'dashboard'
  | 'soundboard'
  | 'voice'
  | 'phone-mic'
  | 'mixer'
  | 'processing'
  | 'settings';

export interface AudioDeviceInfo {
  id: string;
  name: string;
  kind: 'input' | 'output' | string;
  isDefault: boolean;
  isVirtual: boolean;
  sampleRate: number;
  channels: number;
}

export interface AudioDeviceList {
  hostName: string;
  inputs: AudioDeviceInfo[];
  outputs: AudioDeviceInfo[];
}

export interface SoundClip {
  id: string;
  name: string;
  fileName: string;
  format: string;
  durationSecs: number;
  sampleRate: number;
  channels: number;
  volume: number;
  category: string;
  accentColor: string;
  waveform: number[];
  fileSizeBytes: number;
  createdAt: number;
}

export interface ActivePlaybackInfo {
  clipId: string;
  positionSecs: number;
  durationSecs: number;
  progress: number;
}

export interface VirtualMicState {
  driverInstalled: boolean;
  canRename: boolean;
  routingEnabled: boolean;
  renderDeviceId: string | null;
  renderDeviceName: string | null;
  captureDeviceName: string | null;
}

export interface VoiceStatus {
  micActive: boolean;
  micMuted: boolean;
  monitoring: boolean;
  virtualMicEnabled: boolean;
  voiceSource: 'hardware' | 'phone' | string;
  testRecording: boolean;
  testPlaying: boolean;
  hasTestRecording: boolean;
  testRecordingSecs: number;
  micVolume: number;
  outputVolume: number;
  inputDeviceId: string | null;
  inputDeviceName: string | null;
  outputDeviceId: string | null;
  outputDeviceName: string | null;
  virtualMicDeviceId: string | null;
  virtualMicDeviceName: string | null;
  inputSampleRate: number;
  outputSampleRate: number;
  lastError: string | null;
}

export interface PhoneMicStatus {
  serverRunning: boolean;
  connected: boolean;
  muted: boolean;
  activeAsMic: boolean;
  deviceName: string | null;
  sampleRate: number;
  packetsReceived: number;
  localIp: string;
  httpsPort: number;
  usbPort: number;
  connectUrl: string;
  usbUrl: string;
  qrSvg: string;
  lastError: string | null;
}

export interface AudioTelemetry {
  micActive: boolean;
  micMuted: boolean;
  monitoring: boolean;
  virtualMicEnabled: boolean;
  voiceSource: 'hardware' | 'phone' | string;
  sendingClips: boolean;
  phoneMuted: boolean;
  phoneMicConnected: boolean;
  phoneMicDevice: string | null;
  phonePackets: number;
  testRecording: boolean;
  testPlaying: boolean;
  hasTestRecording: boolean;
  testRecordingSecs: number;
  inputLevel: number;
  outputLevel: number;
  inputDb: number;
  outputDb: number;
  clipping: boolean;
  waveform: number[];
  activeClips: ActivePlaybackInfo[];
}

export interface AppSettings {
  inputDeviceId: string | null;
  outputDeviceId: string | null;
  virtualMicDeviceId: string | null;
  virtualMicEnabled: boolean;
  voiceSource: 'hardware' | 'phone' | string;
  micVolume: number;
  outputVolume: number;
  soundboardVolume: number;
  autoEnableMic: boolean;
}

export interface StorageInfo {
  dataDir: string;
  clipsDir: string;
  clipCount: number;
  totalBytes: number;
}

export interface ImportResult {
  imported: SoundClip[];
  errors: string[];
}

export interface ToastMessage {
  id: string;
  kind: 'info' | 'success' | 'warning' | 'error';
  title: string;
  detail?: string;
}
