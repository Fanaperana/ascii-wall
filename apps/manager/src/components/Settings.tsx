// The look panel: one tab per group, a filter across every setting, and a reset for the group.
// Changes write look.toml at most every 120 ms per setting (the last value always lands), and
// the wallpaper reloads live.
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import { RotateCcw, Search, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatedTabs } from '@/components/ui/animated-tabs';
import { Button } from '@/components/ui/button';
import { Empty } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import type { Knob, Value } from '@/lib/api';
import { KnobRow } from './KnobRow';

const EVERY_MS = 120;

function useThrottled(send: (key: string, v: Value) => void) {
  const timers = useRef(new Map<string, { at: number; next?: Value; timer?: number }>());
  useEffect(() => () => timers.current.forEach((t) => clearTimeout(t.timer)), []);
  return (key: string, v: Value) => {
    const t = timers.current.get(key) ?? { at: 0 };
    timers.current.set(key, t);
    const wait = t.at + EVERY_MS - Date.now();
    if (wait <= 0) {
      t.at = Date.now();
      send(key, v);
      return;
    }
    t.next = v;
    if (t.timer === undefined)
      t.timer = window.setTimeout(() => {
        t.timer = undefined;
        t.at = Date.now();
        if (t.next !== undefined) send(key, t.next);
        t.next = undefined;
      }, wait);
  };
}

function matches(k: Knob, q: string): boolean {
  return [k.label, k.hint, k.group, k.key].some((s) => s.toLowerCase().includes(q));
}

export function Settings({ schema, values, onChange, send }: { schema: Knob[]; values: Record<string, Value>; onChange(key: string, v: Value): void; send(key: string, v: Value): void }) {
  const groups = useMemo(() => {
    const out = new Map<string, Knob[]>();
    for (const k of schema) out.set(k.group, [...(out.get(k.group) ?? []), k]);
    return [...out];
  }, [schema]);
  const [tab, setTab] = useState('');
  const [query, setQuery] = useState('');
  const reduce = useReducedMotion();
  const throttled = useThrottled(send);
  const active = tab || groups[0]?.[0] || '';
  const isChanged = (k: Knob) => values[k.key] !== undefined && values[k.key] !== k.default;

  const set = (k: Knob, v: Value, done: boolean) => {
    onChange(k.key, v);
    if (k.on_release) {
      if (done) send(k.key, v);
    } else throttled(k.key, v);
  };
  const reset = (knobs: Knob[]) => knobs.filter(isChanged).forEach((k) => set(k, k.default, true));

  const q = query.trim().toLowerCase();
  const shown: [string, Knob[]][] = q ? groups.map(([g, ks]): [string, Knob[]] => [g, ks.filter((k) => matches(k, q))]).filter(([, ks]) => ks.length) : groups.filter(([g]) => g === active);
  const changedHere = shown.flatMap(([, ks]) => ks).filter(isChanged);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-col gap-2 border-b border-border px-3 pt-1 pb-2">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-faint" />
          <Input className="pr-8 pl-8" placeholder="Filter settings" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Filter settings" />
          {query && (
            <Button variant="ghost" size="icon-sm" className="absolute top-1/2 right-1 -translate-y-1/2" aria-label="Clear filter" onClick={() => setQuery('')}>
              <X className="size-3" />
            </Button>
          )}
        </div>
        {!q && (
          <AnimatedTabs
            variant="segmented"
            className="flex w-full [&>button]:flex-1 [&>button]:px-1"
            value={active}
            onValueChange={setTab}
            aria-label="Setting groups"
            items={groups.map(([g, ks]) => ({
              value: g,
              // A changed group gets a dot, not a count: six counts do not fit the panel.
              label: (
                <span className="relative">
                  {g}
                  {ks.some(isChanged) && <span className="absolute -top-0.5 -right-1.5 size-1.5 rounded-full bg-signal" aria-label="changed" />}
                </span>
              ),
            }))}
          />
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={q ? `q:${q}` : active}
            initial={reduce ? false : { opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduce ? undefined : { opacity: 0 }}
            transition={{ duration: 0.15, ease: 'easeOut' }}
            className="flex flex-col gap-4 px-3 pt-3 pb-6"
          >
            {shown.length === 0 && <Empty icon={Search} size="sm" title="No setting matches">Nothing is called "{query.trim()}"</Empty>}
            {shown.map(([g, ks]) => (
              <section key={g} className="flex flex-col gap-3.5">
                {q && <div className="text-[12px] font-medium text-faint">{g}</div>}
                {ks.map((k) => (
                  <KnobRow key={k.key} knob={k} value={values[k.key]} onChange={(v, done) => set(k, v, done)} />
                ))}
              </section>
            ))}
            {changedHere.length > 0 && (
              <Button variant="ghost" className="self-start text-muted-foreground" onClick={() => reset(changedHere)}>
                <RotateCcw className="size-3.5" />
                {q ? 'Reset these' : `Reset ${active.toLowerCase()}`}
                <span className="tabular-nums text-faint">{changedHere.length}</span>
              </Button>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}
