// One source in the library: its ASCII thumbnail (rendered by the wallpaper itself), name
// and kind. Click shows it on the desktop; ⋯ and right-click offer the same actions.
import { Copy, Film, Image as ImageIcon, MonitorPlay, MoreHorizontal, Sparkles, Trash2, Wand2, type LucideIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { ActionContextMenu, ActionDropdown, type MenuAction } from '@/components/ui/action-menu';
import { api, type Item, type Kind } from '@/lib/api';
import { cn } from '@/lib/utils';

const KIND: Record<Kind, { icon: LucideIcon; label: string }> = {
  image: { icon: ImageIcon, label: 'Picture' },
  gif: { icon: Film, label: 'GIF' },
  video: { icon: Film, label: 'Video' },
  mod: { icon: Wand2, label: 'Mod' },
  effect: { icon: Sparkles, label: 'Effect' },
};

export function SourceCard({ item, active, onShow, onRemove, onCopy }: { item: Item; active: boolean; onShow(): void; onRemove?(): void; onCopy(): void }) {
  const [thumb, setThumb] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const { icon: Icon, label } = KIND[item.kind];

  useEffect(() => {
    let live = true;
    api.thumb(item.source).then(
      (src) => live && setThumb(src),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [item.source]);

  const actions: MenuAction[] = [
    { label: 'Show on desktop', icon: MonitorPlay, run: onShow },
    { label: item.origin ? 'Copy URL' : 'Copy source', icon: Copy, run: onCopy },
    ...(onRemove ? [{ label: 'Remove', icon: Trash2, danger: true, run: onRemove }] : []),
  ];

  return (
    <ActionContextMenu actions={actions}>
      <div className="group relative">
        <button
          type="button"
          onClick={onShow}
          aria-pressed={active}
          className={cn(
            'flex w-full flex-col overflow-hidden rounded-xl border border-border bg-card text-left outline-none transition-colors hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring/40',
            active && 'border-signal ring-1 ring-signal',
          )}
        >
          <div className="relative aspect-[16/10] w-full bg-muted">
            {thumb ? (
              <img src={thumb} alt="" className="absolute inset-0 size-full object-cover" draggable={false} />
            ) : (
              <div className={cn('absolute inset-0 flex items-center justify-center text-faint', !failed && 'animate-pulse')}>
                <Icon className="size-5" strokeWidth={1.5} />
              </div>
            )}
          </div>
          <div className="flex h-8 items-center gap-2 px-2.5">
            <Icon className="size-3.5 shrink-0 text-muted-foreground" aria-label={label} />
            <span className="truncate" title={item.origin ?? item.source}>
              {item.name}
            </span>
            {active && <span className="ml-auto shrink-0 text-[12px] text-signal">On desktop</span>}
          </div>
        </button>
        <ActionDropdown actions={actions} label={`More for ${item.name}`} align="end" className="absolute top-1.5 right-1.5 bg-popover/90 opacity-0 group-hover:opacity-100 focus-visible:opacity-100">
          <MoreHorizontal className="size-3.5" />
        </ActionDropdown>
      </div>
    </ActionContextMenu>
  );
}
