'use client';
import { CheckCircle2, CircleAlert, X } from 'lucide-react';
import { createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode } from 'react';

type ToastKind = 'success' | 'error';
interface ToastItem {
  id: number;
  text: string;
  kind: ToastKind;
  /** Fading out; removed when the exit animation ends. */
  leaving?: boolean;
}

const EXIT_MS = 120;

const ToastContext = createContext<(text: string, kind?: ToastKind) => void>(() => {});

/** `const toast = useToast(); toast('Saved'); toast('Could not save: disk full. Free some space and try again.', 'error')` */
export const useToast = () => useContext(ToastContext);

/** Bottom-right stack. Success vanishes after 3.5s; errors stay until dismissed. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const next = useRef(1);
  const dismiss = useCallback((id: number) => {
    setItems((all) => all.map((t) => (t.id === id ? { ...t, leaving: true } : t)));
    setTimeout(() => setItems((all) => all.filter((t) => t.id !== id)), EXIT_MS);
  }, []);
  const push = useCallback(
    (text: string, kind: ToastKind = 'success') => {
      const id = next.current++;
      setItems((all) => [...all.slice(-3), { id, text, kind }]);
      // Errors stay until read, because they explain why something did not happen.
      if (kind === 'success') setTimeout(() => dismiss(id), 3500);
    },
    [dismiss],
  );
  const value = useMemo(() => push, [push]);
  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="pointer-events-none fixed bottom-4 right-4 z-[60] flex w-[420px] max-w-[calc(100vw-32px)] flex-col gap-2" aria-live="polite">
        {items.map((t) => (
          <div key={t.id} role="status" className="pointer-events-auto flex items-start gap-2 rounded-xl border border-border bg-popover p-2.5 text-[13px] shadow-lg animate-in fade-in slide-in-from-bottom-1 data-[leaving]:animate-out data-[leaving]:fade-out data-[leaving]:slide-out-to-right-2 data-[leaving]:fill-mode-forwards data-[leaving]:duration-[120ms]" data-leaving={t.leaving || undefined}>
            {t.kind === 'success' ? <CheckCircle2 className="mt-px size-4 shrink-0 text-green" /> : <CircleAlert className="mt-px size-4 shrink-0 text-red" />}
            <div className="max-h-40 min-w-0 flex-1 overflow-auto whitespace-pre-wrap break-words">{t.text}</div>
            <button type="button" aria-label="Dismiss" onClick={() => dismiss(t.id)} className="rounded p-0.5 text-faint hover:bg-hover hover:text-foreground">
              <X className="size-3.5" />
            </button>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}
