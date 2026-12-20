// One look setting. A slider shows its value as a field you can type into; a few short choices
// are a toggle row, more are a select; the color is a palette with a picker. A changed setting
// shows an accent dot and, on hover, a reset button.
import { RotateCcw } from 'lucide-react';
import { useState, type KeyboardEvent, type ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { Select } from '@/components/ui/select';
import { Slider } from '@/components/ui/slider';
import { ToggleGroup } from '@/components/ui/toggle-group';
import type { Knob, Value } from '@/lib/api';
import { ColorField } from './ColorField';

/** A toggle row only when every label fits a quarter of the 336 px panel on one line. */
function fitsToggles(options: [string, string][]): boolean {
  return options.length <= 4 && options.every(([, l]) => l.length <= Math.floor(40 / options.length));
}

function decimals(step: number): number {
  return step >= 1 ? 0 : Math.min(3, String(step).split('.')[1]?.length ?? 2);
}

/** `onChange(v, done)`: `done` is false only while a slider is dragged. */
export function KnobRow({ knob, value, onChange }: { knob: Knob; value: Value | undefined; onChange(v: Value, done: boolean): void }) {
  const current = value ?? knob.default;
  const changed = current !== knob.default;
  const c = knob.control;

  let body: ReactNode;
  let right: ReactNode = null;
  if (c.kind === 'range') {
    const n = typeof current === 'number' ? current : Number(current);
    right = <NumberField value={n} min={c.min} max={c.max} step={c.step} label={knob.label} onCommit={(v) => onChange(v, true)} />;
    body = <Slider value={[n]} min={c.min} max={c.max} step={c.step} onValueChange={([v]) => onChange(v, false)} onValueCommit={([v]) => onChange(v, true)} aria-label={knob.label} />;
  } else if (c.kind === 'choice') {
    const text = String(current);
    body = fitsToggles(c.options) ? (
      <ToggleGroup className="flex w-full [&>*]:flex-1" value={text} onValueChange={(v) => v && onChange(v, true)} aria-label={knob.label} items={c.options.map(([v, l]) => ({ value: v, label: l }))} />
    ) : (
      <Select className="w-full" aria-label={knob.label} value={text} onChange={(e) => onChange(e.target.value, true)}>
        {!c.options.some(([v]) => v === text) && <option value={text}>Custom</option>}
        {c.options.map(([v, l]) => (
          <option key={v} value={v}>
            {l}
          </option>
        ))}
      </Select>
    );
  } else {
    body = <ColorField value={String(current)} options={c.options} onChange={(v) => onChange(v, true)} />;
  }

  return (
    <div className="group/knob flex flex-col gap-1.5">
      <div className="flex h-6 items-center gap-1.5">
        <span className="truncate text-[13px]" title={knob.hint || undefined}>
          {knob.label}
        </span>
        {changed && <span className="size-1.5 shrink-0 rounded-full bg-signal" aria-label="changed" />}
        {knob.hint && <span className="truncate text-[12px] text-faint">{knob.hint}</span>}
        <span className="ml-auto flex shrink-0 items-center gap-0.5">
          {changed && (
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`Reset ${knob.label}`}
              title="Reset to default"
              className="opacity-0 transition-opacity group-hover/knob:opacity-100 focus-visible:opacity-100"
              onClick={() => onChange(knob.default, true)}
            >
              <RotateCcw className="size-3" />
            </Button>
          )}
          {right}
        </span>
      </div>
      {body}
    </div>
  );
}

/** The slider's value: reads as text, edits as a field (Enter or blur applies, Escape cancels,
 *  arrow keys step). Out-of-range input is clamped. */
function NumberField({ value, min, max, step, label, onCommit }: { value: number; min: number; max: number; step: number; label: string; onCommit(v: number): void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const places = decimals(step);
  const apply = (text: string) => {
    setDraft(null);
    const n = Number(text);
    if (text.trim() === '' || !Number.isFinite(n)) return;
    const snapped = Math.round(Math.min(max, Math.max(min, n)) / step) * step;
    const v = Number(snapped.toFixed(places));
    if (v !== value) onCommit(v);
  };
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') e.currentTarget.blur();
    else if (e.key === 'Escape') {
      setDraft(null);
      e.currentTarget.blur();
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const n = Number(draft ?? value) + (e.key === 'ArrowUp' ? step : -step) * (e.shiftKey ? 10 : 1);
      setDraft(Math.min(max, Math.max(min, n)).toFixed(places));
    }
  };
  return (
    <input
      aria-label={`${label} value`}
      inputMode="decimal"
      value={draft ?? value.toFixed(places)}
      onFocus={(e) => {
        setDraft(value.toFixed(places));
        e.currentTarget.select();
      }}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={(e) => draft !== null && apply(e.target.value)}
      onKeyDown={onKey}
      className="h-6 w-14 rounded-md border border-transparent bg-transparent px-1.5 text-right text-[12px] tabular-nums outline-none transition-colors hover:border-border focus:border-ring focus:bg-card"
    />
  );
}
