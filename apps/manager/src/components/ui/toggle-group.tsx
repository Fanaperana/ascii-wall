'use client';
import { ToggleGroup as T } from 'radix-ui';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* A row of h-7 toggle buttons: one value (a view switch, text alignment) or several (bold, italic).
   For switching between panels of content, use Tabs.
   <ToggleGroup value={align} onValueChange={setAlign} items={[{ value: 'left', icon: <AlignLeft />, label: 'Align left' }, …]} />
   <ToggleGroup multiple value={marks} onValueChange={setMarks} items={…} /> */

export interface ToggleItem {
  value: string;
  /** Shown as text, or as the accessible name when there is an icon only. */
  label: string;
  icon?: ReactNode;
  /** Show the label next to the icon. */
  showLabel?: boolean;
  disabled?: boolean;
}

type Props = { items: ToggleItem[]; className?: string; 'aria-label'?: string } & ({ multiple?: false; value: string; onValueChange(v: string): void } | { multiple: true; value: string[]; onValueChange(v: string[]): void });

const item =
  'inline-flex h-7 min-w-7 items-center justify-center gap-1.5 rounded-md px-2 text-[13px] text-muted-foreground outline-none transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 disabled:opacity-50 data-[state=on]:bg-card data-[state=on]:text-foreground data-[state=on]:shadow-xs [&_svg]:size-4 [&_svg]:shrink-0';

export function ToggleGroup(props: Props) {
  const { items, className } = props;
  const children = items.map((i) => (
    <T.Item key={i.value} value={i.value} disabled={i.disabled} aria-label={i.label} title={i.icon && !i.showLabel ? i.label : undefined} className={cn(item, i.icon && !i.showLabel && 'px-0')}>
      {i.icon}
      {(!i.icon || i.showLabel) && i.label}
    </T.Item>
  ));
  const root = cn('inline-flex items-center gap-0.5 rounded-lg bg-muted p-0.5', className);
  if (props.multiple)
    return (
      <T.Root type="multiple" value={props.value} onValueChange={props.onValueChange} aria-label={props['aria-label']} className={root}>
        {children}
      </T.Root>
    );
  return (
    // An empty value means the user clicked the chosen item again: keep the choice.
    <T.Root type="single" value={props.value} onValueChange={(v) => v && props.onValueChange(v)} aria-label={props['aria-label']} className={root}>
      {children}
    </T.Root>
  );
}
