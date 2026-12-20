import { useEffect, useMemo, useState } from 'react';
import type { CSSProperties } from 'react';
import {
  Pencil,
  Pin,
  Play,
  Plus,
  Search,
  Square,
  Trash2,
  Upload,
  Volume2,
  X,
} from 'lucide-react';
import { PrecisionSlider } from '@/components/PrecisionSlider';
import { formatDuration } from '@/services/audioApi';
import type { ActivePlaybackInfo, SoundClip } from '@/types/audio';

const SWATCH_COLORS = [
  '#A8C7FA',
  '#81C995',
  '#C58AF9',
  '#F28B82',
  '#FDD663',
  '#78D9EC',
];

const SUGGESTED_CATEGORIES = ['General', 'SFX', 'Alerts', 'Memes', 'Music', 'Voice'];

interface SoundboardViewProps {
  pins: string[];
  onPin: (id: string) => void;
  clips: SoundClip[];
  activeClips: ActivePlaybackInfo[];
  masterVolume: number;
  importing: boolean;
  onImport: () => void;
  onStarter: () => void;
  onPlay: (id: string) => void;
  onStop: (id: string) => void;
  onStopAll: () => void;
  onMasterVolumeChange: (v: number) => void;
  onUpdateClip: (params: {
    id: string;
    name: string;
    category: string;
    accentColor: string;
    volume: number;
  }) => Promise<void>;
  onDeleteClip: (id: string) => Promise<void>;
}

