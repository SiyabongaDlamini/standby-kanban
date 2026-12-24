# Contributing to StandBy Kanban

Thank you for your interest in contributing to **StandBy Kanban**! This project is intentionally engineered to stay ultra-lightweight, distraction-free, and 100% native to macOS.

## Core Design Principles

Before opening a pull request, please make sure your changes preserve these core principles:

1. **100% Pure Rust + Native Apple AppKit + SQLite** — No Electron, WebViews, JavaScript, or external runtime dependencies. UI rendering uses AppKit, CoreGraphics, and QuartzCore via `objc2`.
2. **Near-Zero Idle CPU & GPU** — Avoid continuous repaints or busy polling loops when the overlay is idle so laptops stay cool and silent.
3. **Distraction-Free Apple StandBy Aesthetic** — Keep chrome hover-only, use pure CoreGraphics vector icons (no emojis), preserve `SF Pro Rounded` typography, and avoid adding visual clutter.
4. **Crash-Safe Local Persistence** — All task state and user preferences belong in the embedded SQLite database (`WAL` + `synchronous = FULL`), with safe non-destructive schema migrations.
5. **Single-Task Focus First** — Keep `Doing` locked to a single active task unless explicitly configurable without cluttering the UI.

## Development Setup

### Prerequisites
- macOS 13.0+ (Apple Silicon or Intel)
- Rust toolchain (`rustup` / `cargo`)

### Clone & Test
```bash
git clone https://github.com/SiyabongaDlamini/standby-kanban.git
cd standby-kanban
cargo test
cargo run
```

### Visual Verification (Required for UI Changes)
StandBy Kanban includes a built-in 2x Retina preview renderer so every UI change can be inspected pixel-by-pixel:

```bash
cargo build --release
./target/release/standby-kanban --render-previews assets/screenshots
./target/release/standby-kanban --render-icon assets/icon.png
```

Inspect the updated screenshots in `assets/screenshots/` across `Board`, `Focus`, `Log`, `Mini Pill`, `Ghost`, and `Night Mode` before opening your PR.

### Packaging Check
```bash
./scripts/package-dmg.sh
```

## Pull Request Checklist

- [ ] `cargo test` passes with zero errors and zero compiler warnings.
- [ ] `cargo build --release` succeeds cleanly.
- [ ] UI changes have been visually verified using `--render-previews` (and updated screenshots included if the UI changed).
- [ ] New SQLite schema changes include a safe non-destructive migration and unit tests in `src/db.rs`.
- [ ] Commits are concise and focused on a single improvement or fix.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
