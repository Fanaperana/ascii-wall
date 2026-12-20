import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

// A 14px grid of 1px dots, used as a mask so the dots take the `border` token colour in both themes.
const DOTS = "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='14' height='14'%3E%3Ccircle cx='1' cy='1' r='1'/%3E%3C/svg%3E\")";

/** Every list or panel that can be empty shows this: icon, title, and what to do next.
    `size="sm"` for small panels, popovers and table bodies. `framed` puts it in a dashed card over a faint
    dot grid: use it where the list would be a card. */
export function Empty({ icon: Icon, title, children, size = 'md', framed = false, className }: { icon: LucideIcon; title: string; children?: ReactNode; size?: 'sm' | 'md'; framed?: boolean; className?: string }) {
  const sm = size === 'sm';
  const body = (
    <div className={cn('relative flex flex-col items-center justify-center text-center', sm ? 'gap-1.5 py-6' : 'gap-2 py-16', !framed && className)}>
      <Icon className={cn('text-faint', sm ? 'size-5' : 'size-8')} strokeWidth={1.5} />
      <div className={cn('font-medium', sm ? 'text-[13px]' : 'text-[14px]')}>{title}</div>
      {children && <div className={cn('max-w-sm text-muted-foreground', sm ? 'text-[12px]' : 'text-[13px]')}>{children}</div>}
    </div>
  );
  if (!framed) return body;
  return (
    <div className={cn('relative overflow-hidden rounded-xl border border-dashed border-border', className)}>
      <div aria-hidden className="absolute inset-0 bg-border" style={{ maskImage: DOTS, WebkitMaskImage: DOTS, maskSize: '14px 14px', WebkitMaskSize: '14px 14px' }} />
      {body}
    </div>
  );
}
