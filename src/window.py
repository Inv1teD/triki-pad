"""Вікно Triki Pad: сторінка з теки ui у WebView2. Окремий процес, який запускає app.py.

Отримує від app.py рядки JSON через stdin і передає їх сторінці, а відповіді сторінки пише в stdout.
Закрили вікно: процес завершився й звільнив усю пам'ять.
"""
from __future__ import annotations

import base64
import ctypes
import io
import json
import os
import sys
import threading
import traceback
import uuid
from ctypes import wintypes
from pathlib import Path

import webview

from actions import installed_apps
from app import show_error

HERE = Path(__file__).parent
CACHE = Path(os.environ["LOCALAPPDATA"]) / "TrikiPad" / "WebView2"
HOST = "triki-pad.example"  # вигадана адреса для файлів із теки ui: в інтернет ніщо не йде
BACKGROUND = "#0c0d0f"


class Bridge:
    """Те, що сторінка викликає як pywebview.api.<назва>()."""

    def __init__(self, out) -> None:
        self._out = out
        self._lock = threading.Lock()
        self._window = None

    def send(self, message: dict) -> None:
        """Повідомлення для app.py."""
        with self._lock:
            self._out.write(json.dumps(message, ensure_ascii=False).encode() + b"\n")
            self._out.flush()

    def apps(self) -> list:
        return list(installed_apps().items())

    def icons(self, targets: list[str]) -> dict[str, str]:
        ctypes.windll.ole32.CoInitializeEx(None, 2)  # кожен виклик приходить у новому потоці
        return {target: app_icon(target) for target in targets}

    def pick_file(self) -> str:
        return (self._window.create_file_dialog(webview.FileDialog.OPEN) or [""])[0]


class BitmapInfo(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("width", wintypes.LONG), ("height", wintypes.LONG),
                ("planes", wintypes.WORD), ("bits", wintypes.WORD), ("rest", wintypes.DWORD * 7)]


def app_icon(target: str, size: int = 64) -> str:
    """Справжня іконка програми чи файлу як data-адреса. Порожньо, якщо Windows її не має."""
    from PIL import Image

    if "://" in target:  # ярлик гри Steam у меню «Пуск» записаний за її адресою
        target = "shell:AppsFolder\\" + target
    factory = ctypes.c_void_p()
    iid = uuid.UUID("bcc18b79-ba16-442f-80c4-8a59c30c463b").bytes_le  # IShellItemImageFactory
    if ctypes.windll.shell32.SHCreateItemFromParsingName(target, None, iid, ctypes.byref(factory)):
        return ""
    table = ctypes.cast(factory, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    release = ctypes.WINFUNCTYPE(ctypes.c_ulong, ctypes.c_void_p)(table[2])
    get_image = ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, wintypes.SIZE, ctypes.c_int,
                                   ctypes.POINTER(wintypes.HBITMAP))(table[3])
    bitmap = wintypes.HBITMAP()
    failed = get_image(factory, wintypes.SIZE(size, size), 0x4, ctypes.byref(bitmap))  # 0x4: лише іконка, не ескіз
    release(factory)
    if failed:
        return ""
    user32, gdi32 = ctypes.windll.user32, ctypes.windll.gdi32
    user32.GetDC.restype = wintypes.HDC
    info = BitmapInfo(ctypes.sizeof(BitmapInfo), size, -size, 1, 32)  # мінус: рядки згори вниз
    pixels = ctypes.create_string_buffer(size * size * 4)
    screen = wintypes.HDC(user32.GetDC(None))
    gdi32.GetDIBits(screen, bitmap, 0, size, pixels, ctypes.byref(info), 0)
    user32.ReleaseDC(None, screen)
    gdi32.DeleteObject(bitmap)
    image = Image.frombuffer("RGBa", (size, size), pixels.raw, "raw", "BGRa", 0, 1).convert("RGBA")
    if not image.getbbox():
        return ""
    png = io.BytesIO()
    image.save(png, "PNG")
    return "data:image/png;base64," + base64.b64encode(png.getvalue()).decode()


def paint_title_bar(handle: int) -> None:
    """Рідний заголовок Windows, але в колір сторінки."""
    dark, border, caption, text = 20, 34, 35, 36
    for attribute, value in ((dark, 1), (border, 0x211D1B), (caption, 0x0F0D0C), (text, 0x9A928D)):  # кольори BGR
        ctypes.windll.dwmapi.DwmSetWindowAttribute(
            wintypes.HWND(handle), attribute, ctypes.byref(ctypes.c_int(value)), 4)


def connect(window, bridge: Bridge) -> None:
    """Відкриває сторінку й передає їй усе, що приходить від app.py, доки той працює."""
    from Microsoft.Web.WebView2.Core import CoreWebView2HostResourceAccessKind
    from System import Action

    window.events.loaded.wait()
    form = window.native

    def on_form(work) -> None:
        form.BeginInvoke(Action(work))

    def open_page() -> None:
        core = form.browser.webview.CoreWebView2
        core.SetVirtualHostNameToFolderMapping(HOST, str(HERE / "ui"), CoreWebView2HostResourceAccessKind.Deny)
        core.Navigate(f"https://{HOST}/index.html")

    def come_forward() -> None:
        window.restore()
        form.Activate()
        ctypes.windll.user32.SetForegroundWindow(wintypes.HWND(form.Handle.ToInt64()))

    on_form(lambda: paint_title_bar(form.Handle.ToInt64()))
    on_form(open_page)
    for line in sys.stdin.buffer:
        if json.loads(line) == {"type": "show"}:
            on_form(come_forward)
        else:
            text = line.decode()
            on_form(lambda text=text: form.browser.webview.CoreWebView2.PostWebMessageAsJson(text))
    window.destroy()  # app.py завершився


def _pipe(std, handle: int, mode: str):
    """Канал до app.py. У зібраному exe без консолі Python не створює sys.stdin/stdout, хоч канали й передано."""
    if std is not None:
        return std.buffer
    import msvcrt
    return os.fdopen(msvcrt.open_osfhandle(ctypes.windll.kernel32.GetStdHandle(handle), 0), mode)


def main() -> None:
    sys.stdin = io.TextIOWrapper(_pipe(sys.stdin, -10, "rb"))
    out, sys.stdout = _pipe(sys.stdout, -11, "wb"), sys.stderr  # у stdout лише наші повідомлення
    ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("TrikiPad")
    bridge = Bridge(out)
    try:
        window = webview.create_window("Triki Pad", html=f"<body style='background:{BACKGROUND}'>", js_api=bridge,
                                       width=1180, height=820, min_size=(1000, 720), background_color=BACKGROUND)
        bridge._window = window
        window.events.closed += lambda: bridge.send({"do": "closed"})
        webview.start(connect, (window, bridge), private_mode=False, storage_path=str(CACHE), http_server=False,
                      icon=str(HERE / "icon.ico"))
    except Exception:
        show_error("Вікно Triki Pad не відкрилося", traceback.format_exc())
    os._exit(0)  # не чекати на потоки, які ще читають іконки


if __name__ == "__main__":
    main()
