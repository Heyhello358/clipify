# Clipify

Windows-first game clipping desktop app built with Tauri 2, React, and Rust.

## Foundation included
- Dark Clipify UI with #00BFFF accent
- Tauri desktop scaffold
- Global F8 shortcut registration
- Replay duration selector (30 / 60 / 120 seconds)
- Overview, clips, and settings screens

## Run locally
Requirements: Node.js LTS, Rust stable, Windows C++ Build Tools, and WebView2.

Run npm install, then npm run tauri dev.
Build Windows installers with npm run tauri build.

## Not implemented yet
The F8 shortcut currently raises a save-request event; it does not yet encode video. Game-window-only capture, rolling replay buffer, game detection, audio capture/mixing, MP4 export, startup preference wiring, Discord OAuth/Rich Presence, and Minecraft server linking remain future milestones. Capture must target only recognized game windows and must not record browsers or messaging apps.
