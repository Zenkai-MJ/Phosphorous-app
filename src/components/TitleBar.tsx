import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, Copy, X, Sun, Moon } from 'lucide-react';

import { House, AudioLines, Grid2X2, Mic, MicOff, Settings, Smartphone, PanelsTopLeft } from 'lucide-react';
import { isTauri } from '@tauri-apps/api/core';
import type { AudioTelemetry, NavSection } from '@/types/audio';
import brandIcon from '../../src-tauri/icons/128x128.png';

const tabs = [
  ['home', 'Home', House],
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
  const [light, setLight] = useState(() => document.documentElement.classList.contains('light'));
  const themeLabel = light ? 'Switch to dark mode' : 'Switch to light mode';
  function toggleTheme() {
    const next = light ? 'dark' : 'light';
    document.documentElement.classList.replace(light ? 'light' : 'dark', next);
    setLight(!light);
    try { localStorage.setItem('studio.theme', next); } catch { /* Current session only */ }
  }
  const tabsRef = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const nav = tabsRef.current!;
    const selected = nav.querySelector<HTMLElement>('[aria-current]');
    if (!selected) return;
    const align = () => {
      nav.style.setProperty('--tab-x', selected.offsetLeft + 'px');
      nav.style.setProperty('--tab-w', selected.offsetWidth + 'px');
    };
    align();
    const observer = new ResizeObserver(align);
    observer.observe(nav);
    return () => observer.disconnect();
  }, [section]);
  const phoneMuted = telemetry.voiceSource === 'phone' && telemetry.phoneMuted;
  const muteLabel = phoneMuted ? (telemetry.micMuted ? 'Unmute in Studio · Phone still muted' : 'Mute in Studio · Phone already muted') :
    telemetry.micMuted ? 'Unmute microphone' : 'Mute microphone';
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
        <img src={brandIcon} width={30} height={30} alt="" />
        {section !== 'home' && <span className="brand-title">Phosphorous</span>}
      </div>
      <nav ref={tabsRef} className="tabs" aria-label="Workspace">
        {tabs.map(([id, name, Icon]) => (
          <button key={id} aria-current={section === id ? 'page' : undefined} onClick={() => navigate(id)}>
            <Icon size={15}/>{name}
          </button>
        ))}
      </nav>
      <div className="window-controls">
        {section !== 'home' && <button className="win-btn" aria-pressed={telemetry.micMuted} disabled={!telemetry.micActive}
          aria-label={muteLabel} title={muteLabel} onClick={toggleMute}>
          {telemetry.micMuted || phoneMuted ? <MicOff size={16} color="var(--coral)"/> : <Mic size={16} color={telemetry.micActive ? 'var(--sage)' : undefined}/>}
        </button>}
        <button className="win-btn theme-toggle" onClick={toggleTheme} title={themeLabel} aria-label={themeLabel}>
          {light ? <Moon size={16}/> : <Sun size={16}/>}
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
