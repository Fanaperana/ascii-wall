// One look setting: a slider with its value, a toggle row for a few choices, a select for
// more, or a palette with a custom color. A changed value shows a reset button.
import { RotateCcw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Slider } from '@/components/ui/slider';
import { ToggleGroup } from '@/components/ui/toggle-group';
import type { Knob, Value } from '@/lib/api';

const CUSTOM = 'custom';
const HEX = /^#[0-9a-f]{6}$/i;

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
  const reset = changed && (
    <Button variant="ghost" size="icon-sm" aria-label={`Reset ${knob.label}`} title="Reset" onClick={() => onChange(knob.default, true)}>
      <RotateCcw className="size-3" />
    </Button>
  );
  const head = (right?: React.ReactNode) => (
    <div className="flex h-6 items-center gap-1">
      <span className="truncate text-[12px] text-muted-foreground" title={knob.hint || undefined}>
        {knob.label}
      </span>
      <span className="ml-auto flex items-center gap-1">
        {reset}
        {right}
      </span>
    </div>
  );

  if (c.kind === 'range') {
    const n = typeof current === 'number' ? current : Number(current);
    return (
      <div>
        {head(<span className="w-10 text-right text-[12px] tabular-nums">{n.toFixed(decimals(c.step))}</span>)}
        <Slider value={[n]} min={c.min} max={c.max} step={c.step} onValueChange={([v]) => onChange(v, false)} onValueCommit={([v]) => onChange(v, true)} aria-label={knob.label} />
        {knob.hint && <div className="mt-0.5 truncate text-[12px] text-faint">{knob.hint}</div>}
      </div>
    );
  }

  if (c.kind === 'choice') {
    const text = String(current);
    const control =
      fitsToggles(c.options) ? (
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
    return (
      <div>
        {head()}
        {control}
        {knob.hint && <div className="mt-0.5 truncate text-[12px] text-faint">{knob.hint}</div>}
      </div>
    );
  }

  return <ColorRow knob={knob} value={String(current)} head={head()} onChange={(v) => onChange(v, true)} />;
}

function ColorRow({ knob, value, head, onChange }: { knob: Knob; value: string; head: React.ReactNode; onChange(v: Value): void }) {
  const opts = knob.control.kind === 'color' ? knob.control.options : [];
  const named = opts.some(([v]) => v === value);
  const [hex, setHex] = useState(named ? '#46ff78' : value);
  useEffect(() => {
    if (!named) setHex(value);
  }, [named, value]);
  return (
    <div>
      {head}
      <div className="flex gap-2">
        <Select className="min-w-0 flex-1" aria-label={knob.label} value={named ? value : CUSTOM} onChange={(e) => onChange(e.target.value === CUSTOM ? hex : e.target.value)}>
          {opts.map(([v, l]) => (
            <option key={v} value={v}>
              {l}
            </option>
          ))}
          <option value={CUSTOM}>Custom</option>
        </Select>
        {!named && (
          <Input
            className="w-28 font-mono"
            aria-label="Custom color"
            value={hex}
            spellCheck={false}
            onChange={(e) => {
              setHex(e.target.value);
              if (HEX.test(e.target.value)) onChange(e.target.value.toLowerCase());
            }}
          />
        )}
      </div>
      {!named && !HEX.test(hex) && <div className="mt-0.5 text-[12px] text-red">Use #rrggbb</div>}
    </div>
  );
}
