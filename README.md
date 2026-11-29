# Clipify

Windows game clipping app (Tauri 2 + React + Rust).

## Features

- **Game-only clipping** — detects the focused game window; blocks browsers & messaging apps
- **F8** records the current game window for 15 / 30 / 60 / 120 seconds (needs **FFmpeg** on PATH)
- Clips saved to `Documents/Clipify/clips`
- **Discord login** (display name for now; full OAuth later) + Rich Presence status hook
- **Minecraft one-time link** — owner sets console API key + command template with `{clipify_user}`; once per Clipify account + MC user + server
- **Support** / **Website** buttons
- Auto-updater via GitHub Releases
- GitHub Actions Windows build (NSIS + MSI)

## Requirements (runtime)

- Windows 10/11
- [FFmpeg](https://ffmpeg.org/download.html) on PATH (for recording)
- WebView2 (usually already installed)

## Build locally

```bash
npm install
npm run tauri dev
npm run tauri build
```

## CI

Push to `main` or tag `v*` — workflow builds Windows installers.
