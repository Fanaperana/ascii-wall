'use client';
import { X } from 'lucide-react';
import { Dialog as D } from 'radix-ui';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';

/** Sits at top 12%, rounded-xl, 14px font-heading title. Put actions in a right-aligned row at the end of `children`. */
export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  children,
  width = 480,
}: {
  open: boolean;
  onOpenChange(v: boolean): void;
  title: string;
  description?: ReactNode;
  children: ReactNode;
  width?: number;
}) {
  return (
    <D.Root open={open} onOpenChange={onOpenChange}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/35 animate-in fade-in data-[state=closed]:animate-out data-[state=closed]:fade-out data-[state=closed]:duration-100" />
        <D.Content
          aria-describedby={undefined}
          style={{ width }}
          className="fixed left-1/2 top-[12%] z-50 max-h-[80vh] max-w-[calc(100vw-32px)] -translate-x-1/2 overflow-auto rounded-xl border border-border bg-popover p-4 shadow-xl animate-in fade-in zoom-in-98 slide-in-from-bottom-1 duration-150 ease-out-soft data-[state=closed]:animate-out data-[state=closed]:fade-out data-[state=closed]:zoom-out-98 data-[state=closed]:duration-100"
        >
          <div className="mb-3 flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <D.Title className="font-heading text-[14px]">{title}</D.Title>
              {description && <div className="mt-1 text-[13px] text-muted-foreground">{description}</div>}
            </div>
            <D.Close asChild>
              <Button variant="ghost" size="icon-sm" aria-label="Close">
                <X />
              </Button>
            </D.Close>
          </div>
          {children}
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}

/** Right-aligned action row for the bottom of a Dialog. */
export function DialogActions({ children }: { children: ReactNode }) {
  return <div className="mt-4 flex items-center justify-end gap-1.5">{children}</div>;
}
