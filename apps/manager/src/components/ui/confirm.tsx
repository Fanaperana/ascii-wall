'use client';
import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { Dialog } from '@/components/ui/dialog';

/* One confirmation dialog for the whole app. Every action that deletes or removes something asks
   first, even when it goes to a trash or can be undone: a misclick must never delete.
     const confirm = useConfirm();
     if (!(await confirm({ title: 'Delete "Lease"?', body: 'It goes to the trash.', action: 'Move to trash' }))) return;
   Focus starts on Cancel, never on the red button, so Enter does not confirm. */

export interface ConfirmOptions {
  title: string;
  /** What happens, and whether it can be undone. */
  body: ReactNode;
  /** The confirm button's label, a verb: "Move to trash", "Delete for good". */
  action: string;
}

export type Confirm = (o: ConfirmOptions) => Promise<boolean>;

const Ctx = createContext<Confirm | null>(null);

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const [asked, setAsked] = useState<ConfirmOptions | null>(null);
  const answer = useRef<((yes: boolean) => void) | null>(null);
  const confirm = useCallback<Confirm>(
    (o) =>
      new Promise((resolve) => {
        // A second question while one is open: the first one counts as cancelled.
        answer.current?.(false);
        answer.current = resolve;
        setAsked(o);
      }),
    [],
  );
  const close = (yes: boolean) => {
    answer.current?.(yes);
    answer.current = null;
    setAsked(null);
  };
  return (
    <Ctx.Provider value={confirm}>
      {children}
      <Dialog open={asked !== null} onOpenChange={(o) => !o && close(false)} title={asked?.title ?? ''} width={420}>
        <div className="mb-4 text-[13px] text-muted-foreground">{asked?.body}</div>
        <div className="flex justify-end gap-2">
          <Button size="md" autoFocus onClick={() => close(false)}>
            Cancel
          </Button>
          <Button size="md" className="border-transparent bg-red text-white hover:bg-red hover:brightness-95 dark:text-[oklch(0.18_0.01_60)]" onClick={() => close(true)}>
            {asked?.action}
          </Button>
        </div>
      </Dialog>
    </Ctx.Provider>
  );
}

export function useConfirm(): Confirm {
  const c = useContext(Ctx);
  if (!c) throw new Error('useConfirm needs a <ConfirmProvider> near the app root.');
  return c;
}
