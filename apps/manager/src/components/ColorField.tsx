// The ink color: a palette tile for each named mode, and a custom tile that opens a real
// color picker (saturation area, hue strip, hex field). Swatch colors are wallpaper data,
// not interface chrome, so they are the only raw colors in the app.
import { Check, Image, Pipette } from 'lucide-react';
import { useState } from 'react';
import { HexColorPicker } from 'react-colorful';
import { Input } from '@/components/ui/input';
import { Popover } from '@/components/ui/popover';
import { cn } from '@/lib/utils';

const HEX = /^#[0-9a-f]{6}$/i;

/** The mode that keeps the picture's own colors: its tile shows a picture, not sample dots. */
const ORIGINAL = 'full';

/** What each other named mode looks like, as three sample dots (dark, mid, light). */
const SAMPLES: Record<string, [string, string, string]> = {
  vivid: ['#1f7bff', '#ffc21f', '#ff3b2f'],
  grayscale: ['#555555', '#9a9a9a', '#e6e6e6'],
  matrix: ['#0f5a24', '#22b24c', '#7dff9c'],
  amber: ['#6e460c', '#c48420', '#ffd678'],
};

/** Presets in the picker: colors that read well as glyph ink on black. */
const PRESETS = ['#46ff78', '#00e5ff', '#ff4fd8', '#ffb000', '#ff5a3c', '#9b7bff', '#f2f2f2'];

function Dots({ colors }: { colors: string[] }) {
  return (
    <span className="flex -space-x-1">
      {colors.map((c) => (
        <span key={c} className="size-3 rounded-full ring-2 ring-card" style={{ background: c }} />
      ))}
    </span>
  );
}

export function ColorField({ value, options, onChange }: { value: string; options: [string, string][]; onChange(v: string): void }) {
  const custom = HEX.test(value);
  // The last custom color, kept while a named mode is on so the custom tile can bring it back.
  const [kept, setKept] = useState('#46ff78');
  const hex = custom ? value : kept;
  // The hex field's text while it holds something that is not a full color yet.
  const [draft, setDraft] = useState<string | null>(null);

  const pick = (c: string) => {
    const v = c.toLowerCase();
    setKept(v);
    setDraft(null);
    onChange(v);
  };

  return (
    <div className="grid grid-cols-3 gap-1.5" role="radiogroup" aria-label="Color">
      {options.map(([v, label]) => {
        const on = value === v;
        return (
          <button
            key={v}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onChange(v)}
            title={v === ORIGINAL ? "The picture's own colors; very dark ones are lifted so glyphs stay visible" : undefined}
            className={cn(
              'flex h-14 flex-col items-start justify-between rounded-lg border bg-card px-2 py-1.5 text-left text-[12px] outline-none transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/40',
              on ? 'border-signal text-foreground' : 'border-border text-muted-foreground',
            )}
          >
            <span className="flex w-full items-center justify-between">
              {v === ORIGINAL ? <Image className="size-3.5 text-muted-foreground" /> : <Dots colors={SAMPLES[v] ?? ['#888888']} />}
              {on && <Check className="size-3 text-signal" />}
            </span>
            <span className="w-full truncate">{label}</span>
          </button>
        );
      })}
      <Popover
        align="end"
        className="w-60"
        trigger={
          <button
            type="button"
            role="radio"
            aria-checked={custom}
            onClick={() => !custom && onChange(hex)}
            className={cn(
              'flex h-14 flex-col items-start justify-between rounded-lg border bg-card px-2 py-1.5 text-left text-[12px] outline-none transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/40',
              custom ? 'border-signal text-foreground' : 'border-border text-muted-foreground',
            )}
          >
            <span className="flex w-full items-center justify-between">
              <span className="size-3.5 rounded-full ring-1 ring-border" style={{ background: hex }} />
              <Pipette className="size-3" />
            </span>
            <span className="w-full truncate font-mono">{custom ? hex : 'Custom'}</span>
          </button>
        }
      >
        <div className="flex flex-col gap-3 [&_.react-colorful]:h-40 [&_.react-colorful]:w-full [&_.react-colorful\_\_hue]:mt-2 [&_.react-colorful\_\_hue]:h-3 [&_.react-colorful\_\_hue]:rounded-full [&_.react-colorful\_\_pointer]:size-4 [&_.react-colorful\_\_saturation]:rounded-lg">
          <HexColorPicker color={hex} onChange={pick} />
          <div className="flex items-center gap-2">
            <span className="size-8 shrink-0 rounded-md ring-1 ring-border" style={{ background: hex }} />
            <Input
              className="font-mono"
              aria-label="Hex color"
              value={draft ?? hex}
              spellCheck={false}
              onChange={(e) => {
                if (HEX.test(e.target.value)) pick(e.target.value);
                else setDraft(e.target.value);
              }}
            />
          </div>
          {draft !== null && <div className="-mt-2 text-[12px] text-red">Use #rrggbb</div>}
          <div className="flex justify-between">
            {PRESETS.map((c) => (
              <button
                key={c}
                type="button"
                aria-label={c}
                title={c}
                onClick={() => pick(c)}
                className={cn('size-6 rounded-full outline-none ring-offset-2 ring-offset-popover transition-shadow hover:ring-2 hover:ring-border focus-visible:ring-2 focus-visible:ring-ring', hex === c && 'ring-2 ring-signal')}
                style={{ background: c }}
              />
            ))}
          </div>
        </div>
      </Popover>
    </div>
  );
}
