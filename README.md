<p align="center">
  <img src="docs/banner.svg" alt="Triki Pad: twist, tap, flip and shake a bottle cap to control Windows" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-4dff8f?style=flat-square&labelColor=16181c"></a>
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-c4c8cd?style=flat-square&labelColor=16181c">
  <img alt="Python 3.11+" src="https://img.shields.io/badge/Python-3.11%2B-c4c8cd?style=flat-square&labelColor=16181c">
  <img alt="100% vibe-coded" src="https://img.shields.io/badge/100%25-vibe--coded-4dff8f?style=flat-square&labelColor=16181c">
</p>

<p align="center">
  <b>English</b> · <a href="README.uk.md">Українською</a>
</p>

---

**Triki Pad** turns the little Bluetooth **Triki** bottle cap into a remote for your Windows PC.
Click it, twist it, flip it over or give it a shake, and it presses a key, changes the volume,
skips a track or opens a program or game.

It talks to the cap directly over Bluetooth LE. No phone, no account, no cloud.

<p align="center">
  <img src="docs/window.png" alt="Triki Pad window: a live 3D cap in the middle, gesture slots around it" width="100%">
</p>

## Contents

- [Features](#features)
- [Gestures](#gestures)
- [Getting started](#getting-started)
- [Using it](#using-it)
- [Troubleshooting](#troubleshooting)
- [Languages](#languages)
- [How it works](#how-it-works)
- [Development](#development)
- [A note on how this was made](#a-note-on-how-this-was-made)
- [License](#license)

## Features

- **14 gestures, one slot each.** Single, double and triple click, hold, turning left and right
  (with or without the button pressed), flipping upside down and back, shaking, and tapping the
  cap's body once or twice.
- **An off switch in the cap.** Hold the button for 3 seconds to turn **Control** off or back on.
- **Anything can go in a slot.** Ready-made actions (volume, media keys, mouse clicks, screenshot, lock, and
  more), any key combination you record or type (`ctrl+shift+m`), any program from the Start
  menu, a file, a Steam game or a link.
- **Profiles.** Up to six complete sets of actions, say one for games and one for music, switched
  with a gesture of your choice.
- **Push to talk.** "While the button is held" keeps a key down for as long as you press the cap.
- **A live 3D cap.** The model in the window turns, tilts, flips and clicks along with the real
  one, and the ring around it shows where the next turn step will fire.
- **Lives in the tray.** Closing the window frees its memory; only the small part that listens
  to the cap stays running. The tray icon fills up with the battery level.
- **Ukrainian and English**, and adding another language is adding one file.

## Gestures

| Gesture | What you do | Default |
|---|---|---|
| Click / double / triple | Press the cap once, twice or three times | Click sends **F13** |
| Hold | Press, keep it down for a second, let go | |
| While the button is held | The key stays down while you press (push to talk) | |
| Turn left / right | Rotate the cap on the table | |
| Turn left / right with button | Hold the button and rotate | **Volume down / up** |
| Flipped upside down / back | Turn the cap over, then back | |
| Shake | At least four sharp shakes within a second | |
| Tap / double tap | Knock on the side of the cap without pressing the button | |

The turn **step** (how many degrees make one step) is adjustable from 5° to 90° in the window.

## Getting started

> **No Python?** [Releases](https://github.com/Inv1teD/triki-pad/releases) has a single
> `Triki Pad.exe` from the new Rust version ([`rust/`](rust/README.md)): download, unpack, run.
> It's newer and less tested than the Python app below.

**You need:** Windows 10 or 11 with Bluetooth (tested on 11), a Triki cap, and
[Python 3.11 or newer](https://www.python.org/downloads/) (tested on 3.12).

1. Download this repository (**Code → Download ZIP**) and unpack it somewhere permanent.
2. Double-click **`start.bat`**. The first start takes a minute: it creates a private
   `.venv` folder next to the program and downloads four libraries into it.
   After that it starts instantly.
3. **Close the Żappka app on your phone** (the cap only keeps one connection at a time)
   and **press the button on the cap**. Within a few seconds the window shows
   **Connected** and the cap's name.

<details>
<summary>Windows won't run <code>start.bat</code>?</summary>

It's an unsigned script, so Windows may warn about it. You can do the same by hand in a terminal
opened in the program folder:

```powershell
py -3 -m venv .venv
.venv\Scripts\python -m pip install -r requirements.txt
.venv\Scripts\pythonw src\app.py
```

There is no `.exe` on purpose: Smart App Control blocks unsigned executables unpredictably,
while running through Python works with it switched on.
</details>

<details>
<summary>Build a real <code>Triki Pad.exe</code></summary>

Run `start.bat` once, then `packaging\build.bat`. A minute later `dist\Triki Pad\Triki Pad.exe` is
ready: Python and every library are inside that folder, so it runs on its own, and Task Manager
shows it as Triki Pad with the cap icon. Copy the whole `dist\Triki Pad` folder, not just the exe.
`Triki Pad.exe --tray` starts with only the tray icon.
</details>

<details>
<summary>Start with Windows</summary>

Put a shortcut into the `shell:startup` folder: to `Triki Pad.exe --tray` if you built it, otherwise
to `Triki Pad.pyw` (after running `start.bat` once). Both start quietly, with only the tray icon.
Without the exe, Task Manager's process list shows it as Python.
</details>

## Using it

**Assign an action.** Click a gesture's slot and start typing: an action, a program name, a key
combination like `alt+f4`, or a link such as `steam://rungameid/1422450`. Press Enter. You can
also record keys or pick a file. Slots flash green when their gesture fires; a white flash means
the gesture was recognised but nothing was sent (the slot is empty or **Control** is off).

**Switch between profiles.** Press **+** above the cap to add a profile, name it and fill its slots.
Then give one gesture, for example the double click, the action **Next profile**. That gesture is
shared by all profiles, so you can always get back. You can also click a profile's name; clicking
the active one renames or deletes it. With several profiles, the tray tooltip shows the active one.

**Dim the keyboard.** *Keyboard light up* and *Keyboard light down* change the keyboard backlight,
best assigned to turning. Two keyboards work: a NuPhy Air75 V3 (10% a step) and an IQUNIX MQ80
(one of its 9 levels a step, through VIA). Both have to be connected by cable; the NuPhy's 2.4 GHz
receiver is untested, and Bluetooth can't do it.

**Mute yourself in Discord.** Click is set to **F13** out of the box, a key no keyboard has, so
it clashes with nothing. In Discord, go to *Settings → Keybinds → Toggle Mute*, start recording
and press the cap. If a game runs as administrator, run Discord and Triki Pad as administrator
too, or Windows won't pass the key along.

**Align the 3D model.** If the model leans the wrong way, press **Align** and follow the two
pictures: lay the cap flat with the letter T facing you, then lift the near edge and put it
down. The model remembers this for each cap.

<p align="center">
  <img src="docs/align-1.png" alt="Step 1: lay the cap flat, T facing up, stem toward you" width="49%">
  <img src="docs/align-2.png" alt="Step 2: lift the near edge and put it back" width="49%">
</p>

**Turn everything off for a moment.** Hold the cap's button for 3 seconds: **Control** switches
off, and the same again switches it back on. This doesn't work in a profile that uses "While the
button is held", since you can hold that one as long as you like.

**For the brave: mouse mode.** It's tucked away on purpose. Give one gesture (a tap, say) the
action **Mouse mode on / off**. While it's on, a switch appears under the cap to pick **Tilt** or
**Turn** and the speed, and the button and turn slots show what they do as a mouse. The other
gestures keep their actions.

| | Tilt | Turn |
|---|---|---|
| Pointer | Tilt the cap like a joystick; the further, the faster | Turn: left and right. Turn with the button: up and down |
| Left click | Click | Click |
| Right click | Hold for a second | Hold for a second |
| Drag | Hold the button and tilt | |
| Scroll | Turn; turn with the button scrolls sideways | |

Tilt is measured from lying flat, with the top of the letter T pointing away from you, so run
**Align** once first.

**Save the battery.** While connected, a press is a click, so it won't turn the cap off.
Press **Disconnect** in the window (or the tray menu), then the cap's button: the LED blinks
twice. To come back, press **Connect** and the button again.

Other handy switches: **Flip** if the model is shown upside down, **Left ⇄ right** if turning
goes the wrong way. Settings live in `%APPDATA%\TrikiPad\config.json`.

## Troubleshooting

| Problem | Try this |
|---|---|
| It never connects | Close Żappka on your phone, press the cap's button, bring it closer. Don't pair it in Windows Bluetooth settings; Triki Pad finds it itself. |
| Slots flash white, nothing happens | Turn on **Control**. |
| The gesture doesn't switch profiles | Add a second profile and turn on **Control**. If the slot says it's blocked, clear "While the button is held" in that profile. |
| A single click feels slow | A double or triple click is assigned, so a click waits 0.35 s for the next one. |
| Turning is too jumpy or too lazy | Change **Step**: 15° gives many small steps, 40–50° is calmer. |
| A game ignores the keys | The game runs as administrator; run Triki Pad as administrator too. |
| Reconnecting takes a while after a crash | Give it up to half a minute: the cap needs time to notice the old link is gone. |

There's a much longer FAQ, with everything learned from real caps, in [docs/FAQ.md](docs/FAQ.md)
(in Ukrainian).

## Languages

Pick the language in the bottom-right tile. The tray menu follows the window.

Every language is one file in [`src/ui/lang/`](src/ui/lang). To add one:

1. Copy `en.json` to a file named after the language code, e.g. `pl.json`.
2. Set `"name"` to the language's own name (`"Polski"`) and translate the values.
   Keep the keys, and keep `{}` where it appears: a name or number goes there.
3. Restart Triki Pad. The language shows up in the menu by itself.

Anything left untranslated falls back to Ukrainian. Pull requests with new languages are very welcome.

## How it works

The cap streams its gyroscope, accelerometer and button state over Bluetooth LE. A background
process turns that into gestures and sends keys with `SendInput`. The window is a separate
WebView2 process that only exists while it's open; it talks to the background part through
stdin/stdout, so nothing listens on the network.

```
start.bat, Triki Pad.pyw   start it (with or without the window)
src/                       the program
packaging/                 build.bat and the PyInstaller recipe for Triki Pad.exe
  ui/                      the window's page and its translations (ui/lang)
tests/                     unit tests
docs/                      FAQ, banner and screenshots
```

| In `src/` | What it does |
|---|---|
| `app.py` | Background part: settings, profiles, state, starts the window |
| `link.py` | Bluetooth LE ([bleak](https://github.com/hbldh/bleak)) |
| `gestures.py` | Sensor frames → gestures; thresholds at the top of `Recognizer` |
| `actions.py` | Actions and key presses (`SendInput`), launching programs |
| `mouse.py` | Mouse mode: pointer, clicks, drag and scroll from tilt or turn |
| `backlight.py` | Keyboard backlight: NuPhy Air75 V3, and IQUNIX MQ80 through VIA |
| `tray.py` | Tray icon and menu ([pystray](https://github.com/moses-palmer/pystray)) |
| `window.py` | WebView2 window ([pywebview](https://github.com/r0x0r/pywebview)) and real program icons |
| `lang.py` | Loads `ui/lang/*.json` for the background part |
| `ui/` | The window: `main.js` slots, `cap.js` 3D cap and waves, `dial.js` ring, `motion.js` orientation, `align-art.js` alignment pictures, `icons.js` icons, `i18n.js` translations, [three.js](https://threejs.org) |

## Development

```powershell
.venv\Scripts\python -m unittest
```

To tune gesture thresholds on a real cap, start it with `TRIKI_RECORD` set to a file path: every
sensor frame and every recognised gesture is appended to that file.

Tested on Windows 11 with Python 3.12 and real caps: connecting, clicks, holds, turns with and
without the button, volume, flips, shakes and disconnect/connect. Key presses and launching
programs were tested with simulated gestures, switching profiles with recorded double clicks, and
the backlight on a NuPhy Air75 V3 by cable (firmware 2.0.2.8). Not tested yet: launching games, media keys,
Discord mute end to end, and behaviour after Bluetooth is switched off. Reports are welcome.

## A note on how this was made

Triki Pad is **100% vibe-coded**. Every line here, from the Bluetooth reverse-engineering to the
3D cap and the little drawings, was written by an AI (Claude Code), guided by a person who had
a bottle cap, an idea and a lot of patience for "no, a bit to the left".

It works, it has tests, and it was tried with real caps. Still, it's a hobby project made for
fun, not a product. If something feels rough, that's honest: please open an issue, be kind,
and maybe send a fix. It'll probably be vibe-coded too.

## License

[MIT](LICENSE). three.js is included under its own MIT license ([src/ui/three.LICENSE](src/ui/three.LICENSE)).

Triki Pad is an independent fan project. It is not affiliated with, endorsed by or connected to
Żabka. "Żabka", "Żappka" and "Triki" are names of their respective owners.
