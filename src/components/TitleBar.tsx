import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, Copy, X } from 'lucide-react';

import { AudioLines, Grid2X2, Mic, MicOff, Settings, Smartphone, PanelsTopLeft } from 'lucide-react';
import { isTauri } from '@tauri-apps/api/core';
import type { AudioTelemetry, NavSection } from '@/types/audio';

const tabs = [
  ['dashboard', 'Studio', PanelsTopLeft],
  ['soundboard', 'Soundboard', Grid2X2],
  ['voice', 'Voice', AudioLines],
  ['phone-mic', 'Phone mic', Smartphone],
] as const;

export function TitleBar({ section, navigate, telemetry, toggleMute }: {
  section: NavSection;
  navigate: (section: NavSection) => void;
  telemetry: AudioTelemetry;
  toggleMute: () => void;
}) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    win.isMaximized().then(setMaximized).catch(() => {});
    const unlistenPromise = win.onResized(async () => {
      try {
        setMaximized(await win.isMaximized());
      } catch {
        // ignore
      }
    });
    return () => {
      unlistenPromise.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const handleMinimize = () => void getCurrentWindow().minimize();
  const handleToggleMaximize = async () => {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    setMaximized(await win.isMaximized());
  };
  const handleClose = () => void getCurrentWindow().close();

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-brand">
        <svg width="30" height="30" viewBox="0 0 32 32" aria-hidden="true">
          <g transform="rotate(-34 16 16)" stroke="currentColor" fill="none" strokeWidth="2.4">
            <ellipse cx="13" cy="16" rx="6" ry="13"/>
            <ellipse cx="19" cy="16" rx="6" ry="13"/>
          </g>
        </svg>
        <span className="brand-title">Phosphorous</span>
      </div>
      <nav className="tabs" aria-label="Workspace">
        {tabs.map(([id, name, Icon]) => (
          <button key={id} aria-current={section === id ? 'page' : undefined} onClick={() => navigate(id)}>
            <Icon size={15}/>{name}
          </button>
        ))}
      </nav>
      <div className="window-controls">
        <button className="win-btn" disabled={!telemetry.micActive}
          aria-label={telemetry.micMuted ? 'Unmute microphone' : 'Mute microphone'}
          title={telemetry.micMuted ? 'Unmute microphone' : 'Mute microphone'} onClick={toggleMute}>
          {telemetry.micMuted ? <MicOff size={16} color="var(--coral)"/> : <Mic size={16} color={telemetry.micActive ? 'var(--sage)' : undefined}/>}
        </button>
        <button className="win-btn" title="Settings" aria-label="Settings" aria-current={section === 'settings' ? 'page' : undefined} onClick={() => navigate('settings')}><Settings size={16}/></button>
        {isTauri() && <>
        <button className="win-btn" onClick={handleMinimize} aria-label="Minimize">
          <Minus size={14} />
        </button>
        <button
          className="win-btn"
          onClick={() => void handleToggleMaximize()}
          aria-label={maximized ? 'Restore' : 'Maximize'}
        >
          {maximized ? <Copy size={12} /> : <Square size={12} />}
        </button>
        <button className="win-btn close" onClick={handleClose} aria-label="Close">
          <X size={15} />
        </button>
        </>}
      </div>
    </header>
  );
}
