import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** A key hint. One key per Kbd: <Kbd>{modKey}</Kbd><Kbd>K</Kbd>. */
export function Kbd({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <kbd className={cn('inline-flex h-[18px] min-w-[18px] items-center justify-center rounded border border-border bg-card px-1 font-sans text-[11px] font-medium text-muted-foreground', className)}>
      {children}
    </kbd>
  );
}
