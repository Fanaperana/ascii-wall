import type { ReactNode } from 'react';

/** h-6 11.5px faint group label, with an optional action on the right. */
export function SectionLabel({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div className="flex h-6 items-center gap-2 text-[12px] font-medium text-faint">
      <span className="flex-1">{children}</span>
      {right}
    </div>
  );
}
