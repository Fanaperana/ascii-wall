// The sources in three groups: what the user added, the mods, the built-in effects.
import { ImagePlus } from 'lucide-react';
import type { ReactNode } from 'react';
import { Empty } from '@/components/ui/empty';
import { SectionLabel } from '@/components/ui/section-label';
import type { Item } from '@/lib/api';
import { SourceCard } from './SourceCard';

function Grid({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-[repeat(auto-fill,minmax(188px,1fr))] gap-3">{children}</div>;
}

export function Library({ items, active, onShow, onRemove, onCopy }: { items: Item[]; active: string | undefined; onShow(i: Item): void; onRemove(i: Item): void; onCopy(i: Item): void }) {
  const added = items.filter((i) => i.added > 0);
  const groups: [string, Item[]][] = [
    ['Mods', items.filter((i) => i.kind === 'mod')],
    ['Effects', items.filter((i) => i.kind === 'effect')],
  ];
  const card = (i: Item, removable: boolean) => (
    <SourceCard key={i.id} item={i} active={i.source === active} onShow={() => onShow(i)} onCopy={() => onCopy(i)} onRemove={removable ? () => onRemove(i) : undefined} />
  );
  return (
    <div className="flex flex-col gap-4">
      <section>
        <SectionLabel>Your pictures and videos</SectionLabel>
        {added.length ? (
          <Grid>{added.map((i) => card(i, true))}</Grid>
        ) : (
          <Empty framed icon={ImagePlus} title="No pictures yet">
            Drop a picture, a video or an image link here, or paste one with Ctrl+V
          </Empty>
        )}
      </section>
      {groups.map(
        ([title, list]) =>
          list.length > 0 && (
            <section key={title}>
              <SectionLabel>{title}</SectionLabel>
              <Grid>{list.map((i) => card(i, false))}</Grid>
            </section>
          ),
      )}
    </div>
  );
}
