# Triki Pad in Rust

A native rewrite of Triki Pad for macOS and Windows: egui for the window, a hand-written wgpu
renderer for the 3D cap, btleplug for Bluetooth. The Python app in `../src` stays as the reference
until this one has been tried with a real cap. Design and crate contract: [ARCHITECTURE.md](ARCHITECTURE.md).

## Build and run

```sh
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test --workspace
cargo run -p triki-pad                  # background part + window
cargo run -p triki-pad -- --tray        # menu bar icon only
cargo run -p triki-window --example demo -- --lang en   # the window with a fake cap
```

**macOS app:** `packaging/macos/bundle.sh` builds `dist/Triki Pad.app` (Apple Silicon) and signs it
with a Developer ID identity if the keychain has one (then prints the notarization commands),
otherwise with Apple Development, otherwise ad-hoc. On first start macOS asks for Bluetooth, and
key presses need **System Settings → Privacy & Security → Accessibility → Triki Pad**.

**Windows:** `packaging\windows\build.ps1` on a Windows machine with Rust (MSVC) builds
`dist\Triki Pad\Triki Pad.exe`. From a Mac, `brew install mingw-w64`,
`rustup target add x86_64-pc-windows-gnu` and
`CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --release --target x86_64-pc-windows-gnu -p triki-pad`
give a test build.

## Crates

| Crate | What it does |
|---|---|
| `core` | gestures, actions, mouse mode, settings, profiles, translations: no OS calls |
| `platform` | key and mouse injection, app list, launching, icons, keyboard backlight, single instance |
| `render` | the 3D cap scene (wgpu + WGSL) as an egui paint callback |
| `window` | the window process (egui) |
| `app` | the `triki-pad` binary: Bluetooth, menu bar / tray icon, starts the window, packaging |

## Status

Verified on macOS (Apple Silicon):
- 131 tests pass; clippy with `-D warnings` and rustfmt are clean; Windows (`x86_64-pc-windows-msvc`) type-checks.
- Gestures, mouse mode, action parsing and settings match the Python code exactly on recorded
  traces (`crates/core/tests/traces`, made by `record.py` from the Python modules).
- The 3D scene matches three.js renders of the original within 1–2/255 per channel.
- The release `.app` (9 MB) starts, keeps one copy, opens and closes its window; idle: background
  ~0% CPU / 74 MB, window ~0.2% CPU. With the pad at rest or the window in the background the
  window stops presenting and the Metal driver releases its per-window pool: GPU memory 264 → 48 MB
  about 10 s later (`footprint`, "Owned physical footprint (unmapped) (graphics)").

Verified on Windows 11 (x64, MSVC):
- `packaging\windows\build.ps1` builds a single 12 MB `Triki Pad.exe`; it connects to a real cap over
  Bluetooth, reads the existing `%APPDATA%\TrikiPad\config.json` and draws the window and the 3D cap.
- 120 of 121 tests pass; `pointer_matches_python` differs from the Python trace in the 15th digit
  (Windows `sin`/`cos` round differently from macOS), which does not change behaviour.

Not verified yet:
- Bluetooth with a real cap on macOS (the permission prompt was not answered).
- Real key presses, media keys, mouse movement and scroll direction on macOS; menu bar menu clicks.
- Keyboard backlight on a real NuPhy Air75 V3 or IQUNIX MQ80.
- Key presses, media keys and launching programs on Windows with a real cap.
