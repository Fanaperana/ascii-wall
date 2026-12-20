// Builds the wallpaper and puts it where Tauri's externalBin expects it, so the installer ships
// it beside the manager (wall::exe looks there first after ASCII_WALL_EXE).
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(app, '..', '..');
execFileSync('cargo', ['build', '--release', '-p', 'ascii-wall'], { cwd: repo, stdio: 'inherit' });
const triple = /host: (\S+)/.exec(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }))?.[1];
if (!triple) throw new Error('rustc -vV printed no host triple');
const ext = process.platform === 'win32' ? '.exe' : '';
const out = join(app, 'src-tauri', 'binaries', `ascii-wall-${triple}${ext}`);
mkdirSync(dirname(out), { recursive: true });
copyFileSync(join(repo, 'target', 'release', `ascii-wall${ext}`), out);
console.log(`staged ${out}`);
