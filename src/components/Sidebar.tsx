import {
  LayoutDashboard,
  Grid2x2,
  Mic,
  MicOff,
  Smartphone,
  SlidersHorizontal,
  AudioWaveform,
  Settings,
  Headphones,
} from 'lucide-react';
import type { AudioTelemetry, NavSection } from '@/types/audio';

interface SidebarProps {
  activeSection: NavSection;
  onNavigate: (section: NavSection) => void;
  clipCount: number;
  telemetry: AudioTelemetry;
  onToggleMute: () => void;
  onToggleMonitor: () => void;
}

export function Sidebar({
  activeSection,
  onNavigate,
  clipCount,
  telemetry,
  onToggleMute,
  onToggleMonitor,
}: SidebarProps) {
  const micLive = telemetry.micActive && !telemetry.micMuted;

  return (
    <aside className="sidebar">
      <nav className="nav-group" aria-label="Primary">
        <button
          className={`nav-item ${activeSection === 'dashboard' ? 'active' : ''}`}
          onClick={() => onNavigate('dashboard')}
        >
          <span className="nav-item-left">
            <LayoutDashboard size={16} />
            <span>Dashboard</span>
          </span>
        </button>

        <button
          className={`nav-item ${activeSection === 'soundboard' ? 'active' : ''}`}
          onClick={() => onNavigate('soundboard')}
        >
          <span className="nav-item-left">
            <Grid2x2 size={16} />
            <span>Soundboard</span>
          </span>
          {clipCount > 0 && <span className="nav-count">{clipCount}</span>}
        </button>

        <button
          className={`nav-item ${activeSection === 'voice' ? 'active' : ''}`}
          onClick={() => onNavigate('voice')}
        >
          <span className="nav-item-left">
            <Mic size={16} />
            <span>Voice</span>
          </span>
          <span
            className={`signal-dot ${
              telemetry.micMuted ? 'danger' : telemetry.micActive ? 'active' : ''
            }`}
          />
        </button>

        <button
          className={`nav-item ${activeSection === 'phone-mic' ? 'active' : ''}`}
          onClick={() => onNavigate('phone-mic')}
        >
          <span className="nav-item-left">
            <Smartphone size={16} />
            <span>Phone Mic</span>
          </span>
          {telemetry.phoneMicConnected && <span className="signal-dot blue" />}
        </button>
      </nav>

      <div className="nav-divider" />

      <nav className="nav-group" aria-label="Upcoming">
        <button
          className={`nav-item ${activeSection === 'mixer' ? 'active' : ''}`}
          onClick={() => onNavigate('mixer')}
        >
          <span className="nav-item-left">
            <SlidersHorizontal size={16} />
            <span>Mixer</span>
          </span>
          <span className="nav-soon">Soon</span>
        </button>

        <button
          className={`nav-item ${activeSection === 'processing' ? 'active' : ''}`}
          onClick={() => onNavigate('processing')}
        >
          <span className="nav-item-left">
            <AudioWaveform size={16} />
            <span>Processing</span>
          </span>
          <span className="nav-soon">Soon</span>
        </button>
      </nav>

      <div className="sidebar-spacer" />

      <div className="nav-group">
        <button
          className={`nav-item ${activeSection === 'settings' ? 'active' : ''}`}
          onClick={() => onNavigate('settings')}
        >
          <span className="nav-item-left">
            <Settings size={16} />
            <span>Settings</span>
          </span>
        </button>
      </div>

      {/* Calm Mic Card */}
      <div className="sidebar-mic-card">
        <div className="mic-card-top">
          <span className="mic-card-label">
            <span
              className={`signal-dot ${
                telemetry.micMuted
                  ? 'danger'
                  : telemetry.phoneMicConnected
                    ? 'blue'
                    : telemetry.micActive
                      ? 'active'
                      : ''
              }`}
            />
            <span>
              {telemetry.micMuted
                ? 'Muted'
                : telemetry.phoneMicConnected
                  ? 'Phone Mic'
                  : telemetry.micActive
                    ? 'Mic Active'
                    : 'Mic Off'}
            </span>
          </span>
          <span style={{ fontFamily: 'var(--font-mono)', fontSize: 10.5 }}>
            {telemetry.micActive ? `${Math.round(telemetry.inputDb)} dB` : '--'}
          </span>
        </div>

        <div className="mic-card-bar">
          <div
            className="mic-card-fill"
            style={{ width: `${micLive ? Math.round(telemetry.inputLevel * 100) : 0}%` }}
          />
        </div>

        <div className="mic-card-actions">
          <button
            className={`mini-pill ${telemetry.micMuted ? 'danger' : ''}`}
            onClick={onToggleMute}
          >
            {telemetry.micMuted ? <MicOff size={12} /> : <Mic size={12} />}
            <span>{telemetry.micMuted ? 'Unmute' : 'Mute'}</span>
          </button>

          <button
            className={`mini-pill ${telemetry.monitoring ? 'active' : ''}`}
            onClick={onToggleMonitor}
          >
            <Headphones size={12} />
            <span>{telemetry.monitoring ? 'Live' : 'Monitor'}</span>
          </button>
        </div>
      </div>
    </aside>
  );
}
