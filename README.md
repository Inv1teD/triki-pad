<p align="center">
  <img src="docs/banner.svg" alt="Triki Pad: twist, tap, flip and shake a bottle cap to control Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Inv1teD/triki-pad/releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/Inv1teD/triki-pad?style=flat-square&label=download&color=4dff8f&labelColor=16181c"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-4dff8f?style=flat-square&labelColor=16181c"></a>
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-c4c8cd?style=flat-square&labelColor=16181c">
  <img alt="Rust and Python" src="https://img.shields.io/badge/Rust%20%2B%20Python-c4c8cd?style=flat-square&labelColor=16181c">
  <img alt="100% vibe-coded" src="https://img.shields.io/badge/100%25-vibe--coded-4dff8f?style=flat-square&labelColor=16181c">
</p>

<p align="center">
  <b>English</b> · <a href="README.uk.md">Українською</a>
</p>

---

**Triki Pad** turns the little Bluetooth **Triki** bottle cap into a remote for your Windows PC.
Click it, twist it, flip it over or give it a shake, and it presses a key, changes the volume,
skips a track or opens a program or game.

It talks to the cap directly over Bluetooth LE. No account, no cloud.

<p align="center">
  <img src="docs/window.png" alt="Triki Pad window: a live 3D cap in the middle, gesture slots around it" width="100%">
</p>

## Contents

