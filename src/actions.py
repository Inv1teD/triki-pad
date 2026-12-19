"""Дії: розбір назви на кнопки й надсилання їх у Windows через SendInput."""
from __future__ import annotations

import ctypes
import json
import os
import queue
import re
import subprocess
import sys
import threading
import time
from ctypes import Structure, Union, c_int32, c_size_t, c_uint16, c_uint32

from lang import tr

# Готові дії у списку: назва -> клавіші. Замість них у полі можна написати свою комбінацію.
NOTHING = "— нічого —"
CHOOSE = "Запустити програму…"  # відкриває вікно вибору, сам по собі нічого не робить
NEXT = "Наступний профіль"  # нічого не натискає: профілі перемикає app.py
MOUSE = "Мишка: увімкнути / вимкнути"  # теж не клавіші: режим мишки вмикає app.py
RUN = "Запустити: "  # далі назва програми; що саме запускати, лежить у налаштуваннях, у "apps"
PRESETS = {NOTHING: "", CHOOSE: ""}
PRESETS.update({f"F{n}": f"f{n}" for n in range(13, 25)})
PRESETS.update({
    "Гучність +": "volume_up",
    "Гучність −": "volume_down",
    "Вимкнути / увімкнути звук": "volume_mute",
    "Пауза / відтворення": "media_play",
    "Наступний трек": "media_next",
    "Попередній трек": "media_prev",
    "Прокрутка вгору": "wheel_up",
    "Прокрутка вниз": "wheel_down",
    "Знімок екрана": "win+shift+s",
    "Показати робочий стіл": "win+d",
    "Диспетчер завдань": "ctrl+shift+esc",
    "Попереднє вікно (Alt+Tab)": "alt+tab",
    "Заблокувати комп'ютер": "lock",
    "Підсвітка клавіатури +": "light_up",
    "Підсвітка клавіатури −": "light_down",
    "Лівий клік мишею": "mouse_left",
    "Правий клік мишею": "mouse_right",
    "Середній клік мишею": "mouse_middle",
    NEXT: "",
    MOUSE: "",
})
PRESETS.update({f"F{n}": f"f{n}" for n in range(1, 13)})

VK = {chr(c).lower(): c for c in range(ord("A"), ord("Z") + 1)}
VK.update({str(d): 0x30 + d for d in range(10)})
VK.update({f"f{n}": 0x6F + n for n in range(1, 25)})
VK.update({
    "ctrl": 0xA2, "shift": 0xA0, "alt": 0xA4, "win": 0x5B,
    "rctrl": 0xA3, "rshift": 0xA1, "ralt": 0xA5,
    "enter": 0x0D, "esc": 0x1B, "space": 0x20, "tab": 0x09, "backspace": 0x08, "capslock": 0x14,
    "left": 0x25, "up": 0x26, "right": 0x27, "down": 0x28,
    "pageup": 0x21, "pagedown": 0x22, "end": 0x23, "home": 0x24, "insert": 0x2D, "delete": 0x2E,
    "printscreen": 0x2C, "pause": 0x13, "scrolllock": 0x91,
    "volume_mute": 0xAD, "volume_down": 0xAE, "volume_up": 0xAF,
    "media_next": 0xB0, "media_prev": 0xB1, "media_stop": 0xB2, "media_play": 0xB3,
    ";": 0xBA, "=": 0xBB, ",": 0xBC, "-": 0xBD, ".": 0xBE, "/": 0xBF, "`": 0xC0,
    "[": 0xDB, "\\": 0xDC, "]": 0xDD, "'": 0xDE,
})
EXTENDED = {0xA3, 0xA5, 0x5B, 0x2C, *range(0x21, 0x29), 0x2D, 0x2E, *range(0xAD, 0xB4)}
SPECIAL = {"wheel_up", "wheel_down", "lock"}
# Кнопки миші: (натиснути, відпустити) для SendInput. Як і клавіші, можна тримати жестом «Поки кнопка затиснута».
BUTTONS = {"mouse_left": (0x2, 0x4), "mouse_right": (0x8, 0x10), "mouse_middle": (0x20, 0x40)}
LIGHT = {"light_up": 10, "light_down": -10}  # на скільки відсотків змінити підсвітку


