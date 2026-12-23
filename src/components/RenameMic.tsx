import { useRef, useState } from 'react';
import { Pencil } from 'lucide-react';
import type { VirtualMicState } from '@/types/audio';

export function RenameMic({ mic, save }: {
  mic: VirtualMicState;
  save: (current: string, name: string) => Promise<void>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [name, setName] = useState('');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const current = mic.captureDeviceName;
  if (!current || !mic.canRename) return null;
  const label = current.replace(/ \(VB-Audio Virtual Cable\)$/, '');
  return <>
    <button className="btn btn-sm btn-tonal" onClick={() => {
      setName(label);
      setError('');
      dialog.current?.showModal();
    }}><Pencil size={13}/>Rename mic</button>
    <dialog className="studio-dialog" ref={dialog} aria-labelledby="rename-title"
      onCancel={event => { if (saving) event.preventDefault(); }}>
      <form className="modal-card" onSubmit={async event => {
        event.preventDefault();
        if (!name.trim() || name.trim() === label || saving) return;
        setSaving(true);
        setError('');
        try {
          await save(current, name.trim());
          dialog.current?.close();
        } catch (err) {
          setError(String(err));
        } finally {
          setSaving(false);
        }
      }}>
        <label id="rename-title" htmlFor="mic-name" className="section-title">Rename virtual mic</label>
        <input className="text-input" autoFocus id="mic-name" value={name} disabled={saving}
          onFocus={event => event.target.select()} required maxLength={48}
          onChange={event => setName(event.target.value)} />
        <div className="section-meta">This changes the recording device name in Windows and other apps.
          {name.trim() && <strong>{name.trim()} (VB-Audio Virtual Cable)</strong>}
        </div>
        {error && <div role="alert">{error}</div>}
        <div className="page-actions">
          <button type="button" className="btn" disabled={saving} onClick={() => dialog.current?.close()}>Cancel</button>
          <button className="btn btn-primary" disabled={saving || !name.trim() || name.trim() === label}>
            {saving ? 'Saving…' : 'Save name'}
          </button>
        </div>
      </form>
    </dialog>
  </>;
}
