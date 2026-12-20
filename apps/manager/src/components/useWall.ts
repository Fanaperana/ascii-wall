// The wallpaper's state, polled every 2 s, and the actions on it.
import { useCallback, useEffect, useState } from 'react';
import { api, type Status } from '@/lib/api';

export function useWall(report: (e: unknown) => void) {
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => api.status().then(setStatus, report), [report]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 2000);
    return () => clearInterval(t);
  }, [refresh]);

  const run = useCallback(
    async (f: () => Promise<unknown>) => {
      setBusy(true);
      try {
        await f();
      } catch (e) {
        report(e);
      } finally {
        setBusy(false);
        refresh();
      }
    },
    [refresh, report],
  );

  return {
    status,
    busy,
    refresh,
    show: (source: string) => run(() => api.show(source)),
    start: () => run(api.start),
    stop: () => run(api.stop),
    pause: (paused: boolean) => run(() => api.pause(paused)),
  };
}
