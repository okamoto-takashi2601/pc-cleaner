# PC Cleaner

A lightweight junk cleaner and RAM freeing tool for Windows, written with Tauri (Rust). It can run hidden in the system tray and clean automatically.

## Download

Get the installer from the [latest release](https://github.com/okamoto-takashi2601/pc-cleaner-release/releases/latest) (`PC-Cleaner_<version>_x64-setup.exe`, or the portable `pc-cleaner.exe`). The app checks that release page for updates.

## Features

- **Clean up**: scan first to see how much can be freed, then clean. Categories: temporary files (Temp, Prefetch), browser caches (Chrome, Edge, Brave, Firefox), thumbnail cache, Windows Update download cache, Recycle Bin.
- **Age filter**: delete only files older than N days.
- **Automatic cleaning**: every N days, in the background. The Recycle Bin is never emptied in automatic mode.
- **Free RAM**: trim the working set of running processes without closing them; optionally automatic when memory use goes above a threshold.
- **Start with Windows** (hidden in the tray), single instance.
- Languages: Vietnamese, Japanese.

Items marked `*` need administrator rights; without them, files that cannot be accessed are skipped.

## Build from source

Requires Rust, Node.js and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```
yarn install
yarn build        # installer under src-tauri\target\release\bundle
yarn dev          # run in development
```

## License

Not specified yet.
