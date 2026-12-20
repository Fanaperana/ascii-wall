'use client';
import { Tabs as T } from 'radix-ui';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* Two looks:
   - `line` (default): an h-9 panel toolbar of tabs with a foreground underline on the active one.
   - `segmented`: a small h-7 switch on a muted well, for view modes (List / Board).
   <Tabs value={tab} onValueChange={setTab} items={[{ value: 'all', label: 'All', count: 12 }, …]} />
   Render the panel yourself from `value`; tabs never change size when counts change. */

export interface TabItem {
  value: string;
  label: ReactNode;
  icon?: ReactNode;
  count?: number;
  disabled?: boolean;
}

export function Tabs({ value, onValueChange, items, variant = 'line', className, 'aria-label': ariaLabel }: { value: string; onValueChange(v: string): void; items: TabItem[]; variant?: 'line' | 'segmented'; className?: string; 'aria-label'?: string }) {
  const seg = variant === 'segmented';
  return (
    <T.Root value={value} onValueChange={onValueChange}>
      <T.List aria-label={ariaLabel} className={cn(seg ? 'inline-flex h-8 items-center gap-0.5 rounded-lg bg-muted p-0.5' : 'flex h-9 items-stretch gap-3 border-b border-border', className)}>
        {items.map((t) => (
          <T.Trigger
            key={t.value}
            value={t.value}
            disabled={t.disabled}
            className={cn(
              'inline-flex items-center gap-1.5 whitespace-nowrap rounded-md text-[13px] text-muted-foreground outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring/40 hover:text-foreground disabled:pointer-events-none disabled:opacity-50 [&_svg]:size-3.5 [&_svg]:shrink-0',
              seg
                ? 'h-7 rounded-md px-2.5 data-[state=active]:bg-card data-[state=active]:text-foreground data-[state=active]:shadow-xs'
                : '-mb-px border-b-2 border-transparent px-0.5 data-[state=active]:border-foreground data-[state=active]:font-medium data-[state=active]:text-foreground',
            )}
          >
            {t.icon}
            {t.label}
            {t.count !== undefined && <span className="text-[12px] font-normal tabular-nums text-faint">{t.count}</span>}
          </T.Trigger>
        ))}
      </T.List>
    </T.Root>
  );
}
