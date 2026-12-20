// Turns a drop or a paste into things to add. A browser image drag carries the picture's
// own URL in its HTML; plain text can be URLs or file paths, one per line.

export type Intake =
  | { kind: 'url'; url: string }
  | { kind: 'path'; path: string }
  | { kind: 'file'; file: File }
  | { kind: 'data'; dataUrl: string };

export interface Carried {
  files: File[];
  uriList: string;
  html: string;
  text: string;
}

const WEB = /^https?:\/\//i;
const PATH = /^([a-z]:[\\/]|\\\\|\/)/i;

function unquote(s: string): string {
  return s.trim().replace(/^["']|["']$/g, '');
}

/** A file:// URL as a path. */
function fromFileUrl(u: string): string {
  const path = decodeURIComponent(u.replace(/^file:\/\/(localhost)?/i, ''));
  // file:///C:/x -> C:/x
  return /^\/[a-z]:/i.test(path) ? path.slice(1) : path;
}

function line(raw: string): Intake | null {
  const s = unquote(raw);
  if (!s || s.startsWith('#')) return null;
  if (WEB.test(s)) return { kind: 'url', url: s };
  if (/^file:\/\//i.test(s)) return { kind: 'path', path: fromFileUrl(s) };
  if (/^data:image\//i.test(s)) return { kind: 'data', dataUrl: s };
  if (PATH.test(s)) return { kind: 'path', path: s };
  return null;
}

/** The `src` of the first <img> in dragged or copied HTML. */
export function imageInHtml(html: string): string | null {
  const m = /<img\b[^>]*?\bsrc\s*=\s*("([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(html);
  const src = m ? (m[2] ?? m[3] ?? m[4]) : null;
  return src ? src.replace(/&amp;/g, '&') : null;
}

export function classify(c: Carried): Intake[] {
  // A picture dragged from a web page: its own URL beats the copy the browser attaches,
  // so the library keeps where it came from.
  const img = imageInHtml(c.html);
  if (img && (WEB.test(img) || img.startsWith('data:image/'))) {
    const one = line(img);
    if (one) return [one];
  }
  if (c.files.length > 0) return c.files.map((file) => ({ kind: 'file', file }));
  const lines = (c.uriList || c.text).split(/\r?\n/);
  const seen = new Set<string>();
  const out: Intake[] = [];
  for (const raw of lines) {
    const it = line(raw);
    const key = it && JSON.stringify(it);
    if (it && key && !seen.has(key)) {
      seen.add(key);
      out.push(it);
    }
  }
  return out;
}

export function carried(dt: DataTransfer): Carried {
  return {
    files: Array.from(dt.files ?? []),
    uriList: dt.getData('text/uri-list'),
    html: dt.getData('text/html'),
    text: dt.getData('text/plain'),
  };
}

/** True when a drag could hold something to add (files, links or text). */
export function canTake(dt: DataTransfer): boolean {
  return ['Files', 'text/uri-list', 'text/plain', 'text/html'].some((t) => dt.types.includes(t));
}
