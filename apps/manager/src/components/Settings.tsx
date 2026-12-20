// The look panel: every setting the wallpaper takes, grouped. Changes write look.toml at
// most every 120 ms per setting (the last value always lands), and the wallpaper reloads.
import { useEffect, useMemo, useRef } from 'react';
import { Collapsible } from '@/components/ui/collapsible';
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

export function Settings({ schema, values, onChange, send }: { schema: Knob[]; values: Record<string, Value>; onChange(key: string, v: Value): void; send(key: string, v: Value): void }) {
  const groups = useMemo(() => {
    const out = new Map<string, Knob[]>();
    for (const k of schema) out.set(k.group, [...(out.get(k.group) ?? []), k]);
    return [...out];
  }, [schema]);
  const throttled = useThrottled(send);
  return (
    <div className="flex flex-col gap-1 px-3 pb-6">
      {groups.map(([group, knobs]) => (
        <Collapsible key={group} title={group} count={knobs.filter((k) => values[k.key] !== undefined && values[k.key] !== k.default).length || undefined}>
          <div className="flex flex-col gap-3 px-1 pt-1 pb-3">
            {knobs.map((k) => (
              <KnobRow
                key={k.key}
                knob={k}
                value={values[k.key]}
                onChange={(v, done) => {
                  onChange(k.key, v);
                  if (k.on_release) {
                    if (done) send(k.key, v);
                  } else throttled(k.key, v);
                }}
              />
            ))}
          </div>
        </Collapsible>
      ))}
    </div>
  );
}
