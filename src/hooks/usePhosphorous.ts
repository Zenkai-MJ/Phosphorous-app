import { isTauri } from '@tauri-apps/api/core';
import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { audioApi, formatError } from '@/services/audioApi';
import type {
  AppSettings,
  AudioDeviceList,
  AudioTelemetry,
  PhoneMicStatus,
  SoundClip,
  StorageInfo,
  ToastMessage,
  VirtualMicState,
  VoiceStatus,
} from '@/types/audio';

const INITIAL_TELEMETRY: AudioTelemetry = {
  micActive: false,
  micMuted: false,
  monitoring: false,
  virtualMicEnabled: false,
  voiceSource: 'hardware',
  phoneMicConnected: false,
  phoneMicDevice: null,
  phonePackets: 0,
  testRecording: false,
  testPlaying: false,
  hasTestRecording: false,
  testRecordingSecs: 0,
  inputLevel: 0,
  outputLevel: 0,
  inputDb: -60,
  outputDb: -60,
  clipping: false,
  waveform: new Array(48).fill(0),
  activeClips: [],
};

const INITIAL_VOICE: VoiceStatus = {
  micActive: false,
  micMuted: false,
  monitoring: false,
  virtualMicEnabled: false,
  voiceSource: 'hardware',
  testRecording: false,
  testPlaying: false,
  hasTestRecording: false,
  testRecordingSecs: 0,
  micVolume: 1,
  outputVolume: 1,
  inputDeviceId: null,
  inputDeviceName: null,
  outputDeviceId: null,
  outputDeviceName: null,
  virtualMicDeviceId: null,
  virtualMicDeviceName: null,
  inputSampleRate: 48000,
  outputSampleRate: 48000,
  lastError: null,
};

const INITIAL_SETTINGS: AppSettings = {
  inputDeviceId: null,
  outputDeviceId: null,
  virtualMicDeviceId: null,
  virtualMicEnabled: false,
  voiceSource: 'hardware',
  micVolume: 1,
  outputVolume: 1,
  soundboardVolume: 0.85,
  autoEnableMic: true,
};

