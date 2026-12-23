import { useLayoutEffect, useRef, type ReactNode } from 'react';

interface DialogProps {
  title: string;
  close: () => void;
  children: ReactNode;
}

// Mount only while open. Native modality keeps Tab and Escape inside the dialog.
export function StudioDialog({ title, close, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return <dialog ref={ref} className="studio-dialog" aria-label={title}
    onCancel={close} onClick={e => { if (e.target === ref.current) close(); }}>
    <div className="modal-card">{children}</div>
  </dialog>;
}

export function ConfirmDialog({ title, close, children, action, confirm }:
  DialogProps & { action: string; confirm: () => void }) {
  return <StudioDialog title={title} close={close}>
    <h2 className="section-title">{title}</h2>
    <p className="dialog-copy">{children}</p>
    <div className="page-actions">
      <button className="btn" onClick={close}>Cancel</button>
      <button className="btn btn-danger" onClick={() => { close(); confirm(); }}>{action}</button>
    </div>
  </StudioDialog>;
}
