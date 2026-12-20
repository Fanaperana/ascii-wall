// Typed calls into the Rust side (src-tauri/src/lib.rs). Every call rejects with the
// error's message as a string.
import { invoke } from '@tauri-apps/api/core';

export type Kind = 'image' | 'gif' | 'video' | 'mod' | 'effect';

export interface Item {
  id: string;
  kind: Kind;
  name: string;
  /** What the wallpaper shows: an effect or mod name, or a file path. */
  source: string;
  origin: string | null;
  added: number;
}

export interface Status {
  version: number;
  pid: number;
  source: string;
  paused: boolean;
  look_file: string | null;
}

export type Value = number | string | boolean;
export type Option = [value: string, label: string];

export type Control =
  | { kind: 'range'; min: number; max: number; step: number }
  | { kind: 'choice'; options: Option[] }
  | { kind: 'color'; options: Option[] };

export interface Knob {
  key: string;
  label: string;
  group: string;
  hint: string;
  control: Control;
  /** A change rebuilds the glyph atlas: send it once, when the drag ends. */
  on_release: boolean;
  default: Value;
}

export const api = {
  status: () => invoke<Status | null>('wall_status'),
  start: () => invoke<Status>('wall_start'),
  stop: () => invoke<void>('wall_stop'),
  show: (source: string) => invoke<Status>('wall_show', { source }),
  pause: (paused: boolean) => invoke<void>('wall_pause', { paused }),
  library: () => invoke<Item[]>('library_list'),
  addPaths: (paths: string[]) => invoke<{ items: Item[]; errors: string[] }>('library_add_paths', { paths }),
  addBytes: (name: string, bytes: Uint8Array) =>
    invoke<Item>('library_add_bytes', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
  addUrl: (url: string) => invoke<{ item: Item; cached: boolean }>('library_add_url', { url }),
  remove: (id: string) => invoke<void>('library_remove', { id }),
  /** A data: URL of the ASCII thumbnail. */
  thumb: (source: string) => invoke<string>('thumb', { source }),
  preview: (source: string, width: number, height: number) => invoke<string>('preview', { source, width, height }),
  schema: () => invoke<Knob[]>('look_schema'),
  values: () => invoke<Record<string, Value>>('look_values'),
  set: (key: string, value: Value) => invoke<void>('look_set', { key, value }),
  /** Start at login (hidden in the tray, with the wallpaper). */
  login: () => invoke<boolean>('login_get'),
  setLogin: (on: boolean) => invoke<void>('login_set', { on }),
};

/** A rejected call's text. */
export function why(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
}
