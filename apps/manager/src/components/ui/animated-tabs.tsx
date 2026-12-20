'use client';
import { LayoutGroup, motion, useReducedMotion } from 'motion/react';
import { Tabs as T } from 'radix-ui';
import { useId } from 'react';
import type { TabItem } from '@/components/ui/tabs';
import { cn } from '@/lib/utils';

/* Tabs with the same props as Tabs, whose underline (line) or raised segment (segmented) slides to the
   chosen tab instead of jumping. Use it where the switch is the main control of a view; plain Tabs are
   fine everywhere else. Reduced motion: it jumps, like Tabs.
   <AnimatedTabs value={tab} onValueChange={setTab} items={[{ value: 'all', label: 'All', count: 12 }, …]} /> */

export function AnimatedTabs({ value, onValueChange, items, variant = 'line', className, 'aria-label': ariaLabel }: { value: string; onValueChange(v: string): void; items: TabItem[]; variant?: 'line' | 'segmented'; className?: string; 'aria-label'?: string }) {
  const seg = variant === 'segmented';
  const id = useId();
  const reduce = useReducedMotion();
  const transition = reduce ? { duration: 0 } : { type: 'spring' as const, bounce: 0, duration: 0.3 };
  return (
    <T.Root value={value} onValueChange={onValueChange}>
      <LayoutGroup id={id}>
        <T.List aria-label={ariaLabel} className={cn(seg ? 'inline-flex h-8 items-center gap-0.5 rounded-lg bg-muted p-0.5' : 'flex h-9 items-stretch gap-3 border-b border-border', className)}>
          {items.map((t) => {
            const on = t.value === value;
            return (
              <T.Trigger
                key={t.value}
                value={t.value}
                disabled={t.disabled}
                className={cn(
                  'relative inline-flex items-center gap-1.5 whitespace-nowrap rounded-md text-[13px] text-muted-foreground outline-none transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-50 data-[state=active]:text-foreground [&_svg]:size-3.5 [&_svg]:shrink-0',
                  seg ? 'h-7 rounded-md px-2.5' : 'px-0.5 data-[state=active]:font-medium',
                )}
              >
                {on && (
                  <motion.span
                    layoutId="indicator"
                    transition={transition}
                    aria-hidden
                    className={seg ? 'absolute inset-0 rounded-md bg-card shadow-xs' : 'absolute inset-x-0 -bottom-px h-0.5 bg-foreground'}
                  />
                )}
                {/* Above the sliding segment. */}
                <span className="relative inline-flex items-center gap-1.5">
                  {t.icon}
                  {t.label}
                  {t.count !== undefined && <span className="text-[12px] font-normal tabular-nums text-faint">{t.count}</span>}
                </span>
              </T.Trigger>
            );
          })}
        </T.List>
      </LayoutGroup>
    </T.Root>
  );
}
