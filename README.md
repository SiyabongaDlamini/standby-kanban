<div align="center">
  <img src="assets/icon.png" alt="StandBy Kanban Icon" width="112" height="112" />
  <h1>StandBy Kanban</h1>
  <p><strong>Apple's iPhone StandBy Mode — rebuilt as a minimal, always-on-top macOS floating Kanban overlay in 100% pure Rust + AppKit + SQLite.</strong></p>
  <p>
    <a href="https://github.com/SiyabongaDlamini/standby-kanban/actions/workflows/ci.yml">
      <img src="https://github.com/SiyabongaDlamini/standby-kanban/actions/workflows/ci.yml/badge.svg" alt="macOS Build" />
    </a>
    <img src="https://img.shields.io/badge/Rust-100%25-000000?style=flat&logo=rust&logoColor=white" alt="100% Rust" />
    <img src="https://img.shields.io/badge/macOS-13%2B-000000?style=flat&logo=apple&logoColor=white" alt="macOS 13+" />
    <img src="https://img.shields.io/badge/Binary-~2.2%20MB-C69A34?style=flat" alt="2.2 MB Binary" />
    <img src="https://img.shields.io/badge/Storage-SQLite%20WAL-1C1C1E?style=flat" alt="SQLite WAL" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-white?style=flat" alt="MIT License" />
    </a>
  </p>
</div>

<br />

<div align="center">
  <table>
    <tr>
      <td align="center" width="50%">
        <img src="assets/screenshots/board-default.png" alt="StandBy Kanban Default Board" width="100%" />
        <br />
        <sub><strong>Board View (At Rest)</strong> — Distraction-free OLED glass with hover chrome hidden</sub>
      </td>
      <td align="center" width="50%">
        <img src="assets/screenshots/board-hover.png" alt="StandBy Kanban Hover Controls" width="100%" />
        <br />
        <sub><strong>Board View (On Hover)</strong> — Apple StandBy capsules, WIP 1/1 lock & StandBy Gold</sub>
      </td>
    </tr>
  </table>
</div>

---

## Why StandBy Kanban?

Most task managers are heavy Electron windows buried behind tabs—so you forget what you're working on and juggle five tasks at once. **StandBy Kanban** is built directly on Apple's native **AppKit**, **CoreGraphics**, **QuartzCore**, and embedded **SQLite** in **100% pure Rust** (`objc2`):

- **~2.2 MB native binary (`~1.7 MB` `.dmg`)** — zero Electron, zero WebView, zero JavaScript, near-zero idle CPU so your Mac stays cool and quiet.
- **Lives in the Menu Bar, never the Dock** — runs as a native macOS `LSUIElement` accessory (`NSApplicationActivationPolicy::Accessory`) pinned at `NSStatusWindowLevel` across all Spaces and full-screen apps.
- **Strict Single-Task Lock (`Doing 1/1`)** — atomically enforces at most **one active task** in `Doing` so starting a new task automatically moves the previous one back to `To Do`.
- **Crystal-Clear Ghost & Click-Through Mode** — drops background opacity to `18%` and disables backdrop blur so you can read documents or code right behind the overlay; right-click `◐` or press `⌘⇧G` to pass clicks straight through.
- **Crash-Safe Local SQLite Storage** — WAL mode with `synchronous = FULL` at `~/Library/Application Support/StandByKanban/kanban.db` so tasks, theme, position, and daily completed logs survive sudden shutdowns or battery loss.
- **Native Apple Feel** — genuine `SF Pro Rounded` typography, CoreGraphics vector icons, Apple `NSSound` system cues, and Force Touch trackpad haptics.

---

## Feature Showcase

### Inline Brain-Dump Capture & StandBy Focus View
Press `⌘⇧N` from any app (or click `+` / press `N`) to drop a distracting thought straight into `To Do` without losing momentum. Switch to **Focus** for a glanceable single-task StandBy display with one-click completion (`✓`) and auto-promotion of your next task.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/board-capture.png" alt="Inline Quick Capture" width="100%" />
      <br />
      <sub><strong>Instant Brain-Dump Capture</strong> — Type directly into <code>To Do</code> with <code>⌘⇧N</code> or <code>+</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/focus-standby.png" alt="StandBy Focus View" width="100%" />
      <br />
      <sub><strong>Focus View</strong> — Oversized StandBy Gold task lock with one-click Complete &amp; Next</sub>
    </td>
  </tr>
</table>

