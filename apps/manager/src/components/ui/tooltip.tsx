'use client';
import { Tooltip as T } from 'radix-ui';
import type { ReactNode } from 'react';

/** Inverted 12px tooltip after 350ms. Needs <TooltipProvider> once at the app root. */
export function Tip({ label, children, side = 'bottom' }: { label: ReactNode; children: ReactNode; side?: 'top' | 'bottom' | 'left' | 'right' }) {
  return (
    <T.Root delayDuration={350}>
      <T.Trigger asChild>{children}</T.Trigger>
      <T.Portal>
        <T.Content side={side} sideOffset={6} className="z-50 max-w-xs rounded-md bg-primary px-2 py-1 text-[12px] text-primary-foreground shadow-md animate-in fade-in data-[state=closed]:animate-out data-[state=closed]:fade-out data-[state=closed]:duration-100">
          {label}
        </T.Content>
      </T.Portal>
    </T.Root>
  );
}

export const TooltipProvider = T.Provider;
