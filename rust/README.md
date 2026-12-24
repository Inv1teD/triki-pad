# Triki Pad in Rust

The release build of Triki Pad: egui for the window, a hand-written wgpu renderer for the 3D cap,
btleplug for Bluetooth. It does what the [Python version](../python/README.md) does, reads the same
settings file, and uses the shared translations and icon in [`../assets`](../assets). What it does
and how to use it is in the [main README](../README.md); the design is in
[ARCHITECTURE.md](ARCHITECTURE.md).

## Build and run

You need [Rust](https://rustup.rs) (stable). On Windows also Visual Studio Build Tools with the
"C++ build tools" (MSVC) and a Windows 10/11 SDK.

```sh
cargo test --workspace
cargo run -p triki-pad                  # background part + window
cargo run -p triki-pad -- --tray        # tray / menu bar icon only
cargo run -p triki-window --example demo -- --lang en   # the window with a fake cap
```

**Windows exe:** `packaging\windows\build.ps1` builds `dist\Triki Pad\Triki Pad.exe`, one file with
the C runtime built in (see `.cargo/config.toml`), so it needs no Visual C++ Redistributable.
Quit a running Triki Pad first: Windows won't overwrite an exe that's running. Releases attach this
file zipped as `Triki-Pad-<version>-windows-x64.zip`.

**macOS app:** `packaging/macos/bundle.sh` builds `dist/Triki Pad.app` (Apple Silicon) and signs it
with a Developer ID identity if the keychain has one (then prints the notarization commands),
otherwise with Apple Development, otherwise ad-hoc. On first start macOS asks for Bluetooth, and
key presses need **System Settings → Privacy & Security → Accessibility → Triki Pad**.

Languages are every `../assets/lang/*.json`, embedded at build time (`crates/core/build.rs`), so a
new language file needs a rebuild and nothing else.

## Crates

| Crate | What it does |
|---|---|
| `core` | gestures, actions, mouse mode, settings, profiles, translations: no OS calls |
| `platform` | key and mouse injection, app list, launching, icons, keyboard backlight, single instance |
| `render` | the 3D cap scene (wgpu + WGSL) as an egui paint callback |
| `window` | the window process (egui) |
| `app` | the `triki-pad` binary: Bluetooth, tray / menu bar icon, starts the window |

## Matching the Python version

`crates/core/tests/traces/*.jsonl` are recorded from the Python code by `record.py` there; the Rust
tests replay them and expect the same gestures, mouse moves, parsed actions and settings. After a
change in the Python behaviour, run `record.py` again (see the [Python README](../python/README.md#test))
and make the Rust code follow.

## Status

**Windows 11 (x64, MSVC):** the release exe connects to a real cap over Bluetooth, reads the existing
settings, draws the window and the 3D cap, starts from the Startup folder, and gestures press keys
(F13, volume). All tests pass; clippy with `-D warnings` and rustfmt are clean. The traces are
recorded on macOS, and Windows rounds `sin`/`cos` slightly differently, so mouse-mode numbers are
compared to the last few bits; everything else matches exactly.

**macOS (Apple Silicon):** all tests pass; clippy with `-D warnings` and rustfmt are clean. The
release `.app` (9 MB) starts, keeps one copy, opens and closes its window; idle: background ~0% CPU
/ 74 MB, window ~0.2% CPU. With the cap at rest or the window in the background the window stops
presenting, and GPU memory drops from 264 to 48 MB about 10 s later.

The 3D scene matches three.js renders of the Python version within 1–2/255 per channel.

**iPhone:** gestures and the trackpad were tried with an iPhone 17 Pro Max on macOS. The trackpad on Windows
is built but untested.

**Not verified yet:** Bluetooth with a real cap on macOS; key presses, media keys and the menu bar
menu on macOS; mouse mode and launching programs on a real cap; the keyboard backlight on a real
NuPhy Air75 V3 or IQUNIX MQ80.
