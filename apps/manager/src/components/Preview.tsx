// The selected source rendered by the wallpaper binary with the current look, so it shows
// exactly what the desktop will. Re-renders 400 ms after the last change.
import { Loader2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Skeleton } from '@/components/ui/skeleton';
import { api, why } from '@/lib/api';

export function Preview({ source, version }: { source: string | undefined; version: number }) {
  const [src, setSrc] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!source) return;
    let live = true;
    const t = setTimeout(() => {
      setBusy(true);
      api
        .preview(source, 672, 420)
        .then(
          (s) => live && (setSrc(s), setError(null)),
          (e) => live && setError(why(e)),
        )
        .finally(() => live && setBusy(false));
    }, 400);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [source, version]);

  return (
    <div className="relative aspect-[16/10] w-full overflow-hidden rounded-lg border border-border bg-black">
      {src ? <img src={src} alt="Preview of the wallpaper" className="absolute inset-0 size-full object-cover" /> : <Skeleton className="absolute inset-0 rounded-none" />}
      {busy && (
        <span className="absolute top-1.5 right-1.5 flex h-5 items-center gap-1 rounded-md bg-popover/90 px-1.5 text-[12px] text-muted-foreground">
          <Loader2 className="size-3 animate-spin" />
          Rendering
        </span>
      )}
      {error && <div className="absolute inset-x-0 bottom-0 bg-popover/90 px-2 py-1 text-[12px] text-red">{error}</div>}
    </div>
  );
}
