import { useMemo, useState } from 'react';
import type { SoundClip } from '@/types/audio';

const KEY = 'studio.pins.v1';
function loadPins(): string[] {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    if (Array.isArray(saved)) return saved.filter(id => typeof id === 'string').slice(0,4);
  } catch { /* Storage unavailable */ }
  return [];
}

export function usePads(clips: SoundClip[]) {
  const [saved, setSaved] = useState(loadPins);
  const pins = useMemo(() => saved.filter(id => clips.some(c => c.id === id)), [saved, clips]);
  const items = useMemo(() => [
    ...pins.map(id => clips.find(c => c.id === id)!),
    ...clips.filter(c => !pins.includes(c.id)),
  ].slice(0,4), [clips, pins]);
  function toggle(id: string) {
    const next = pins.includes(id) ? pins.filter(p => p !== id) : [...pins.slice(-3), id];
    setSaved(next);
    try { localStorage.setItem(KEY, JSON.stringify(next)); } catch { /* Session only */ }
  }
  return { items, pins, toggle };
}