def parse(text: str, apps: dict | None = None) -> tuple:
    """Назва зі списку або комбінація на зразок ctrl+shift+m -> клавіші. ValueError, якщо незрозуміло.

    Програма, посилання або шлях до файлу -> ("run", що запускати).
    """
    text = text.strip()
    if text.startswith(RUN):
        name = text[len(RUN):]
        if not (target := (apps or {}).get(name)):
            raise ValueError(tr("no_app", name))
        return ("run", target)
    if re.match(r'"?([a-zA-Z]:\\|[a-zA-Z][\w.-]+://)', text):
        return ("run", text.strip('"'))
    text = PRESETS.get(text, text).strip().lower()
    if not text:
        return ()
    if text in SPECIAL or text in LIGHT or text in BUTTONS:
        return (text,)
    keys = []
    for name in (part.strip() for part in text.split("+")):
        if name not in VK:
            raise ValueError(tr("no_key", name))
        keys.append(VK[name])
    return tuple(keys)


def installed_apps() -> dict[str, str]:
    """Усе з меню «Пуск», разом з іграми Steam і застосунками зі Store: назва -> що запускати."""
    out = subprocess.run(
        ["powershell", "-NoProfile", "-Command",
         "[Console]::OutputEncoding = [Text.Encoding]::UTF8; ConvertTo-Json @(Get-StartApps)"],
        stdin=subprocess.DEVNULL, capture_output=True, timeout=30, check=True,
        creationflags=subprocess.CREATE_NO_WINDOW).stdout
    apps = {a["Name"]: a["AppID"] for a in json.loads(out.decode("utf-8-sig"))}
    return {name: app if "://" in app else "shell:AppsFolder\\" + app
            for name, app in sorted(apps.items(), key=lambda a: a[0].lower())}


class KEYBDINPUT(Structure):
    _fields_ = [("wVk", c_uint16), ("wScan", c_uint16), ("dwFlags", c_uint32),
                ("time", c_uint32), ("dwExtraInfo", c_size_t)]


class MOUSEINPUT(Structure):
    _fields_ = [("dx", c_int32), ("dy", c_int32), ("mouseData", c_uint32), ("dwFlags", c_uint32),
                ("time", c_uint32), ("dwExtraInfo", c_size_t)]


class _Payload(Union):
    _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT)]


class INPUT(Structure):
    _fields_ = [("type", c_uint32), ("u", _Payload)]


class WindowsKeys:
    def __init__(self) -> None:
        self._user32 = ctypes.WinDLL("user32", use_last_error=True)

    def _send(self, item: INPUT) -> None:
        if self._user32.SendInput(1, ctypes.byref(item), ctypes.sizeof(INPUT)) != 1:
            raise OSError(tr("rejected", ctypes.get_last_error()))

    def key(self, vk: int, down: bool) -> None:
        flags = (0x1 if vk in EXTENDED else 0) | (0 if down else 0x2)
        scan = self._user32.MapVirtualKeyW(vk, 0)
        self._send(INPUT(1, _Payload(ki=KEYBDINPUT(vk, scan, flags, 0, 0))))

    def special(self, name: str) -> None:
        if name == "lock":
            self._user32.LockWorkStation()
        else:
            delta = 120 if name == "wheel_up" else -120
            self._send(INPUT(0, _Payload(mi=MOUSEINPUT(0, 0, delta & 0xFFFFFFFF, 0x0800, 0, 0))))

    def mouse(self, button: str, down: bool) -> None:
        self._send(INPUT(0, _Payload(mi=MOUSEINPUT(0, 0, 0, BUTTONS[button][0 if down else 1], 0, 0))))

    def light(self, percent: int) -> None:
        import backlight  # лише коли справді потрібно: більшості клавіатур це не стосується
        backlight.turn(percent)

    def run(self, target: str) -> None:
        # Фонова програма не може вивести вікно наперед. Порожня подія миші дає на це право.
        self._send(INPUT(0, _Payload(mi=MOUSEINPUT(0, 0, 0, 0, 0, 0))))
        self._user32.AllowSetForegroundWindow(-1)
        try:
            os.startfile(target)
        except OSError as e:
            raise OSError(tr("no_run", target, e.strerror)) from e


