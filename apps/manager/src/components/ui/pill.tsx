'use client';
import { X, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** Colour means something: green ok, amber warning, red error, blue info, purple AI, signal = selection/brand. */
export type Tone = 'gray' | 'green' | 'amber' | 'red' | 'blue' | 'purple' | 'pink' | 'teal' | 'signal';

export const toneClass: Record<Tone, string> = {
  gray: 'bg-gray-soft text-muted-foreground',
  green: 'bg-green-soft text-green',
  amber: 'bg-amber-soft text-amber',
  red: 'bg-red-soft text-red',
  blue: 'bg-blue-soft text-blue',
  purple: 'bg-purple-soft text-purple',
  pink: 'bg-pink-soft text-pink',
  teal: 'bg-teal-soft text-teal',
  signal: 'bg-signal-soft text-signal',
};

export const toneText: Record<Tone, string> = {
  gray: 'text-muted-foreground',
  green: 'text-green',
  amber: 'text-amber',
  red: 'text-red',
  blue: 'text-blue',
  purple: 'text-purple',
  pink: 'text-pink',
  teal: 'text-teal',
  signal: 'text-signal',
};

/** Solid fills: colour dots, swatches, legend marks. Gray uses the faint grey, so it reads as "no colour". */
export const toneSolid: Record<Tone, string> = {
  gray: 'bg-faint',
  green: 'bg-green',
  amber: 'bg-amber',
  red: 'bg-red',
  blue: 'bg-blue',
  purple: 'bg-purple',
  pink: 'bg-pink',
  teal: 'bg-teal',
  signal: 'bg-signal',
};

/** h-5 soft status pill. Give a status an icon too, not colour alone. */
export function Pill({ tone = 'gray', icon: Icon, children, className, title, spin }: { tone?: Tone; icon?: LucideIcon; children: ReactNode; className?: string; title?: string; spin?: boolean }) {
  return (
    <span title={title} className={cn('inline-flex h-5 max-w-full shrink-0 items-center gap-1 truncate rounded px-1.5 text-[12px] font-medium leading-none', toneClass[tone], className)}>
      {Icon && <Icon className={cn('size-3 shrink-0', spin && 'animate-spin')} />}
      {/* leading-4: a 12px line box would clip descenders (g, q) under overflow:hidden. */}
      <span className="truncate leading-4">{children}</span>
    </span>
  );
}

const TAG_TONES: Tone[] = ['blue', 'green', 'purple', 'amber', 'teal', 'pink', 'red', 'gray'];

/** A stable colour for a user-made tag, from a hash of its name. */
export function tagTone(tag: string): Tone {
  let h = 0;
  for (const c of tag) h = (h * 31 + c.charCodeAt(0)) | 0;
  return TAG_TONES[Math.abs(h) % TAG_TONES.length]!;
}

/** `#tag` pill. `onClick` filters by the tag, `onRemove` shows an × (a real button, reachable by keyboard). */
export function TagPill({ tag, onClick, onRemove, active }: { tag: string; onClick?: () => void; onRemove?: () => void; active?: boolean }) {
  const remove = (e: { stopPropagation(): void }) => {
    e.stopPropagation();
    onRemove?.();
  };
  const x = 'inline-flex shrink-0 rounded-sm p-px opacity-60 outline-none hover:bg-current/15 hover:opacity-100 focus-visible:opacity-100 focus-visible:ring-1 focus-visible:ring-current';
  const pill = (
    <span
      className={cn(
        'inline-flex h-5 max-w-full shrink-0 items-center gap-0.5 rounded px-1.5 text-[12px] font-medium leading-none',
        toneClass[tagTone(tag)],
        onClick && 'cursor-pointer transition hover:brightness-110',
        active && 'ring-1 ring-current/50',
        onRemove && 'pr-0.5',
      )}
    >
      <span className="truncate leading-4">
        <span className="opacity-60">#</span>
        {tag}
      </span>
      {onRemove &&
        // Inside the filter button a nested <button> is invalid HTML, so it is a focusable span there.
        (onClick ? (
          <span role="button" tabIndex={0} aria-label={`Remove ${tag}`} onClick={remove} onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), remove(e))} className={x}>
            <X className="size-3" />
          </span>
        ) : (
          <button type="button" aria-label={`Remove ${tag}`} onClick={remove} className={x}>
            <X className="size-3" />
          </button>
        ))}
    </span>
  );
  if (!onClick) return pill;
  return (
    <button
      type="button"
      title={`Show everything tagged ${tag}`}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className="inline-flex max-w-full"
    >
      {pill}
    </button>
  );
}
