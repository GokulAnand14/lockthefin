# LockTheFin

Fast, 100% local Windows focus guard built in Rust + Tauri for JEE preparation. Zero telemetry, zero cloud sync.

## Features

- **Active window and browser tab monitor.** Reads foreground apps and Chrome, Edge, Brave, and Firefox URLs locally via Windows UI Automation.
- **JEE-aware YouTube filter.** Keeps Physics, Chemistry, Maths, and PYQ lectures open while catching Shorts, home feeds, Instagram, and blacklisted games (`GTA5.exe`).
- **10s escalation countdown.** Warns before terminating blocked processes or closing distracting tabs, with an `Allow lecture once` override for unverified videos.
- **Always-on-top corner timer.** Pin a compact `224 x 82` countdown clock to any corner while watching lectures.
- **Earned breaks and local SQLite log.** Complete focus blocks to earn break tokens; everything stays in `%LOCALAPPDATA%\LockTheFin`.

## Download

Grab the standalone Windows executable (`lockthefin.exe`) from [GitHub Releases](https://github.com/GokulAnand14/lockthefin/releases).

## Build from source

```powershell
npm install
cargo test --manifest-path src-tauri\Cargo.toml
npm run tauri build -- --no-bundle
```