- [Features](#features)
- [Gestures](#gestures)
- [Getting started](#getting-started)
- [Using it](#using-it)
- [iPhone instead of a cap](#iphone-instead-of-a-cap)
- [Troubleshooting](#troubleshooting)
- [Languages](#languages)
- [Two versions: Rust and Python](#two-versions-rust-and-python)
- [Development](#development)
- [A note on how this was made](#a-note-on-how-this-was-made)
- [License](#license)

## Features

- **14 gestures, one slot each.** Single, double and triple click, hold, turning left and right
  (with or without the button pressed), flipping upside down and back, shaking, and tapping the
  cap's body once or twice.
- **An off switch in the cap.** Hold the button for 3 seconds to turn **Control** off or back on.
- **Anything can go in a slot.** Ready-made actions (volume, media keys, mouse clicks, screenshot,
  lock, and more), any key combination you record or type (`ctrl+shift+m`), any program from the
  Start menu, a file, a Steam game or a link.
- **Profiles.** Up to six complete sets of actions, say one for games and one for music, switched
  with a gesture of your choice.
- **Push to talk.** "While the button is held" keeps a key down for as long as you press the cap.
- **A live 3D cap.** The model in the window turns, tilts, flips and clicks along with the real
  one, and the ring around it shows where the next turn step will fire.
- **No cap at hand? Use an iPhone.** The companion app stands in for the cap, and its screen doubles
  as a trackpad for the computer.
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

**You need:** Windows 10 or 11 with Bluetooth (tested on 11) and a Triki cap.

1. Download **Triki-Pad-…-windows-x64.zip** from the
   [latest release](https://github.com/Inv1teD/triki-pad/releases/latest) and unpack it somewhere
   permanent. Inside is a single `Triki Pad.exe`: nothing to install.
2. Run `Triki Pad.exe`. It isn't signed, so Windows may warn about it:
   **More info → Run anyway**.
3. **Close the Żappka app on your phone** (the cap only keeps one connection at a time)
   and **press the button on the cap**. Within a few seconds the window shows
   **Connected** and the cap's name.

<details>
<summary>Start with Windows</summary>

Press Win+R, type `shell:startup`, and make a shortcut there to `Triki Pad.exe` with `--tray` after
it. It then starts quietly, with only the tray icon. To stop that: Task Manager → Startup apps.
</details>

<details>
<summary>Windows blocks the exe completely?</summary>

Smart App Control in Windows 11 blocks unsigned programs, and there's no "Run anyway" for it. Use
the [Python version](python/README.md) instead: it runs through Python, which Smart App Control
allows. It has the same window, gestures and settings.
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
goes the wrong way. Settings live in `%APPDATA%\TrikiPad\config.json`, the same file for both
versions, so switching between them keeps everything.

## iPhone instead of a cap

<p align="center">
  <img src="docs/iphone.png" alt="An orange phone in place of the cap in the Triki Pad window" width="70%">
</p>

The app in [`ios/`](ios/README.md) makes an iPhone speak the cap's Bluetooth protocol. The whole screen is the
button; turning, flipping, shaking and tapping work as on the cap, and the window shows a phone instead of the
cap. It works while the app is open on the phone. It isn't in the App Store: you build it with Xcode, see
[ios/README.md](ios/README.md).

**Trackpad.** Double tap the phone, or press **Trackpad** on it, and the screen moves the pointer:

| On the phone | On the computer |
|---|---|
| One finger | Move the pointer |
| Tap / double tap | Click / double click |
| Tap with two fingers | Right click |
| Slide two fingers | Scroll, with inertia |
| Hold a finger still for half a second | Press and hold the button, until you lift |
| Tap, then touch again and slide | Drag |
| Three or four fingers up / down | Mission Control / windows of the app |
| Three or four fingers left / right | Next / previous desktop |
| Pinch / spread three or more fingers | Apps / show the desktop |
| Two fingers in from the right edge | Notification Center |
| **Done** | Back to gestures |

On Windows the same swipes open Task View, switch virtual desktops, open Start, show the desktop and open
notifications. The trackpad follows the phone when you turn it sideways, even flat on the table. Pointer speed
is under the phone in the window.

**First connection.** The computer and the phone show a six-digit code. Allow the connection on both, and only
if the codes match. Both remember it, and everything between them is encrypted. To forget the phones, quit
Triki Pad and delete `phones.json` next to the settings. Versions before 2.2.0 don't connect to the new app, so
update both.

On the phone the double tap always means the trackpad; the action in that slot stays for the cap.

## Troubleshooting

| Problem | Try this |
|---|---|
| The iPhone is not found | Keep Triki Pad open on the phone and allow it Bluetooth. |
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

Every language is one file in [`assets/lang/`](assets/lang), shared by both versions. To add one:

1. Copy `en.json` to a file named after the language code, e.g. `pl.json`.
2. Set `"name"` to the language's own name (`"Polski"`) and translate the values.
   Keep the keys, and keep `{}` where it appears: a name or number goes there.
3. Restart the Python version, or rebuild the Rust one. The language shows up in the menu by itself.

Anything left untranslated falls back to Ukrainian. Pull requests with new languages are very welcome.

## Two versions: Rust and Python

Triki Pad started in Python and was then rewritten in Rust. Both live in this repository, do the
same thing and read the same settings file.

| | [Rust](rust/README.md) | [Python](python/README.md) |
|---|---|---|
| What you get | One `Triki Pad.exe` (13 MB) from [Releases](https://github.com/Inv1teD/triki-pad/releases) | Source you start with `start.bat` and Python 3.11+ |
| Window | egui; the 3D cap is drawn with wgpu | A WebView2 page; the 3D cap is three.js |
| Role | The release build | The original and the reference the Rust code is checked against |
| Use it when | Normally | Smart App Control blocks the exe, or you'd rather tinker in Python |

```
assets/   translations (lang/*.json) and the icon, shared by both versions
docs/     FAQ, banner and screenshots
ios/      the iPhone app that stands in for a cap
rust/     the Rust version: crates, packaging for Windows and macOS
python/   the Python version: start.bat, src, tests
```

Inside, both work the same way. The cap streams its gyroscope, accelerometer and button state
over Bluetooth LE. A background process turns that into gestures and presses keys. The window is
a separate process that only exists while it's open; it talks to the background part through
stdin/stdout with the same JSON messages in both versions, so nothing listens on the network.

## Development

```powershell
cd rust;   cargo test --workspace
cd python; .venv\Scripts\python -m unittest   # after running start.bat once
```

The Rust gestures, mouse mode and action parsing are checked against traces recorded from the
Python code, so a change in behaviour goes into Python first; then the traces are recorded again
and the Rust code follows. Details in [rust/README.md](rust/README.md) and
[python/README.md](python/README.md).

To tune gesture thresholds on a real cap, start either version with `TRIKI_RECORD` set to a file
path: every sensor frame and every recognised gesture is appended to that file.

## A note on how this was made

Triki Pad is **100% vibe-coded**. Every line here, from the Bluetooth reverse-engineering to the
3D cap and the little drawings, was written by an AI (Claude Code), guided by a person who had
a bottle cap, an idea and a lot of patience for "no, a bit to the left".

It works, it has tests, and it was tried with real caps. Still, it's a hobby project made for
fun, not a product. If something feels rough, that's honest: please open an issue, be kind,
and maybe send a fix. It'll probably be vibe-coded too.

## License

[MIT](LICENSE). The Python version includes three.js under its own MIT license
([python/src/ui/three.LICENSE](python/src/ui/three.LICENSE)).

Triki Pad is an independent fan project. It is not affiliated with, endorsed by or connected to
Żabka. "Żabka", "Żappka" and "Triki" are names of their respective owners.
