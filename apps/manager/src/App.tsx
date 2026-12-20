// The manager window: the library on the left, the preview and look panel on the right.
// Anything dropped on the window or pasted outside a text field is added to the library;
// one new picture goes straight onto the desktop.
import { open } from '@tauri-apps/plugin-dialog';
import { FolderOpen, Link2, Loader2, Play, Square, Upload } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type DragEvent, type FormEvent } from 'react';
import { Library } from '@/components/Library';
import { Preview } from '@/components/Preview';
import { Settings } from '@/components/Settings';
import { useIntake } from '@/components/useIntake';
import { useWall } from '@/components/useWall';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm';
import { Input } from '@/components/ui/input';
import { Pill } from '@/components/ui/pill';
import { Switch } from '@/components/ui/switch';
import { ThemeToggle } from '@/components/ui/theme-switch';
import { useToast } from '@/components/ui/toast';
import { api, why, type Item, type Knob, type Value } from '@/lib/api';
import { canTake, carried, classify } from '@/lib/intake';

const PICKABLE = ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif', 'mp4', 'm4v', 'mov', 'wmv', 'avi', 'mkv', 'webm', 'lua', 'js'];

export default function App() {
  const toast = useToast();
  const confirm = useConfirm();
  const report = useCallback((e: unknown) => toast(why(e), 'error'), [toast]);
  const wall = useWall(report);
  const [items, setItems] = useState<Item[]>([]);
  const [schema, setSchema] = useState<Knob[]>([]);
  const [values, setValues] = useState<Record<string, Value>>({});
  const [lookVersion, setLookVersion] = useState(0);
  const [url, setUrl] = useState('');
  const [over, setOver] = useState(false);
  const [atLogin, setAtLogin] = useState<boolean | null>(null);
  const depth = useRef(0);

  const reload = useCallback(() => api.library().then(setItems, report), [report]);
  useEffect(() => {
    reload();
    api.schema().then(setSchema, report);
    api.values().then(setValues, report);
    api.login().then(setAtLogin, report);
    // The tray can change it too: read it again when the window comes back.
    const onFocus = () => api.login().then(setAtLogin, () => {});
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [reload, report]);

  const toggleLogin = (on: boolean) => {
    setAtLogin(on);
    api.setLogin(on).catch((e) => {
      report(e);
      api.login().then(setAtLogin);
    });
  };

  const { show } = wall;
  const intake = useIntake({
    toast,
    added: useCallback(
      (added: Item[]) => {
        reload();
        if (added.length === 1) show(added[0].source);
        else toast(`Added ${added.length} sources`);
      },
      [reload, show, toast],
    ),
  });
  const { take } = intake;

  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest('input, textarea, [contenteditable]') || !e.clipboardData) return;
      const list = classify(carried(e.clipboardData));
      if (!list.length) return toast('The clipboard has no picture, link or file path');
      e.preventDefault();
      take(list);
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [take, toast]);

  const drag = {
    onDragEnter: (e: DragEvent) => {
      if (!canTake(e.dataTransfer)) return;
      e.preventDefault();
      depth.current++;
      setOver(true);
    },
    onDragOver: (e: DragEvent) => {
      if (!canTake(e.dataTransfer)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
    },
    onDragLeave: () => {
      depth.current = Math.max(0, depth.current - 1);
      if (!depth.current) setOver(false);
    },
    onDrop: (e: DragEvent) => {
      e.preventDefault();
      depth.current = 0;
      setOver(false);
      const list = classify(carried(e.dataTransfer));
      if (!list.length) return toast('Nothing to add: drop a picture, a video, a mod or an image link', 'error');
      take(list);
    },
  };

  const pick = async () => {
    const picked = await open({ multiple: true, filters: [{ name: 'Pictures, videos and mods', extensions: PICKABLE }] }).catch(report);
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (paths.length) take(paths.map((path) => ({ kind: 'path', path })));
  };

  const addUrl = (e: FormEvent) => {
    e.preventDefault();
    const list = classify({ files: [], uriList: '', html: '', text: url });
    if (!list.length) return toast('Paste a link that starts with http:// or https://', 'error');
    setUrl('');
    take(list);
  };

  const remove = async (i: Item) => {
    const body = i.source.includes('ascii-wall') ? 'The saved copy is deleted.' : 'The file stays where it is.';
    if (await confirm({ title: `Remove "${i.name}"?`, body, action: 'Remove' })) api.remove(i.id).then(reload, report);
  };

  const setLook = useCallback(
    (key: string, v: Value) =>
      api.set(key, v).then(
        () => setLookVersion((n) => n + 1),
        (e) => {
          report(e);
          api.values().then(setValues);
        },
      ),
    [report],
  );

  const running = wall.status !== null;
  const active = wall.status?.source;
  const activeItem = items.find((i) => i.source === active);

  return (
    <div className="flex h-screen flex-col bg-background text-[13px] text-foreground">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-border px-4">
        <span className="font-heading text-[14px]">ASCII Wall</span>
        {running ? <Pill tone="green">{wall.status?.paused ? 'Paused' : 'Running'}</Pill> : <Pill>Stopped</Pill>}
        <span className="truncate text-faint" title={active}>
          {activeItem?.name ?? ''}
        </span>
        <div className="ml-auto flex items-center gap-3">
          {atLogin !== null && (
            <label className="flex items-center gap-2 text-muted-foreground" title="Starts in the tray with the wallpaper when you sign in">
              Start at login
              <Switch checked={atLogin} onChange={toggleLogin} label="Start at login" />
            </label>
          )}
          {running && (
            <label className="flex items-center gap-2 text-muted-foreground">
              Pause
              <Switch checked={wall.status?.paused ?? false} onChange={wall.pause} label="Pause the wallpaper" />
            </label>
          )}
          {running ? (
            <Button onClick={wall.stop} loading={wall.busy}>
              <Square className="size-3.5" />
              Stop
            </Button>
          ) : (
            <Button variant="primary" onClick={wall.start} loading={wall.busy}>
              <Play className="size-3.5" />
              Start wallpaper
            </Button>
          )}
          <ThemeToggle />
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <main className="relative min-w-0 flex-1 overflow-y-auto" {...drag}>
          <div className="flex flex-col gap-4 p-4">
            <form onSubmit={addUrl} className="flex gap-2">
              <div className="relative min-w-0 flex-1">
                <Link2 className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-faint" />
                <Input className="pl-8" placeholder="Image link, or a page with a photo" value={url} onChange={(e) => setUrl(e.target.value)} aria-label="Image link" />
              </div>
              <Button type="submit" size="md" disabled={!url.trim()}>
                Add link
              </Button>
              <Button type="button" size="md" onClick={pick}>
                <FolderOpen className="size-3.5" />
                Add files
              </Button>
            </form>
            {intake.pending > 0 && (
              <div className="flex items-center gap-2 text-muted-foreground">
                <Loader2 className="size-3.5 animate-spin" />
                Adding {intake.pending}
              </div>
            )}
            <Library
              items={items}
              active={active}
              onShow={(i) => wall.show(i.source)}
              onRemove={remove}
              onCopy={(i) => navigator.clipboard.writeText(i.origin ?? i.source).then(() => toast('Copied'), report)}
            />
          </div>
          {over && (
            <div className="pointer-events-none absolute inset-2 z-40 flex items-center justify-center rounded-xl border-2 border-dashed border-signal bg-signal-soft/80 font-medium text-signal">
              <span className="flex items-center gap-2">
                <Upload className="size-4" />
                Drop to add and show on the desktop
              </span>
            </div>
          )}
        </main>

        <aside className="flex w-[360px] shrink-0 flex-col border-l border-border bg-sidebar">
          <div className="p-3">
            <Preview source={active} version={lookVersion} />
          </div>
          <Settings schema={schema} values={values} onChange={(k, v) => setValues((s) => ({ ...s, [k]: v }))} send={setLook} />
        </aside>
      </div>
    </div>
  );
}
