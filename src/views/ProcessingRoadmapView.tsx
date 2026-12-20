import { AudioWaveform, Gauge, Headphones, ShieldCheck } from 'lucide-react';

export function ProcessingRoadmapView() {
  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Audio Processing</h1>
          <p className="page-subtitle">Real-time Rust DSP rack for voice and system audio.</p>
        </div>
        <span className="roadmap-pill">Planned · v0.3</span>
      </div>

      <section className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="cols-2">
          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <AudioWaveform size={15} style={{ color: 'var(--accent)' }} />
              <span>System-wide equalizer</span>
            </div>
            <div className="roadmap-item-desc">
              Parametric EQ with per-device presets and instant A/B bypass.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <ShieldCheck size={15} style={{ color: 'var(--sage)' }} />
              <span>Noise suppression &amp; gate</span>
            </div>
            <div className="roadmap-item-desc">
              Filter background room noise with tunable attack and release.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <Gauge size={15} style={{ color: 'var(--accent)' }} />
              <span>Compressor, limiter &amp; normalizer</span>
            </div>
            <div className="roadmap-item-desc">
              Keep vocal loudness consistent while preventing digital clipping.
            </div>
          </div>

          <div className="roadmap-item">
            <div className="roadmap-item-title">
              <Headphones size={15} style={{ color: 'var(--sage)' }} />
              <span>Monitor latency &amp; spatial audio</span>
            </div>
            <div className="roadmap-item-desc">
              Adjustable buffer sizing and virtual surround sound toggle.
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
