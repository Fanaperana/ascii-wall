'use client';
import { Slider as S } from 'radix-ui';
import { cn } from '@/lib/utils';

/* A number in a range. Pass two values for a range with two thumbs. Show the value next to it:
   a slider alone is not precise.
   <Slider value={[volume]} onValueChange={([v]) => setVolume(v)} max={100} aria-label="Volume" /> */

export function Slider({ value, onValueChange, onValueCommit, min = 0, max = 100, step = 1, disabled, className, 'aria-label': ariaLabel }: { value: number[]; onValueChange(v: number[]): void; onValueCommit?(v: number[]): void; min?: number; max?: number; step?: number; disabled?: boolean; className?: string; 'aria-label'?: string }) {
  return (
    <S.Root value={value} onValueChange={onValueChange} onValueCommit={onValueCommit} min={min} max={max} step={step} disabled={disabled} className={cn('relative flex h-5 w-full touch-none select-none items-center data-[disabled]:opacity-50', className)}>
      <S.Track className="relative h-1 grow overflow-hidden rounded-full bg-muted">
        <S.Range className="absolute h-full bg-signal" />
      </S.Track>
      {value.map((_, i) => (
        <S.Thumb key={i} aria-label={value.length > 1 ? `${ariaLabel ?? 'Value'} ${i ? 'maximum' : 'minimum'}` : ariaLabel} className="block size-3.5 rounded-full border border-signal bg-card shadow-sm outline-none transition-[box-shadow] hover:ring-4 hover:ring-signal/15 focus-visible:ring-4 focus-visible:ring-ring/40" />
      ))}
    </S.Root>
  );
}