export function usePhosphorous() {
  const [devices, setDevices] = useState<AudioDeviceList>({
    hostName: 'Wasapi',
    inputs: [],
    outputs: [],
  });
  const [settings, setSettings] = useState<AppSettings>(INITIAL_SETTINGS);
  const [voice, setVoice] = useState<VoiceStatus>(INITIAL_VOICE);
  const [phoneMic, setPhoneMic] = useState<PhoneMicStatus | null>(null);
  const [virtualMic, setVirtualMic] = useState<VirtualMicState | null>(null);
  const [telemetry, setTelemetry] = useState<AudioTelemetry>(INITIAL_TELEMETRY);
  const [clips, setClips] = useState<SoundClip[]>([]);
  const [storageInfo, setStorageInfo] = useState<StorageInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);
  const [isDragHovering, setIsDragHovering] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);

  const toastTimers = useRef<Map<string, number>>(new Map());

  const pushToast = useCallback(
    (kind: ToastMessage['kind'], title: string, detail?: string) => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      setToasts((prev) => [...prev.slice(-3), { id, kind, title, detail }]);
      const timer = window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
        toastTimers.current.delete(id);
      }, 4600);
      toastTimers.current.set(id, timer);
    },
    []
  );

  const dismissToast = useCallback((id: string) => {
    const timer = toastTimers.current.get(id);
    if (timer) {
      window.clearTimeout(timer);
      toastTimers.current.delete(id);
    }
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [devList, loadedSettings, voiceStatus, clipList, storeInfo, phoneStatus, vmicState] =
        await Promise.all([
          audioApi.getAudioDevices(),
          audioApi.getSettings(),
          audioApi.getVoiceStatus(),
          audioApi.listClips(),
          audioApi.getStorageInfo(),
          audioApi.getPhoneMicStatus(),
          audioApi.getVirtualMicState(),
        ]);
      setDevices(devList);
      setSettings(loadedSettings);
      setVoice(voiceStatus);
      setClips(clipList);
      setStorageInfo(storeInfo);
      setPhoneMic(phoneStatus);
      setVirtualMic(vmicState);
    } catch (err) {
      pushToast('error', 'Failed to initialize audio engine', formatError(err));
    } finally {
      setLoading(false);
    }
  }, [pushToast]);

  const refreshDevices = useCallback(async () => {
    try {
      const [devList, voiceStatus, vmicState] = await Promise.all([
        audioApi.getAudioDevices(),
        audioApi.getVoiceStatus(),
        audioApi.getVirtualMicState(),
      ]);
      setDevices(devList);
      setVoice(voiceStatus);
      setVirtualMic(vmicState);
      pushToast(
        'info',
        'Audio devices refreshed',
        `${devList.inputs.length} input · ${devList.outputs.length} output detected`
      );
    } catch (err) {
      pushToast('error', 'Device scan failed', formatError(err));
    }
  }, [pushToast]);

  const importFilesFromPaths = useCallback(
    async (paths: string[] | 'starter') => {
      if (!paths.length) return;
      setImporting(true);
      try {
        const res = paths === 'starter' ? await audioApi.addStarterSounds() : await audioApi.importClips(paths);
        if (!res.imported.length && !res.errors.length && paths === 'starter') {
          pushToast('info', 'Starter sounds are already in your library');
        }
        if (res.imported.length > 0) {
          const [updatedClips, updatedStore] = await Promise.all([
            audioApi.listClips(),
            audioApi.getStorageInfo(),
          ]);
          setClips(updatedClips);
          setStorageInfo(updatedStore);
          pushToast(
            'success',
            res.imported.length === 1
              ? `Imported "${res.imported[0].name}"`
              : `Imported ${res.imported.length} audio clips`
          );
        }
        for (const errMsg of res.errors) {
          pushToast('error', 'Import skipped', errMsg);
        }
      } catch (err) {
        pushToast('error', 'Import failed', formatError(err));
      } finally {
        setImporting(false);
      }
    },
    [pushToast]
  );

  // Initial load + 30 FPS telemetry listener + native OS drag-and-drop
  useEffect(() => {
    if (!isTauri()) {
      setLoading(false);
      if (import.meta.env.DEV) {
        let disposed = false;
        void import('../services/preview').then(({ preview }) => {
          if (disposed) return;
          setDevices(preview.devices);
          setClips(location.search === '?empty' ? [] : preview.clips);
          setVoice({ ...INITIAL_VOICE, ...preview.voice });
          setTelemetry({ ...INITIAL_TELEMETRY, ...preview.telemetry });
        });
        return () => { disposed = true; };
      }
      return;
    }
    let disposed = false;
    void refreshAll();

    let unlistenTelemetry: (() => void) | undefined;
    let unlistenDragDrop: (() => void) | undefined;

    listen<AudioTelemetry>('audio://telemetry', (event) => {
      setTelemetry(event.payload);
    }).then((fn) => {
      if (disposed) fn(); else unlistenTelemetry = fn;
    });

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'over' || event.payload.type === 'enter') {
          setIsDragHovering(true);
        } else if (event.payload.type === 'leave') {
          setIsDragHovering(false);
        } else if (event.payload.type === 'drop') {
          setIsDragHovering(false);
          if (event.payload.paths.length > 0) {
            void importFilesFromPaths(event.payload.paths);
          }
        }
      })
      .then((fn) => {
        if (disposed) fn(); else unlistenDragDrop = fn;
      })
      .catch(() => {
        // Drag-drop listener optional in non-Tauri browser previews
      });

    return () => {
      disposed = true;
      unlistenTelemetry?.();
      unlistenDragDrop?.();
      toastTimers.current.forEach((t) => window.clearTimeout(t));
    };
  }, [refreshAll, importFilesFromPaths]);

  // Voice Actions
  const toggleMic = useCallback(async () => {
    try {
      const next = telemetry.micActive
        ? await audioApi.stopMicrophone()
        : await audioApi.startMicrophone(settings.inputDeviceId);
      if (!next.micActive) setSettings(prev => ({...prev, virtualMicEnabled:false}));
      setVoice(next);
    } catch (err) {
      pushToast('error', 'Microphone error', formatError(err));
    }
  }, [telemetry.micActive, settings.inputDeviceId, pushToast]);

  const toggleMute = useCallback(async () => {
    try {
      const next = await audioApi.setMicMuted(!telemetry.micMuted);
      setVoice(next);
    } catch (err) {
      pushToast('error', 'Mute failed', formatError(err));
    }
  }, [telemetry.micMuted, pushToast]);

  const toggleMonitoring = useCallback(async () => {
    try {
      const next = await audioApi.setMonitoring(!telemetry.monitoring);
      setVoice(next);
    } catch (err) {
      pushToast('error', 'Monitoring unavailable', formatError(err));
    }
  }, [telemetry.monitoring, pushToast]);

  const selectInputDevice = useCallback(
    async (deviceId: string) => {
      try {
        const next = await audioApi.setInputDevice(deviceId);
        setVoice(next);
        setSettings((prev) => ({ ...prev, inputDeviceId: deviceId }));
        pushToast('success', 'Input device updated', next.inputDeviceName ?? undefined);
      } catch (err) {
        pushToast('error', 'Could not switch microphone', formatError(err));
      }
    },
    [pushToast]
  );

  const selectOutputDevice = useCallback(
    async (deviceId: string) => {
      try {
        const next = await audioApi.setOutputDevice(deviceId);
        setVoice(next);
        setSettings((prev) => ({ ...prev, outputDeviceId: deviceId }));
        pushToast('success', 'Output device updated', next.outputDeviceName ?? undefined);
      } catch (err) {
        pushToast('error', 'Could not switch output device', formatError(err));
      }
    },
    [pushToast]
  );

  const selectVirtualMicDevice = useCallback(
    async (deviceId: string | null) => {
      try {
        const next = await audioApi.setVirtualMicDevice(deviceId);
        setVoice(next);
        setVirtualMic(await audioApi.getVirtualMicState());
        setSettings((prev) => ({
          ...prev,
          virtualMicDeviceId: deviceId,
          virtualMicEnabled: next.virtualMicEnabled,
        }));
      } catch (err) {
        await refreshAll();
        pushToast('error', 'Virtual mic error', formatError(err));
      }
    },
    [pushToast, refreshAll]
  );

  const toggleVirtualMic = useCallback(async () => {
    try {
      const next = await audioApi.setVirtualMicEnabled(!telemetry.virtualMicEnabled);
      setVoice(next);
      setSettings((prev) => ({
        ...prev,
        virtualMicEnabled: next.virtualMicEnabled,
        virtualMicDeviceId: next.virtualMicDeviceId,
      }));
      const vmic = await audioApi.getVirtualMicState();
      setVirtualMic(vmic);
    } catch (err) {
      await refreshAll();
      pushToast('error', 'Virtual mic unavailable', formatError(err));
    }
  }, [telemetry.virtualMicEnabled, pushToast, refreshAll]);

  const setVoiceSource = useCallback(
    async (source: 'hardware' | 'phone') => {
      try {
        const next = await audioApi.setVoiceSource(source);
        setVoice(next);
        setSettings((prev) => ({ ...prev, voiceSource: source }));
      } catch (err) {
        pushToast('error', 'Could not switch voice source', formatError(err));
      }
    },
    [pushToast]
  );

  const installVirtualMicDriver = useCallback(async () => {
    try {
      const msg = await audioApi.installVirtualMicDriver();
      pushToast('info', 'Installing Virtual Mic Driver', msg);
    } catch (err) {
      pushToast('error', 'Installer failed', formatError(err));
    }
  }, [pushToast]);

  const brandVirtualMic = useCallback(async () => {
    try {
      const msg = await audioApi.brandVirtualMicAsPhosphorous();
      pushToast('info', 'Renaming Virtual Mic', msg);
    } catch (err) {
      pushToast('error', 'Rename failed', formatError(err));
    }
  }, [pushToast]);

  const openExternalUrl = useCallback(
    async (url: string) => {
      try {
        await audioApi.openExternalUrl(url);
      } catch (err) {
        pushToast('error', 'Could not open link', formatError(err));
      }
    },
    [pushToast]
  );

  const startPhoneMicServer = useCallback(async () => {
    try {
      const st = await audioApi.startPhoneMicServer();
      setPhoneMic(st);
      pushToast('success', 'Phone Mic bridge started', st.connectUrl);
    } catch (err) {
      pushToast('error', 'Could not start Phone Mic bridge', formatError(err));
    }
  }, [pushToast]);

  const stopPhoneMicServer = useCallback(async () => {
    try {
      const st = await audioApi.stopPhoneMicServer();
      setPhoneMic(st);
      const voiceStatus = await audioApi.getVoiceStatus();
      setVoice(voiceStatus);
    } catch (err) {
      pushToast('error', 'Could not stop Phone Mic bridge', formatError(err));
    }
  }, [pushToast]);

  const refreshPhoneMicStatus = useCallback(async () => {
    try {
      const st = await audioApi.getPhoneMicStatus();
      setPhoneMic(st);
    } catch {
      // ignore
    }
  }, []);

  const setMicVolume = useCallback((volume: number) => {
    setVoice((prev) => ({ ...prev, micVolume: volume }));
    setSettings((prev) => ({ ...prev, micVolume: volume }));
    if (isTauri()) void audioApi.setMicVolume(volume).catch(err => pushToast('error', 'Volume update failed', formatError(err)));
  }, [pushToast]);

  const setOutputVolume = useCallback((volume: number) => {
    setVoice((prev) => ({ ...prev, outputVolume: volume }));
    setSettings((prev) => ({ ...prev, outputVolume: volume }));
    if (isTauri()) void audioApi.setOutputVolume(volume).catch(err => pushToast('error', 'Volume update failed', formatError(err)));
  }, [pushToast]);

  const toggleTestRecord = useCallback(async () => {
    try {
      const next = telemetry.testRecording
        ? await audioApi.stopTestRecording()
        : await audioApi.startTestRecording();
      setVoice(next);
    } catch (err) {
      pushToast('error', 'Test recording failed', formatError(err));
    }
  }, [telemetry.testRecording, pushToast]);

  const toggleTestPlayback = useCallback(async () => {
    try {
      const next = telemetry.testPlaying
        ? await audioApi.stopTestPlayback()
        : await audioApi.playTestRecording();
      setVoice(next);
    } catch (err) {
      pushToast('error', 'Playback test failed', formatError(err));
    }
  }, [telemetry.testPlaying, pushToast]);

  // Soundboard Actions
  const openImportDialog = useCallback(async () => {
    try {
      const paths = await audioApi.pickAudioFiles();
      if (paths.length > 0) {
        await importFilesFromPaths(paths);
      }
    } catch (err) {
      pushToast('error', 'Could not open file picker', formatError(err));
    }
  }, [importFilesFromPaths, pushToast]);

  const playClip = useCallback(
    async (clipId: string) => {
      try {
        await audioApi.playClip(clipId);
      } catch (err) {
        pushToast('error', 'Playback error', formatError(err));
      }
    },
    [pushToast]
  );

  const stopClip = useCallback(async (clipId: string) => {
    await audioApi.stopClip(clipId);
  }, []);

  const stopAllClips = useCallback(async () => {
    await audioApi.stopAllClips();
  }, []);

  const updateClip = useCallback(
    async (params: {
      id: string;
      name: string;
      category: string;
      accentColor: string;
      volume: number;
    }) => {
      try {
        const updated = await audioApi.updateClip(params);
        setClips((prev) => prev.map((c) => (c.id === updated.id ? updated : c)));
      } catch (err) {
        pushToast('error', 'Could not update clip', formatError(err));
      }
    },
    [pushToast]
  );

  const deleteClip = useCallback(
    async (id: string) => {
      try {
        await audioApi.deleteClip(id);
        setClips((prev) => prev.filter((c) => c.id !== id));
        const storeInfo = await audioApi.getStorageInfo();
        setStorageInfo(storeInfo);
        pushToast('info', 'Clip removed from library');
      } catch (err) {
        pushToast('error', 'Could not delete clip', formatError(err));
      }
    },
    [pushToast]
  );

  const setSoundboardVolume = useCallback((volume: number) => {
    setSettings((prev) => ({ ...prev, soundboardVolume: volume }));
    if (isTauri()) void audioApi.setSoundboardVolume(volume).catch(err => pushToast('error', 'Volume update failed', formatError(err)));
  }, [pushToast]);

  // Settings Actions
  const updateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      const merged: AppSettings = { ...settings, ...patch };
      try {
        const saved = await audioApi.saveSettings(merged);
        setSettings(saved);
      } catch (err) {
        pushToast('error', 'Failed to save settings', formatError(err));
      }
    },
    [settings, pushToast]
  );

  const resetSettings = useCallback(async () => {
    try {
      await audioApi.resetSettings();
      await refreshAll();
      pushToast('info', 'Settings restored to defaults');
    } catch (err) {
      await refreshAll();
      pushToast('error', 'Reset failed', formatError(err));
    }
  }, [pushToast, refreshAll]);

  const openClipsFolder = useCallback(async () => {
    try {
      await audioApi.openClipsFolder();
    } catch (err) {
      pushToast('error', 'Could not open folder', formatError(err));
    }
  }, [pushToast]);

  return {
    devices,
    settings,
    voice,
    phoneMic,
    virtualMic,
    telemetry,
    clips,
    storageInfo,
    loading,
    importing,
    isDragHovering,
    toasts,
    dismissToast,
    refreshDevices,
    toggleMic,
    toggleMute,
    toggleMonitoring,
    selectInputDevice,
    selectOutputDevice,
    selectVirtualMicDevice,
    toggleVirtualMic,
    setVoiceSource,
    installVirtualMicDriver,
    brandVirtualMic,
    openExternalUrl,
    startPhoneMicServer,
    stopPhoneMicServer,
    refreshPhoneMicStatus,
    setMicVolume,
    setOutputVolume,
    toggleTestRecord,
    toggleTestPlayback,
    openImportDialog,
    addStarterSounds: () => importFilesFromPaths('starter'),
    playClip,
    stopClip,
    stopAllClips,
    updateClip,
    deleteClip,
    setSoundboardVolume,
    updateSettings,
    resetSettings,
    openClipsFolder,
  };
}
