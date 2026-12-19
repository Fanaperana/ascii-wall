# Security policy

## Supported versions

Only the latest commit on `master` gets security fixes.

## What counts as a vulnerability

ascii-wall runs mods written by other people, so the mod sandbox is the most important
boundary. Please report privately:

- A Lua or JavaScript mod that can read or write files, open network connections, start
  processes, or run native code.
- A mod or media file (image, GIF, video) that can crash the app or make it hang in a way
  that the time limits do not stop.
- Anything that lets the wallpaper window take input or focus from other apps.

## How to report

Use [private vulnerability reporting](https://github.com/Fanaperana/ascii-wall/security/advisories/new) on this repository.
Do not open a public issue. Include the mod or file that shows the problem, your Windows
build, and what happened.

You will get an answer within 7 days. When a fix is ready, we publish an advisory and
credit you, unless you ask us not to.