class NoKeys:
    """Не Windows: нічого не натискаємо, вікно лише показує, що спрацювало б."""

    def key(self, vk: int, down: bool) -> None: ...
    def special(self, name: str) -> None: ...
    def mouse(self, button: str, down: bool) -> None: ...
    def light(self, percent: int) -> None: ...
    def run(self, target: str) -> None: ...


class Sender:
    """Натискає клавіші у своєму потоці, щоб паузи між ними не гальмували Bluetooth."""

    RUN_PAUSE = 2.0  # с: поворот дає багато кроків поспіль, а програму треба запустити один раз
    LIGHT_PAUSE = 0.12  # с: клавіатура пише яскравість у свою пам'ять, тож швидкі кроки збираємо в один запис

    def __init__(self, backend=None, on_error=lambda text: None) -> None:
        self.backend = backend or (WindowsKeys() if sys.platform == "win32" else NoKeys())
        self._on_error = on_error
        self._queue: queue.Queue = queue.Queue()
        self._held: list[int] = []
        self._run_at: dict[str, float] = {}
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def send(self, keys: tuple, phase: str) -> None:
        if keys and (phase != "tap" or self._queue.qsize() < 20):
            self._queue.put((keys, phase))

    def release_all(self) -> None:
        self._queue.put(((), "release"))

    def close(self) -> None:
        self.release_all()
        self._queue.put(None)
        self._thread.join(timeout=2)

    def _loop(self) -> None:
        while (item := self._queue.get()) is not None:
            try:
                self._do(*item)
            except OSError as e:
                self._on_error(str(e))

    def _do(self, keys: tuple, phase: str) -> None:
        if phase == "release":
            self._up(self._held[:])
        elif keys[0] == "run":
            if phase != "up":
                target, now = keys[1], time.monotonic()
                again = now - self._run_at.get(target, -self.RUN_PAUSE) < self.RUN_PAUSE
                self._run_at[target] = now
                if not again:
                    self.backend.run(target)
        elif keys[0] in LIGHT:
            if phase != "up":
                percent = LIGHT[keys[0]]
                waiting = self._queue.queue  # забирає звідси лише цей потік, тож перший у черзі не зміниться
                while waiting and waiting[0] and waiting[0][0] and waiting[0][0][0] in LIGHT and waiting[0][1] == "tap":
                    percent += LIGHT[self._queue.get()[0][0]]
                if percent:
                    self.backend.light(percent)
                    time.sleep(self.LIGHT_PAUSE)
        elif keys[0] in BUTTONS:
            button = keys[0]
            if phase == "up":
                self._up(keys)
            elif button not in self._held:
                self._held.append(button)
                self.backend.mouse(button, True)
                if phase == "tap":
                    self._up(keys)
        elif keys[0] in SPECIAL:
            if phase != "up":
                self.backend.special(keys[0])
        elif phase == "up":
            self._up(keys)
        else:
            for vk in keys:
                self._held.append(vk)
                self.backend.key(vk, True)
            if phase == "tap":
                # Ігри й Discord можуть не помітити миттєвого натискання; гучності пауза не потрібна.
                if not 0xAD <= keys[0] <= 0xB3:
                    time.sleep(0.03)
                self._up(keys)

    def _up(self, keys) -> None:
        for vk in reversed(keys):
            if vk in self._held:
                self._held.remove(vk)
                if vk in BUTTONS:
                    self.backend.mouse(vk, False)
                else:
                    self.backend.key(vk, False)
