import type { CSSProperties, ReactNode } from 'react';
import { gainToDbString } from '@/services/audioApi';

interface PrecisionSliderProps {
  label: string;
  icon?: ReactNode;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  defaultValue?: number;
  accent?: 'blue' | 'sage' | 'coral';
  disabled?: boolean;
  percentOnly?: boolean;
  onChange: (value: number) => void;
}

export function PrecisionSlider({
  label,
  icon,
  value,
  min = 0,
  max = 2,
  step = 0.01,
  defaultValue = 1,
  accent = 'blue',
  disabled = false,
  percentOnly = false,
  onChange,
}: PrecisionSliderProps) {
  const ratio = Math.max(0, Math.min(1, (value - min) / (max - min)));
  const unityRatio = Math.max(0, Math.min(1, (defaultValue - min) / (max - min)));
  const color = accent === 'blue' ? 'var(--accent)' : `var(--${accent})`;

  const customVars = {
    '--thumb-accent': color,
  } as CSSProperties;

  return (
    <div className="slider-block" style={{ ...customVars, opacity: disabled ? 0.45 : 1 }}>
      <div className="slider-header">
        <span className="slider-label">
          {icon}
          <span>{label}</span>
        </span>
        <div className="slider-readout">
          <span className="slider-pct">{Math.round(value * 100)}%</span>
          {!percentOnly && <span className="slider-db">{gainToDbString(value)}</span>}
        </div>
      </div>

      <div
        className="slider-track-wrap"
        onDoubleClick={() => {
          if (!disabled) onChange(defaultValue);
        }}
        title="Double-click to reset to 100%"
      >
        <div className="slider-rail">
          <div
            className="slider-fill"
            style={{
              width: `${ratio * 100}%`,
              background: color,
            }}
          />
        </div>
        <div
          className="slider-detent"
          style={{ left: `calc(${unityRatio * 100}% - 1px)` }}
        />
        <input
          type="range"
          className="precision-range"
          min={min}
          max={max}
          step={step}
          value={value}
          disabled={disabled}
          onChange={(e) => onChange(parseFloat(e.target.value))}
          aria-valuetext={`${Math.round(value * 100)} percent${percentOnly ? '' : `, ${gainToDbString(value)}`}`}
          aria-label={label}
        />
      </div>
    </div>
  );
}
