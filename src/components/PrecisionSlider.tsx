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
  onChange: (value: number) => void;
}

const ACCENT_MAP = {
  blue: {
    fill: '#a8c7fa',
    thumb: '#a8c7fa',
  },
  sage: {
    fill: '#81c995',
    thumb: '#81c995',
  },
  coral: {
    fill: '#f28b82',
    thumb: '#f28b82',
  },
};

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
  onChange,
}: PrecisionSliderProps) {
  const ratio = Math.max(0, Math.min(1, (value - min) / (max - min)));
  const unityRatio = Math.max(0, Math.min(1, (defaultValue - min) / (max - min)));
  const colors = ACCENT_MAP[accent];

  const customVars = {
    '--thumb-accent': colors.thumb,
  } as CSSProperties;

  return (
    <div className="slider-block" style={{ opacity: disabled ? 0.45 : 1 }}>
      <div className="slider-header">
        <span className="slider-label">
          {icon}
          <span>{label}</span>
        </span>
        <div className="slider-readout">
          <span className="slider-pct">{Math.round(value * 100)}%</span>
          <span className="slider-db">{gainToDbString(value)}</span>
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
              background: colors.fill,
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
          style={customVars}
          min={min}
          max={max}
          step={step}
          value={value}
          disabled={disabled}
          onChange={(e) => onChange(parseFloat(e.target.value))}
          aria-label={label}
        />
      </div>
    </div>
  );
}
