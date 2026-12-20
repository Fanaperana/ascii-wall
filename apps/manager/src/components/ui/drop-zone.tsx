'use client';
import { Upload } from 'lucide-react';
import { useRef, useState, type DragEvent, type ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* Two ways to take files:
   - DropZone: a dashed area that also opens the file picker on click or Enter.
       <DropZone accept="image/*,.pdf" maxSize={10 * MB} multiple onFiles={upload} onReject={(r) => toast(r[0].reason, 'error')} />
   - FileDrop: wraps any area (a page, a list) and shows an overlay only while files are dragged over it.
       <FileDrop onFiles={attach}><Page … /></FileDrop>
   Both check `accept` and `maxSize` and pass the rest to onReject. */

export const MB = 1024 * 1024;

export interface Rejected {
  file: File;
  reason: string;
}

interface Rules {
  /** Same syntax as <input accept>: ".pdf,image/*". */
  accept?: string;
  /** Bytes. */
  maxSize?: number;
  multiple?: boolean;
  onFiles(files: File[]): void;
  onReject?(rejected: Rejected[]): void;
}

function fits(file: File, accept?: string): boolean {
  if (!accept) return true;
  const name = file.name.toLowerCase();
  return accept
    .split(',')
    .map((a) => a.trim().toLowerCase())
    .some((a) => (a.startsWith('.') ? name.endsWith(a) : a.endsWith('/*') ? file.type.startsWith(a.slice(0, -1)) : file.type === a));
}

const size = (b: number) => (b >= MB ? `${(b / MB).toFixed(b % MB ? 1 : 0)} MB` : `${Math.ceil(b / 1024)} KB`);

function sort(list: FileList | File[], { accept, maxSize, multiple, onFiles, onReject }: Rules) {
  const ok: File[] = [];
  const bad: Rejected[] = [];
  for (const f of Array.from(list)) {
    if (!fits(f, accept)) bad.push({ file: f, reason: `${f.name} is not an accepted type.` });
    else if (maxSize && f.size > maxSize) bad.push({ file: f, reason: `${f.name} is larger than ${size(maxSize)}.` });
    else if (!multiple && ok.length) bad.push({ file: f, reason: 'Drop one file at a time.' });
    else ok.push(f);
  }
  if (ok.length) onFiles(ok);
  if (bad.length) onReject?.(bad);
}

const hasFiles = (e: DragEvent) => Array.from(e.dataTransfer.types).includes('Files');

/** Counts enter/leave pairs, so moving over child elements does not flicker the state. */
function useDragOver(rules: Rules, disabled?: boolean) {
  const [over, setOver] = useState(false);
  const depth = useRef(0);
  const props = {
    onDragEnter: (e: DragEvent) => {
      if (disabled || !hasFiles(e)) return;
      e.preventDefault();
      depth.current++;
      setOver(true);
    },
    onDragOver: (e: DragEvent) => {
      if (disabled || !hasFiles(e)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
    },
    onDragLeave: (e: DragEvent) => {
      if (disabled || !hasFiles(e)) return;
      depth.current = Math.max(0, depth.current - 1);
      if (!depth.current) setOver(false);
    },
    onDrop: (e: DragEvent) => {
      if (disabled || !hasFiles(e)) return;
      e.preventDefault();
      depth.current = 0;
      setOver(false);
      sort(e.dataTransfer.files, rules);
    },
  };
  return { over, props };
}

export function DropZone({ title = 'Drop files here, or click to choose', hint, disabled, className, children, ...rules }: Rules & { title?: ReactNode; hint?: ReactNode; disabled?: boolean; className?: string; children?: ReactNode }) {
  const input = useRef<HTMLInputElement>(null);
  const { over, props } = useDragOver(rules, disabled);
  const auto = [rules.accept && rules.accept.split(',').map((a) => a.trim()).join(', '), rules.maxSize && `up to ${size(rules.maxSize)}`].filter(Boolean).join(' · ');
  return (
    <div
      role="button"
      tabIndex={disabled ? -1 : 0}
      aria-disabled={disabled}
      onClick={() => !disabled && input.current?.click()}
      onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && !disabled && (e.preventDefault(), input.current?.click())}
      {...props}
      className={cn(
        'flex cursor-pointer flex-col items-center justify-center gap-1.5 rounded-lg border border-dashed border-border px-4 py-6 text-center text-[13px] outline-none transition-colors hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring/40',
        over && 'border-signal bg-signal-soft hover:bg-signal-soft',
        disabled && 'pointer-events-none opacity-50',
        className,
      )}
    >
      {children ?? (
        <>
          <Upload className={cn('size-5 text-muted-foreground', over && 'text-signal')} />
          <div className="font-medium">{over ? 'Release to add' : title}</div>
          {(hint ?? auto) && <div className="text-[12px] text-faint">{hint ?? auto}</div>}
        </>
      )}
      <input
        ref={input}
        type="file"
        hidden
        accept={rules.accept}
        multiple={rules.multiple}
        onChange={(e) => {
          if (e.target.files) sort(e.target.files, rules);
          e.target.value = '';
        }}
      />
    </div>
  );
}

export function FileDrop({ label = 'Drop to add files', disabled, className, children, ...rules }: Rules & { label?: ReactNode; disabled?: boolean; className?: string; children: ReactNode }) {
  const { over, props } = useDragOver(rules, disabled);
  return (
    <div {...props} className={cn('relative', className)}>
      {children}
      {over && (
        <div className="pointer-events-none absolute inset-0 z-40 flex items-center justify-center rounded-lg border-2 border-dashed border-signal bg-signal-soft/80 text-[13px] font-medium text-signal backdrop-blur-[1px]">
          <span className="flex items-center gap-2">
            <Upload className="size-4" />
            {label}
          </span>
        </div>
      )}
    </div>
  );
}
