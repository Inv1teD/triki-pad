"""Іконка біля годинника: кришечка, заповнена за зарядом, підказка й меню."""
from __future__ import annotations

import math

import pystray
from PIL import Image, ImageDraw

from lang import tr

LEVELS = (10, 25, 50, 75, 90)  # межі стадій заряду, %
LIGHT, GREY, DARK = "#f2f2f2", "#8a8a8a", "#2b2b2b"  # без кольорів, щоб не відволікала
SIZE = 32     # Windows сама зменшує до розміру панелі завдань
DETAIL = 8    # малюємо більшим і зменшуємо, щоб краї були гладкі


def stage(battery: int) -> int:
    """0 (менше 10%) ... 5 (90% і більше)."""
    return sum(battery >= limit for limit in LEVELS)


def draw(connected: bool, battery: int | None) -> Image.Image:
    big = SIZE * DETAIL
    middle = big / 2

    def cap(radius: float, teeth: float) -> list[tuple[float, float]]:
        # Край кришечки хвилястий: 12 зубців.
        return [(middle + (radius + teeth * math.cos(12 * a)) * math.sin(a),
                 middle - (radius + teeth * math.cos(12 * a)) * math.cos(a))
                for a in (math.tau * i / 360 for i in range(360))]

    image = Image.new("RGBA", (big, big))
    pen = ImageDraw.Draw(image)
    pen.polygon(cap(big * 0.47, big * 0.03), fill=DARK)  # темний обідок: видно й на світлій панелі завдань
    pen.polygon(cap(big * 0.44, big * 0.035), fill=LIGHT if connected else GREY)
    inner = cap(big * 0.34, big * 0.02)
    pen.polygon(inner, fill=DARK)
    if connected and battery is not None:
        top, bottom = min(y for _, y in inner), max(y for _, y in inner)
        level = bottom - (bottom - top) * (stage(battery) + 1) / (len(LEVELS) + 1)
        mask = Image.new("L", (big, big))
        ImageDraw.Draw(mask).polygon(inner, fill=255)
        mask.paste(0, (0, 0, big, round(level)))
        image.paste(LIGHT, (0, 0), mask)
    elif not connected:
        pen.line((big * 0.3, big * 0.7, big * 0.7, big * 0.3), fill=GREY, width=round(big * 0.09))
    return image.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def tooltip(connected: bool, battery: int | None, details: str, profile: str = "") -> str:
    if connected:
        lines = [tr("tip_on"), tr("charge", tr("unknown") if battery is None else f"{battery}%")]
    else:
        lines = [tr("tip_off"), details]
    return "\n".join(["Triki Pad", *([tr("tip_profile", profile)] if profile else []), *lines])[:127]  # більше Windows не показує


class Tray:
    """on_open, on_toggle (відключити чи підключити) та on_quit викликаються з потоку іконки."""

    def __init__(self, on_open, on_toggle, on_quit) -> None:
        self._shown = (False, None, "")
        self._toggle = ""  # напис дає вікно, щоб він збігався з кнопкою
        self._icon = pystray.Icon("TrikiPad", draw(False, None), tooltip(*self._shown), pystray.Menu(
            pystray.MenuItem(lambda _: tr("open"), lambda: on_open(), default=True),
            pystray.MenuItem(lambda _: self._toggle, lambda: on_toggle()),
            pystray.MenuItem(lambda _: tr("quit"), lambda: on_quit())))
        self._icon.run_detached()

    def show(self, connected: bool, battery: int | None, details: str, toggle: str, profile: str = "") -> None:
        new = (connected, battery, details, profile)
        if new != self._shown or toggle != self._toggle:
            if new[:2] != self._shown[:2]:
                self._icon.icon = draw(connected, battery)
            self._icon.title = tooltip(*new)
            self._shown = new
        if toggle != self._toggle:
            self._toggle = toggle
            self._icon.update_menu()

    def close(self) -> None:
        self._icon.stop()
