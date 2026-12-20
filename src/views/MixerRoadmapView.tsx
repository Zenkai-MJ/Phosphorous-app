import { GitBranch, Mic, SlidersHorizontal, Zap } from 'lucide-react';

export function MixerRoadmapView() {
  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Mixer</h1>
          <p className="page-subtitle">Per-application audio routing and volume control.</p>
        </div>
        <span className="roadmap-pill">Planned · v0.2</span>
      </div>

      <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="cols-2">
          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <SlidersHorizontal size={15} style={{ color: 'var(--accent)' }} />
              <span>Per-app volume &amp; mute</span>
            </div>
            <div className="roadmap-item-desc">
              Independent faders and mute toggles for each running Windows application.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <GitBranch size={15} style={{ color: 'var(--sage)' }} />
              <span>Device output routing</span>
            </div>
            <div className="roadmap-item-desc">
              Route apps individually — e.g. Spotify to Speakers, Discord to Headset.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <Zap size={15} style={{ color: 'var(--accent)' }} />
              <span>Automatic launch rules</span>
            </div>
            <div className="roadmap-item-desc">
              Apply saved output devices and volume levels automatically when apps start.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <Mic size={15} style={{ color: 'var(--sage)' }} />
              <span>Per-app input selection</span>
            </div>
            <div className="roadmap-item-desc">
              Choose specific hardware or virtual microphones on a per-app basis.
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
