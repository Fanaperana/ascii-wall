'use client';
import { motion, useReducedMotion } from 'motion/react';
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { cn } from '@/lib/utils';

/* Animates its own height whenever its content changes size: a section that opens, an error that
   appears under a field, a panel whose tab changes. The content itself does not move or fade.
   <AnimatedHeight>{open && <Details />}</AnimatedHeight> */

export function AnimatedHeight({ children, duration = 0.2, className }: { children: ReactNode; /** Seconds. */ duration?: number; className?: string }) {
  const inner = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState<number | 'auto'>('auto');
  const reduce = useReducedMotion();

  useLayoutEffect(() => {
    const el = inner.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.offsetHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  return (
    <motion.div
      initial={false}
      animate={{ height }}
      transition={reduce ? { duration: 0 } : { duration, ease: [0.2, 0, 0, 1] }}
      // Clip while the height moves; the content keeps its own layout.
      className={cn('overflow-hidden', className)}
    >
      <div ref={inner}>{children}</div>
    </motion.div>
  );
}