export function SoundboardView({
  clips, pins, onPin,
  activeClips,
  masterVolume,
  importing,
  onImport, onStarter,
  onPlay,
  onStop,
  onStopAll,
  onMasterVolumeChange,
  onUpdateClip,
  onDeleteClip,
}: SoundboardViewProps) {
  const [search, setSearch] = useState('');
  const [selectedCategory, setSelectedCategory] = useState('All');
  const [editingClip, setEditingClip] = useState<SoundClip | null>(null);
  const [editName, setEditName] = useState('');
  const [editCategory, setEditCategory] = useState('General');
  const [editColor, setEditColor] = useState('#A8C7FA');
  const [editVolume, setEditVolume] = useState(1);

  useEffect(() => {
    if (!editingClip) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setEditingClip(null);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [editingClip]);

  const activeMap = useMemo(
    () => new Map(activeClips.map((c) => [c.clipId, c])),
    [activeClips]
  );

  const categories = useMemo(() => {
    const set = new Set<string>();
    clips.forEach((c) => set.add(c.category || 'General'));
    return ['All', ...Array.from(set).sort()];
  }, [clips]);

  const filteredClips = useMemo(() => {
    const q = search.trim().toLowerCase();
    return clips.filter((c) => {
      const catOk = selectedCategory === 'All' || c.category === selectedCategory;
      const queryOk =
        !q ||
        c.name.toLowerCase().includes(q) ||
        c.category.toLowerCase().includes(q) ||
        c.format.toLowerCase().includes(q);
      return catOk && queryOk;
    });
  }, [clips, search, selectedCategory]);

  const openEditor = (clip: SoundClip) => {
    setEditingClip(clip);
    setEditName(clip.name);
    setEditCategory(clip.category);
    setEditColor(clip.accentColor);
    setEditVolume(clip.volume);
  };

  const handleSaveEdit = async () => {
    if (!editingClip) return;
    await onUpdateClip({
      id: editingClip.id,
      name: editName,
      category: editCategory,
      accentColor: editColor,
      volume: editVolume,
    });
    setEditingClip(null);
  };

  return (
    <div className="workspace">
      <div className="page-head">
        <div>
          <h1 className="page-title">Soundboard</h1>
        </div>
        <div className="page-actions">
          {activeClips.length > 0 && (
            <button className="btn btn-sm btn-danger" onClick={onStopAll}>
              <Square size={10} fill="currentColor" />
              <span>Stop all ({activeClips.length})</span>
            </button>
          )}
          <button className="btn btn-sm" onClick={onStarter} disabled={importing}>Add starter sounds</button>
          <button
            className="btn btn-sm btn-primary"
            onClick={onImport}
            disabled={importing}
          >
            <Plus size={14} />
            <span>{importing ? 'Importing...' : 'Import clips'}</span>
          </button>
        </div>
      </div>

      {/* Master Volume & Filters */}
      <div className="surface" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <PrecisionSlider
          label="Master volume"
          icon={<Volume2 size={13} style={{ color: 'var(--accent)' }} />}
          value={masterVolume}
          min={0}
          max={1.5}
          defaultValue={1}
          accent="blue"
          onChange={onMasterVolumeChange}
        />

        <div className="toolbar-strip">
          <div className="search-wrap">
            <Search size={14} className="search-icon" />
            <input
              type="text"
              className="text-input search-input"
              placeholder="Search clips"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>

          <div className="category-pills">
            {categories.map((cat) => (
              <button
                key={cat}
                className={`cat-pill ${selectedCategory === cat ? 'active' : ''}`}
                onClick={() => setSelectedCategory(cat)}
              >
                {cat}
              </button>
            ))}
          </div>
        </div>
      </div>

      {clips.length === 0 ? (
        <div className="empty-dropzone">
          <Upload size={24} style={{ color: 'var(--accent)' }} />
          <div style={{ fontSize: 15, fontWeight: 500 }}>Drop audio files here</div>
          <div className="section-meta">WAV, MP3, OGG, FLAC, M4A, or AAC</div>
          <button
            className="btn btn-sm btn-primary"
            onClick={onImport}
            disabled={importing}
          >
            <Plus size={14} />
            <span>Import files</span>
          </button>
        </div>
      ) : filteredClips.length === 0 ? (
        <div className="surface-tight" style={{ textAlign: 'center', padding: 36, color: 'var(--text-muted)' }}>
          No matching clips.
        </div>
      ) : (
        <div className="soundboard-grid">
          {filteredClips.map((clip) => {
            const playback = activeMap.get(clip.id);
            const isPlaying = Boolean(playback);
            const progress = playback?.progress ?? 0;
            const style = { '--clip-accent': clip.accentColor } as CSSProperties;

            return (
              <article
                key={clip.id}
                className={`pad-card ${isPlaying ? 'playing' : ''}`}
                style={style}
              >
                <div className="pad-top">
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div className="pad-name" title={clip.name}>
                      {clip.name}
                    </div>
                    <div className="pad-meta">
                      {clip.category} · {clip.format} ·{' '}
                      {isPlaying && playback
                        ? `${formatDuration(playback.positionSecs)}/${formatDuration(clip.durationSecs)}`
                        : formatDuration(clip.durationSecs)}
                    </div>
                  </div>

                  <div style={{ display: 'flex', gap: 2 }}>
                    <button className="icon-btn" aria-pressed={pins.includes(clip.id)}
                      title={pins.includes(clip.id) ? 'Unpin from Studio' : 'Pin to Studio'}
                      aria-label={`Pin ${clip.name} to Studio`} onClick={() => onPin(clip.id)}>
                      <Pin size={14} fill={pins.includes(clip.id) ? 'currentColor' : 'none'}/>
                    </button>
                    <button
                      className="icon-btn"
                      onClick={() => openEditor(clip)}
                      aria-label={`Edit ${clip.name}`}
                    >
                      <Pencil size={13} />
                    </button>
                    <button
                      className="icon-btn danger"
                      onClick={() => {
                        if (window.confirm(`Remove “${clip.name}” from the library?`)) void onDeleteClip(clip.id);
                      }}
                      aria-label={`Delete ${clip.name}`}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </div>

                <div
                  className="pad-wave"
                  onClick={() => (isPlaying ? onStop(clip.id) : onPlay(clip.id))}
                >
                  {(clip.waveform.length > 0 ? clip.waveform : new Array(32).fill(0.25)).map(
                    (amp, idx, arr) => {
                      const lit = isPlaying && idx / arr.length <= progress;
                      return (
                        <span
                          key={idx}
                          className={`wave-bar ${lit ? 'played' : ''}`}
                          style={{ height: `${Math.max(16, Math.round(amp * 100))}%` }}
                        />
                      );
                    }
                  )}
                </div>

                <div className="pad-footer">
                  <button
                    className={`btn btn-sm ${isPlaying ? 'btn-danger' : 'btn-tonal'}`}
                    onClick={() => (isPlaying ? onStop(clip.id) : onPlay(clip.id))}
                  >
                    {isPlaying ? (
                      <>
                        <Square size={10} fill="currentColor" />
                        <span>Stop</span>
                      </>
                    ) : (
                      <>
                        <Play size={11} fill="currentColor" />
                        <span>Play</span>
                      </>
                    )}
                  </button>

                  <span
                    style={{
                      fontFamily: 'var(--font-mono)',
                      fontSize: 11,
                      color: 'var(--text-muted)',
                    }}
                  >
                    {Math.round(clip.volume * 100)}%
                  </span>
                </div>

                {isPlaying && (
                  <div className="pad-progress">
                    <div
                      className="pad-progress-fill"
                      style={{ width: `${Math.round(progress * 100)}%` }}
                    />
                  </div>
                )}
              </article>
            );
          })}
        </div>
      )}

      {editingClip && (
        <div className="modal-backdrop" onClick={() => setEditingClip(null)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span className="section-title">Edit clip</span>
              <button className="icon-btn" onClick={() => setEditingClip(null)}>
                <X size={15} />
              </button>
            </div>

            <div>
              <label className="field-label" htmlFor="clip-edit-name">
                Name
              </label>
              <input
                id="clip-edit-name"
                type="text"
                className="text-input"
                value={editName}
                onChange={(e) => setEditName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') void handleSaveEdit();
                }}
              />
            </div>

            <div>
              <label className="field-label" htmlFor="clip-edit-category">
                Category
              </label>
              <input
                id="clip-edit-category"
                type="text"
                className="text-input"
                value={editCategory}
                onChange={(e) => setEditCategory(e.target.value)}
              />
              <div className="category-pills" style={{ marginTop: 8 }}>
                {SUGGESTED_CATEGORIES.map((cat) => (
                  <button
                    key={cat}
                    type="button"
                    className={`cat-pill ${editCategory === cat ? 'active' : ''}`}
                    onClick={() => setEditCategory(cat)}
                  >
                    {cat}
                  </button>
                ))}
              </div>
            </div>

            <PrecisionSlider
              label="Clip volume"
              value={editVolume}
              min={0}
              max={1.5}
              defaultValue={1}
              accent="blue"
              onChange={setEditVolume}
            />

            <div>
              <span className="field-label">Color</span>
              <div className="color-swatches">
                {SWATCH_COLORS.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    className={`swatch ${editColor === hex ? 'selected' : ''}`}
                    style={{ background: hex }}
                    onClick={() => setEditColor(hex)}
                  />
                ))}
              </div>
            </div>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button className="btn btn-sm btn-ghost" onClick={() => setEditingClip(null)}>
                Cancel
              </button>
              <button className="btn btn-sm btn-primary" onClick={() => void handleSaveEdit()}>
                Save
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
