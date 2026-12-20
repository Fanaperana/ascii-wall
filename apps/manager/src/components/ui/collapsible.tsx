'use client';
import { ChevronRight } from 'lucide-react';
import { Collapsible as C } from 'radix-ui';
import { useState, type ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* A section that folds: "Advanced settings", a sidebar group, details under a row.
   <Collapsible title="Advanced" defaultOpen={false}>…</Collapsible>
   Controlled: <Collapsible title="Filters" open={open} onOpenChange={setOpen} count={3}>…</Collapsible> */

export function Collapsible({ title, count, actions, defaultOpen = true, open: openProp, onOpenChange, children, className }: { title: ReactNode; /** A faint number after the title. */ count?: number; /** Right-side buttons, shown on hover. */ actions?: ReactNode; defaultOpen?: boolean; open?: boolean; onOpenChange?(v: boolean): void; children: ReactNode; className?: string }) {
  const [own, setOwn] = useState(defaultOpen);
  const open = openProp ?? own;
  return (
    <C.Root open={open} onOpenChange={(v) => (onOpenChange ? onOpenChange(v) : setOwn(v))} className={className}>
      <div className="group flex h-7 items-center gap-1">
        <C.Trigger className="flex h-7 min-w-0 flex-1 items-center gap-1 rounded-md px-1 text-left text-[13px] font-medium text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40">
          <ChevronRight className={cn('size-3.5 shrink-0 text-faint transition-transform', open && 'rotate-90')} />
          <span className="truncate">{title}</span>
          {count !== undefined && <span className="text-faint">{count}</span>}
        </C.Trigger>
        {actions && <div className="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 has-[:focus-visible]:opacity-100">{actions}</div>}
      </div>
      <C.Content className="overflow-hidden pl-5 data-[state=closed]:animate-collapsible-up data-[state=open]:animate-collapsible-down">{children}</C.Content>
    </C.Root>
  );
}