### Auto-Clean Daily Archive Log & Night Mode
Completed tasks from earlier days auto-archive every morning into SQLite so `Done` starts fresh while your full history stays browsable in **Log**. Toggle **Night Mode** (`☾`) for low-light crimson StandBy glass.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/log-daily.png" alt="Daily SQLite Archive Log" width="100%" />
      <br />
      <sub><strong>Daily SQLite Log</strong> — Auto-archives previous days' completed tasks</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/night-mode.png" alt="StandBy Night Mode" width="100%" />
      <br />
      <sub><strong>Night Mode</strong> — Low-light crimson StandBy tint across every view</sub>
    </td>
  </tr>
</table>

### Floating Mini Pill Mode
Collapse the board into a sleek `296×48` floating capsule (`⌘⇧K` or click the pill icon) so your active task stays visible without covering your workspace.

<div align="center">
  <img src="assets/screenshots/mini-pill.png" alt="Floating Mini Pill Mode" width="56%" />
  <br />
  <sub><strong>Mini Pill</strong> — Single color-cycle dot, live counts, active task, quick capture &amp; Ghost toggle</sub>
</div>

---

## Quick Start

### Prerequisites
- macOS 13.0 or later (Apple Silicon or Intel)
- [Rust toolchain](https://rustup.rs/) (`rustc` / `cargo`)

### Run from Source
```bash
git clone https://github.com/SiyabongaDlamini/standby-kanban.git
cd standby-kanban
cargo run --release
```

### Build the macOS `.app` Bundle & `.dmg` Installer
```bash
chmod +x scripts/package-dmg.sh
./scripts/package-dmg.sh
```
This builds the release binary, renders `AppIcon.icns`, bundles `dist/StandByKanban.app`, and creates `dist/StandByKanban-0.2.0.dmg` ready to drag into `/Applications`.

---

## Controls & Shortcuts

| Action | Gesture / Shortcut |
| --- | --- |
| Move anywhere on screen | Click and drag anywhere on empty glass |
| Advance / move back a task | Left-click card (`To Do → Doing → Done`) · Right-click card to move back |
| Delete a task | Hover card and click `×` |
| Instant Brain-Dump Quick Capture | Global `⌘⇧N`, local `N`, or click `+` |
| Toggle Mini Pill / Expanded Board | Global `⌘⇧K`, local `P`, or click Pill icon |
| Toggle Click-Through Ghost Mode | Global `⌘⇧G`, local `G`, right-click `◐`, or Menu Bar |
| Cycle glass opacity (to Ghost Read-Through) | Click `◐` or press `T` |
| Cycle StandBy accent colors (starts at `#C69A34` Gold) | Click single color dot or press `C` |
| Toggle Night Mode (crimson tint) | Click `☾` or press `M` |
| Switch view (`Board` / `Focus` / `Log`) | Horizontal scroll or `Left` / `Right` arrows |
| Resize (`Pill` / `Compact` / `Standard` / `Large`) | Click `⤢` or press `0` / `1` / `2` / `3` |
| Toggle Apple sounds | Click speaker icon or press `S` |
| Hide to `Kanban` menu bar item | Click `×`, press `H`, or `Esc` |

All tasks, daily archives, color preferences, and window coordinates persist locally in `~/Library/Application Support/StandByKanban/kanban.db`.

---

## Project Architecture

```text
standby-kanban/
├── src/
│   ├── main.rs        # Entry point and CLI helpers (--render-previews, --render-icon)
│   ├── window.rs      # Always-on-top NSPanel, NSVisualEffectView glass, Menu Bar, hotkeys
│   ├── render.rs      # Board, Focus, Daily Log, Mini Pill & Hover-only StandBy chrome
│   ├── state.rs       # App state, WIP 1/1 actions, capture buffer, hit-testing
│   ├── db.rs          # Embedded SQLite (WAL + FULL sync), schema migrations & daily archive
│   ├── theme.rs       # StandBy Gold (#C69A34) palette, Night Mode & SF Pro Rounded fonts
│   └── icons.rs       # Pure CoreGraphics vector icons (zero emojis)
├── scripts/
│   └── package-dmg.sh # Reproducible .app and .dmg packaging script
├── assets/
│   ├── Info.plist     # macOS LSUIElement accessory bundle metadata
│   ├── icon.png       # 1024x1024 rendered StandBy Kanban icon
│   └── screenshots/   # 2x Retina feature showcase
├── .github/workflows/
│   └── ci.yml         # macOS Rust CI build & test
├── .gitattributes     # Clean 100% Rust Linguist classification
├── CONTRIBUTING.md
└── LICENSE            # MIT
```

---

## Contributing & License

Forks, issues, and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

Released under the [MIT License](LICENSE).
