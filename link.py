"""Bluetooth: знайти кришечку, підключитися, отримувати дані, після обриву підключитися знову."""
from __future__ import annotations

import asyncio
import threading

from bleak import BleakClient, BleakScanner
from bleak.exc import BleakError

from gestures import FrameParser

RX = "6e400002-b5a3-f393-e0a9-e50e24dcca9e"  # сюди пишемо команди
TX = "6e400003-b5a3-f393-e0a9-e50e24dcca9e"  # звідси йде потік
BATTERY = "00002a19-0000-1000-8000-00805f9b34fb"
START = bytes.fromhex("201000D007340003")  # ±16 g, ±2000 °/с, 52 кадри за секунду
STOP = bytes.fromhex("20000000000000")
SILENCE = 5.0  # с без даних: вважаємо, що зв'язок завис


class Link:
    """on_frame(Frame) та on_status(стан, подробиці) викликаються з потоку Bluetooth."""

    def __init__(self, on_frame, on_status) -> None:
        self._on_frame = on_frame
        self._on_status = on_status
        self.paused = False  # True: відпустити кришечку й не шукати, доки знову не стане False
        self.name = ""  # ім'я кришечки останнього підключення
        self._loop = asyncio.new_event_loop()
        self._stop = asyncio.Event()
        self._thread = threading.Thread(target=self._main, daemon=True)

    def start(self) -> None:
        self._thread.start()

    def close(self) -> None:
        if self._thread.is_alive():
            self._loop.call_soon_threadsafe(self._stop.set)
            self._thread.join(timeout=5)

    def _main(self) -> None:
        asyncio.set_event_loop(self._loop)
        self._loop.run_until_complete(self._run())

    async def _run(self) -> None:
        while not self._stop.is_set():
            if self.paused:
                self._on_status("paused", "")
                while self.paused and not self._stop.is_set():
                    await self._sleep(0.25)
                continue
            try:
                self._on_status("searching", "")
                device = await BleakScanner.find_device_by_filter(
                    lambda d, ad: (ad.local_name or d.name or "").lower().startswith("triki"), timeout=5)
                if device and not (self._stop.is_set() or self.paused):
                    self._on_status("connecting", "")
                    await self._session(device)
            except (BleakError, OSError, asyncio.TimeoutError) as e:
                self._on_status("error", str(e) or type(e).__name__)
                await self._sleep(3)

    async def _sleep(self, seconds: float) -> None:
        try:
            await asyncio.wait_for(self._stop.wait(), seconds)
        except asyncio.TimeoutError:
            pass

    async def _session(self, device) -> None:
        self.name = device.name or ""
        gone = asyncio.Event()
        last = self._loop.time()
        parser = FrameParser()

        def on_data(_, data: bytearray) -> None:
            nonlocal last
            last = self._loop.time()
            for frame in parser.feed(data):
                self._on_frame(frame)

        async with BleakClient(device, disconnected_callback=lambda _: gone.set(), timeout=15) as client:
            await client.start_notify(TX, on_data)
            await client.write_gatt_char(RX, START, response=False)
            next_battery = 0.0
            while not (gone.is_set() or self._stop.is_set() or self.paused):
                now = self._loop.time()
                if now - last > SILENCE:
                    raise BleakError("Кришечка мовчить, підключаюся знову")
                if now >= next_battery:
                    next_battery = now + 60
                    self._on_status("connected", await self._battery(client))
                await self._sleep(0.25)
            if not gone.is_set():
                await client.write_gatt_char(RX, STOP, response=False)

    @staticmethod
    async def _battery(client) -> str:
        try:
            return f"{(await client.read_gatt_char(BATTERY))[0]}%"
        except (BleakError, OSError, IndexError):
            return ""
