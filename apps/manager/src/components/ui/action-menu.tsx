'use client';
import type { LucideIcon } from 'lucide-react';
import { ContextMenu, DropdownMenu } from 'radix-ui';
import type { HTMLAttributes, ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* One list of actions shown two ways: as a "⋯" dropdown and as the right-click menu of an area.
   Give every "⋯" menu the same list as its right-click menu, so both offer the same actions. */

export interface MenuAction {
  label: string;
  icon: LucideIcon;
  run(): void;
  /** Red, with a separator above it. */
  danger?: boolean;
  /** A separator above this item. */
  section?: boolean;
  disabled?: boolean;
}

export const menuItemClass =
  'flex h-8 cursor-default select-none items-center gap-2 rounded-lg px-2 outline-none data-[highlighted]:bg-hover data-[disabled]:opacity-40 [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-muted-foreground';
export const menuPanelClass = 'z-50 min-w-52 rounded-xl border border-border bg-popover p-1 text-[13px] shadow-lg animate-in fade-in zoom-in-98 data-[side=bottom]:slide-in-from-top-1 data-[side=top]:slide-in-from-bottom-1 data-[side=left]:slide-in-from-right-1 data-[side=right]:slide-in-from-left-1 duration-150 ease-out-soft data-[state=closed]:animate-out data-[state=closed]:fade-out data-[state=closed]:zoom-out-98 data-[state=closed]:duration-100';

type Parts = typeof DropdownMenu | typeof ContextMenu;

function Items({ M, actions }: { M: Parts; actions: MenuAction[] }) {
  return actions.map((a, i) => (
    <div key={a.label}>
      {i > 0 && (a.danger || a.section) && <M.Separator className="-mx-1 my-1 h-px bg-border" />}
      <M.Item className={cn(menuItemClass, a.danger && 'text-red data-[highlighted]:bg-red-soft [&_svg]:text-red')} disabled={a.disabled} onSelect={a.run}>
        <a.icon /> {a.label}
      </M.Item>
    </div>
  ));
}

/** A button (its content is `children`) that opens `actions`. `label` is its accessible name and tooltip. */
export function ActionDropdown({ actions, label, className, children, align = 'start' }: { actions: MenuAction[]; label: string; className?: string; children: ReactNode; align?: 'start' | 'end' }) {
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger aria-label={label} title={label} className={className}>
        {children}
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align={align} sideOffset={4} collisionPadding={8} className={menuPanelClass}>
          <Items M={DropdownMenu} actions={actions} />
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

/** Right-click anywhere on `children` (one element) for `actions`, shown at the pointer. Other props
    pass on to that element, so an outer `asChild` trigger (a hover card) can wrap this one. */
export function ActionContextMenu({ actions, children, disabled, ...rest }: { actions: MenuAction[]; children: ReactNode; disabled?: boolean } & HTMLAttributes<HTMLElement>) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild disabled={disabled} {...rest}>
        {children}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content collisionPadding={8} className={menuPanelClass}>
          <Items M={ContextMenu} actions={actions} />
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
