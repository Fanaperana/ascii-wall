import { cn } from '@/lib/utils';

/* A muted block that stands in for content while it loads. Match the real layout (row height,
   text widths) so nothing jumps when the data arrives. Show it only after ~300ms: fast loads
   should not flash.
   <Skeleton className="h-4 w-40" />   <SkeletonRows count={5} /> */

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cn('animate-pulse rounded bg-muted', className)} />;
}

/** h-8 table-like rows with a few text widths, for lists and tables. */
export function SkeletonRows({ count = 4, className }: { count?: number; className?: string }) {
  const widths = ['w-2/5', 'w-3/5', 'w-1/3', 'w-1/2'];
  return (
    <div role="status" aria-label="Loading" className={cn('divide-y divide-border', className)}>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="flex h-8 items-center gap-3 px-2">
          <Skeleton className="size-4" />
          <Skeleton className={cn('h-3', widths[i % widths.length])} />
          <Skeleton className="ml-auto h-3 w-12" />
        </div>
      ))}
    </div>
  );
}
