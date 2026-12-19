# Triki Pad in Python

The original Triki Pad: Python with [bleak](https://github.com/hbldh/bleak) for Bluetooth,
[pystray](https://github.com/moses-palmer/pystray) for the tray icon and a
[pywebview](https://github.com/r0x0r/pywebview) (WebView2) window with a three.js cap. It's the
reference the [Rust version](../rust/README.md) is checked against. What it does and how to use it
is in the [main README](../README.md).

## Run

You need Windows 10 or 11 with Bluetooth and [Python 3.11 or newer](https://www.python.org/downloads/)
(tested on 3.12).

Double-click **`start.bat`** in this folder. The first start takes a minute: it creates a private
`.venv` folder here and downloads four libraries into it. After that it starts instantly.
`Triki Pad.pyw` starts it with only the tray icon: put a shortcut to it into `shell:startup` to
start with Windows.

If Windows won't run `start.bat`, do the same by hand in a terminal opened in this folder:

```powershell
py -3 -m venv .venv
.venv\Scripts\python -m pip install -r requirements.txt
.venv\Scripts\pythonw src\app.py
```

## Test

```powershell
.venv\Scripts\python -m unittest
```

To tune gesture thresholds on a real cap, start it with `TRIKI_RECORD` set to a file path: every
sensor frame and every recognised gesture is appended to that file. The thresholds are at the top
of `Recognizer` in `src/gestures.py`.

After changing gestures, mouse mode, action parsing or settings, record the traces the Rust tests
replay, and make the Rust code match:

```powershell
.venv\Scripts\python ..\rust\crates\core\tests\traces\record.py
```

## Files

| In `src/` | What it does |
|---|---|
| `app.py` | Background part: settings, profiles, state, starts the window |
| `link.py` | Bluetooth LE |
| `gestures.py` | Sensor frames → gestures; thresholds at the top of `Recognizer` |
| `actions.py` | Actions and key presses (`SendInput`), launching programs |
| `mouse.py` | Mouse mode: pointer, clicks, drag and scroll from tilt or turn |
| `backlight.py` | Keyboard backlight: NuPhy Air75 V3, and IQUNIX MQ80 through VIA |
| `tray.py` | Tray icon and menu |
| `window.py` | The WebView2 window and real program icons |
| `lang.py` | Loads `../assets/lang/*.json` for the background part |
| `ui/` | The window: `main.js` slots, `cap.js` 3D cap and waves, `dial.js` ring, `motion.js` orientation, `align-art.js` alignment pictures, `icons.js` icons, `i18n.js` translations, [three.js](https://threejs.org) |

The window maps the whole repository to a made-up local address, so the page can read the shared
translations in `../assets/lang` next to its own files.

## Tested

Windows 11, Python 3.12, real caps: connecting, clicks, holds, turns with and without the button,
volume, flips, shakes, taps, disconnect/connect. With simulated gestures: key presses and launching
programs; profiles with recorded double clicks. Keyboard backlight: NuPhy Air75 V3 by cable
(firmware 2.0.2.8) and IQUNIX MQ80 by cable. Not tested yet: launching games, media keys, Discord
mute end to end, behaviour after Bluetooth is switched off.
