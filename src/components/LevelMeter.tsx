import { useEffect, useRef, useState } from 'react';

interface LevelMeterProps {
  label: string;
  level: number;
  db: number;
  clipping?: boolean;
  inactive?: boolean;
}

const SEGMENTS = 36;

export function LevelMeter({
  label,
  level,
  db,
  clipping = false,
  inactive = false,
}: LevelMeterProps) {
  const [peakIdx, setPeakIdx] = useState(-1);
  const peakHoldTime = useRef(0);

  const clamped = inactive ? 0 : Math.max(0, Math.min(1, level));
  const litCount = Math.round(clamped * SEGMENTS);

  useEffect(() => {
    if (inactive || peakIdx < litCount - 1) {
      setPeakIdx(litCount - 1);
      peakHoldTime.current = performance.now();
      return;
    }
    if (peakIdx === litCount - 1) {
      peakHoldTime.current = performance.now();
      return;
    }
    const delay = Math.max(32, 650 - (performance.now() - peakHoldTime.current));
    const timer = window.setTimeout(() => setPeakIdx(idx => Math.max(-1,idx - 1)), delay);
    return () => window.clearTimeout(timer);
  }, [litCount, peakIdx, inactive]);

  return (
    <div className="meter-wrap">
      <div className="meter-meta">
        <span className="meter-name">{label}</span>
        <span className="meter-db">
          {clipping && !inactive && <span className="clip-tag">CLIP</span>}
          <span>{inactive ? '-- dB' : `${db.toFixed(1)} dB`}</span>
        </span>
      </div>
      <div
        className="led-strip"
        role="meter"
        aria-label={label}
        aria-valuenow={Math.round(clamped * 100)}
      >
        {Array.from({ length: SEGMENTS }).map((_, i) => {
          const isLit = i < litCount;
          const isPeakHold = !inactive && i === peakIdx && peakIdx >= 0;

          let segClass = 'led-seg';
          if (isPeakHold) {
            segClass += ' peak-hold';
          } else if (isLit) {
            const pct = i / SEGMENTS;
            if (pct > 0.88) segClass += ' lit-peak';
            else if (pct > 0.72) segClass += ' lit-warn';
            else if (pct > 0.45) segClass += ' lit-mid';
            else segClass += ' lit-low';
          }

          return <div key={i} className={segClass} />;
        })}
      </div>
    </div>
  );
}
