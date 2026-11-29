# Clipify

Windows-first game clipping desktop app built with **Tauri 2**, React, and Rust.

## What it does

Clipify keeps a rolling replay buffer of your gameplay. Press **F8** (or the button) to save the last 30 / 60 / 120 seconds as a clip.

> **Current status**: UI + hotkey + settings + auto-updater are ready.  
> Actual game-window capture, rolling buffer encoding, and MP4 export are still future milestones.

## Features included

- Dark Clipify UI with `#00BFFF` accent
- Global **F8** shortcut
- Replay duration selector (30 / 60 / 120 s)
- Overview, Clips, and Settings screens
- **Auto-updater** that checks GitHub Releases
- GitHub Actions workflow that builds Windows `.exe` / NSIS / MSI installers

## Build & run locally (Windows)

Requirements:
- Node.js LTS
- Rust stable
- Visual Studio C++ Build Tools
- WebView2

```bash
npm install
npm run tauri dev          # development
npm run tauri build        # produces installers in src-tauri/target/.../bundle
```

## Automatic Windows builds (GitHub Actions)

A workflow lives at `.github/workflows/build.yml`.

### How to get a `.exe`

1. Push to `main` → the workflow builds and uploads artifacts (NSIS installer + MSI).
2. Create a tag, e.g.:

```bash
git tag v0.1.0
git push origin v0.1.0
```

3. The same workflow creates a **draft GitHub Release** with the installers attached and generates the `latest.json` needed by the auto-updater.

You can also trigger it manually from the **Actions** tab → “Build Clipify” → “Run workflow”.

## Auto-updater notes

- Endpoint: `https://github.com/Heyhello358/clipify/releases/latest/download/latest.json`
- For production you should generate a signing keypair (`tauri signer generate`) and put the public key in `tauri.conf.json` → `plugins.updater.pubkey`, and the private key as a GitHub secret (`TAURI_SIGNING_PRIVATE_KEY`).
- Until a real release exists the “Check for updates” button will simply report that no update is available / cannot check.

## Not implemented yet

- Game-window-only capture
- Rolling replay buffer + encoding
- Audio capture / mixing
- MP4 export
- Full Discord / Minecraft integrations
- Startup preference fully wired

Capture must target only recognized game windows and must not record browsers or messaging apps.
