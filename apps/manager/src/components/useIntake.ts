// Adds what was dropped or pasted: URLs are downloaded, paths referenced, file contents
// copied into the library. One new item goes straight onto the desktop.
import { useCallback, useState } from 'react';
import { api, why, type Item } from '@/lib/api';
import type { Intake } from '@/lib/intake';

async function bytesOf(it: Intake): Promise<[string, Uint8Array]> {
  if (it.kind === 'file') return [it.file.name, new Uint8Array(await it.file.arrayBuffer())];
  if (it.kind === 'data') return ['pasted', new Uint8Array(await (await fetch(it.dataUrl)).arrayBuffer())];
  throw new Error('not file contents');
}

export function useIntake(opts: { toast(text: string, kind?: 'error'): void; added(items: Item[]): void }) {
  const [pending, setPending] = useState(0);
  const { toast, added } = opts;

  const take = useCallback(
    async (list: Intake[]) => {
      if (!list.length) return;
      setPending((n) => n + list.length);
      const items: Item[] = [];
      for (const it of list) {
        try {
          if (it.kind === 'url') {
            const r = await api.addUrl(it.url);
            if (r.cached) toast(`Offline: used the saved copy of ${it.url}`);
            items.push(r.item);
          } else if (it.kind === 'path') {
            const r = await api.addPaths([it.path]);
            r.errors.forEach((e) => toast(e, 'error'));
            items.push(...r.items);
          } else {
            const [name, bytes] = await bytesOf(it);
            items.push(await api.addBytes(name, bytes));
          }
        } catch (e) {
          toast(why(e), 'error');
        } finally {
          setPending((n) => n - 1);
        }
      }
      if (items.length) added(items);
    },
    [toast, added],
  );

  return { take, pending };
}
