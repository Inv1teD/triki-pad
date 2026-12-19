"""Зв'язок і клавіші на підробленій кришечці та підробленому Windows."""
import ctypes
import struct
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

import actions
import app
import link
import tray
from gestures import Frame

FRAME = bytes([0x22, 1]) + struct.pack("<6h", 0, 0, 0, 0, 0, 2048)


def wait(condition, timeout=8):
    end = time.time() + timeout
    while not condition() and time.time() < end:
        time.sleep(0.01)
    return condition()


class FakeClient:
    made = []
    silent = False

    def __init__(self, device, disconnected_callback, timeout):
        self.drop = lambda: self.loop.call_soon_threadsafe(disconnected_callback, self)
        self.written = []
        FakeClient.made.append(self)

    async def __aenter__(self):
        self.loop = link.asyncio.get_running_loop()
        return self

    async def __aexit__(self, *_):
        self.closed = True

    async def start_notify(self, uuid, callback):
        self.callback = callback

    async def write_gatt_char(self, uuid, data, response):
        self.written.append((uuid, bytes(data)))
        if data == link.START and not FakeClient.silent:
            self.callback(None, bytearray(FRAME[:9]))
            self.callback(None, bytearray(FRAME[9:]))

    async def read_gatt_char(self, uuid):
        return bytearray([87])


async def found(filterfunc, timeout):
    await link.asyncio.sleep(0.01)
    ad = SimpleNamespace(local_name="Triki 123")
    other = SimpleNamespace(local_name=None)
    assert not filterfunc(SimpleNamespace(name="Headphones"), other)
    assert not filterfunc(SimpleNamespace(name=None), other)
    return SimpleNamespace(name="Triki 123") if filterfunc(SimpleNamespace(name=None), ad) else None


class LinkTest(unittest.TestCase):
    def setUp(self):
        FakeClient.made, FakeClient.silent = [], False
        for patch in (mock.patch.object(link, "BleakClient", FakeClient),
                      mock.patch.object(link.BleakScanner, "find_device_by_filter", found)):
            patch.start()
            self.addCleanup(patch.stop)
        self.frames, self.states = [], []
        self.link = link.Link(self.frames.append, lambda *s: self.states.append(s))

    def test_connect_stream_reconnect_stop(self):
        self.link.start()
        self.assertTrue(wait(lambda: ("connected", "87%") in self.states))
        self.assertTrue(self.frames[0].button)
        self.assertEqual(self.link.name, "Triki 123")
        FakeClient.made[0].drop()
        self.assertTrue(wait(lambda: self.states.count(("connected", "87%")) == 2))
        self.link.close()
        self.assertFalse(self.link._thread.is_alive())
        self.assertEqual(FakeClient.made[0].written, [(link.RX, link.START)])
        self.assertEqual(FakeClient.made[1].written, [(link.RX, link.START), (link.RX, link.STOP)])

    def test_pause_lets_go_until_resumed(self):
        self.link.start()
        self.assertTrue(wait(lambda: ("connected", "87%") in self.states))
        self.link.paused = True
        self.assertTrue(wait(lambda: self.states[-1] == ("paused", "")))
        self.assertTrue(FakeClient.made[0].closed)
        self.assertEqual(FakeClient.made[0].written[-1], (link.RX, link.STOP))
        time.sleep(0.6)
        self.assertEqual((len(FakeClient.made), self.states[-1]), (1, ("paused", "")))
        self.link.paused = False
        self.assertTrue(wait(lambda: self.states.count(("connected", "87%")) == 2))
        self.link.close()

    def test_silence_is_an_error(self):
        FakeClient.silent = True
        with mock.patch.object(link, "SILENCE", 0.3):
            self.link.start()
            self.assertTrue(wait(lambda: any(s == "error" for s, _ in self.states)))
            self.link.close()
        self.assertFalse(self.link._thread.is_alive())


class TrayTest(unittest.TestCase):
    def test_battery_stages(self):
        stages = {0: 0, 9: 0, 10: 1, 24: 1, 25: 2, 49: 2, 50: 3, 74: 3, 75: 4, 89: 4, 90: 5, 100: 5}
        self.assertEqual({b: tray.stage(b) for b in stages}, stages)

    def test_tooltip(self):
        self.assertEqual(tray.tooltip(True, 21, "x"), "Triki Pad\nКришечку підключено\nЗаряд: 21%")
        self.assertIn("невідомо", tray.tooltip(True, None, ""))
        self.assertEqual(tray.tooltip(False, None, "Шукаю"), "Triki Pad\nКришечку не підключено\nШукаю")
        self.assertLessEqual(len(tray.tooltip(False, None, "д" * 500)), 127)

    def test_icons_differ(self):
        states = [(False, None), (True, None)] + [(True, b) for b in (5, 20, 40, 60, 80, 95)]
        self.assertEqual(len({tray.draw(*s).tobytes() for s in states}), len(states))


class AppTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "new" / "config.json"
        self.window, self.tray, self.sender = mock.Mock(), mock.Mock(), mock.Mock()
        self.app = self.start()

    def start(self):
        fake_link = mock.Mock(paused=False)
        fake_link.name = "Triki 123"
        return app.App(lambda *_: fake_link, self.sender, self.path, self.make_tray, self.make_window)

    def make_tray(self, on_open, on_toggle, on_quit):
        self.open, self.tray_toggle, self.quit = on_open, on_toggle, on_quit
        return self.tray

    def make_window(self, on_message):
        self.say = on_message
        return self.window

    def work(self):
        going = True
        while not self.app.inbox.empty():
            going = self.app.handle(*self.app.inbox.get())
        return going

    def told(self, kind):
        """Останнє повідомлення цього виду, яке отримало вікно."""
        self.work()
        return [c.args[0] for c in self.window.send.call_args_list if c.args[0]["type"] == kind][-1]

    def test_toggle_from_window_and_tray(self):
        def look():
            state = self.told("state")
            return state["state"], state["name"], state["battery"], self.app.link.paused

        off, on = "Відключити кришечку", "Підключити кришечку"
        connected = ("connected", "Triki 123", 25, False)
        self.app.on_status("connected", "25%")
        self.assertEqual(look(), connected)
        self.tray.show.assert_called_with(True, 25, "Підключено", off)
        self.say({"do": "toggle"})  # видно одразу, ще до відповіді зв'язку
        self.assertEqual(look(), ("paused", "", None, True))
        self.tray.show.assert_called_with(False, None, "Відключено вручну", on)
        self.say({"do": "toggle"})  # передумав раніше, ніж зв'язок устиг відпустити кришечку
        self.assertEqual(look(), connected)
        self.tray_toggle()
        self.assertEqual(look(), ("paused", "", None, True))
        self.app.on_status("paused", "")
        self.say({"do": "toggle"})
        self.assertEqual(look(), ("searching", "", None, False))

    def test_window_changes_are_applied_and_saved(self):
        self.say({"do": "action", "gesture": "shake", "value": "Deadlock", "target": "steam://rungameid/1422450"})
        self.say({"do": "action", "gesture": "click", "value": ""})
        self.say({"do": "action", "gesture": "hold", "value": "ctrl+ь"})
        self.say({"do": "action", "gesture": "немає такого", "value": "F14"})
        self.say({"do": "set", "step": 500, "reverse": True, "mount": 90, "чуже": 1})
        settings = self.told("settings")
        self.assertEqual(settings["config"]["actions"]["shake"], "Запустити: Deadlock")
        self.assertEqual(list(settings["problems"]), ["hold"])
        self.assertEqual(self.app.keys["shake"], ("run", "steam://rungameid/1422450"))
        self.assertNotIn("click", self.app.keys)
        self.assertEqual((self.app.recognizer.step, self.app.recognizer.reverse), (90.0, True))
        again = self.start()  # після перезапуску все те саме
        self.assertEqual((again.config, again.keys), (self.app.config, self.app.keys))
        self.assertEqual(again.config["mount"], 90.0)
        self.assertNotIn("чуже", again.config)

    def test_flipped_cap_is_remembered_by_name(self):
        def sign():
            self.work()
            return self.app.config["up_sign"], self.app.recognizer.up_sign

        self.app.on_status("connected", "25%")
        self.say({"do": "flip"})
        self.say({"do": "set", "mount": 30})
        self.assertEqual(sign(), (-1, -1))
        self.app.on_status("searching", "")
        self.app.link.name = "Triki 456"  # друга кришечка: її датчик стоїть інакше
        self.app.on_status("connected", "80%")
        self.work()
        self.app.on_frame(Frame((0, 0, 0), (0, 0, 1), False))
        self.say({"do": "upright"})
        self.assertEqual(sign(), (1, 1))
        again = self.app = self.start()
        again.on_status("connected", "25%")
        self.assertEqual(sign(), (-1, -1))
        self.assertEqual(self.told("settings")["config"]["mount"], 30.0)

    def test_window_gets_everything_when_ready(self):
        self.app.on_status("connected", "25%")
        self.say({"do": "ready"})
        hello = self.told("hello")
        self.assertEqual(hello["gestures"], app.GESTURES)
        self.assertNotIn("Запустити програму…", hello["presets"])
        self.assertEqual(self.told("state")["battery"], 25)

    def test_gesture_runs_action_unless_control_is_off(self):
        def click():
            for button in (True, True, False, False):
                self.app.on_frame(Frame((0, 0, 0), (0, 0, 1), button))
            return self.told("gesture")

        self.assertEqual(click(), {"type": "gesture", "name": "click", "phase": "tap", "sent": True})
        self.sender.send.assert_called_once_with((0x7C,), "tap")
        self.say({"do": "set", "enabled": False})
        self.work()
        self.assertFalse(click()["sent"])
        self.sender.send.assert_called_once()
        self.assertEqual(self.window.frame.call_count, 8)

    def test_quit_closes_everything(self):
        self.open()
        self.quit()
        self.app.run()
        self.window.show.assert_called_once()
        for part in (self.tray, self.window, self.app.link, self.sender):
            part.close.assert_called_once()


class WindowProcessTest(unittest.TestCase):
    """Замість справжнього вікна маленький процес: повторює отримане, на "bye" закривається."""

    CHILD = """
import json, sys
for line in sys.stdin:
    if "bye" in line:
        print(json.dumps({"do": "closed"}), flush=True)
        break
    print(json.dumps({"do": "echo", "got": json.loads(line)}), flush=True)
"""

    def setUp(self):
        self.got = []
        with mock.patch.object(app.Window, "COMMAND", [sys.executable, "-X", "utf8", "-c", self.CHILD]):
            self.window = app.Window(self.got.append)
            self.window.send({"type": "ніхто не слухає"})
            self.window.show()
        self.process = self.window._process
        self.addCleanup(self.window.close)

    def test_talk_show_again_and_close(self):
        self.window.frame(Frame((1.234, 0, 0), (0, 0, 1.00049), True), 12.34)
        self.window.send({"type": "note", "text": "ї"})
        self.window.show()  # вже відкрите: лише виходить наперед
        self.assertTrue(wait(lambda: len(self.got) == 3))
        self.assertEqual([m["got"] for m in self.got],
                         [[1.23, 0, 0, 0, 0, 1.0, 1, 12.3], {"type": "note", "text": "ї"}, {"type": "show"}])
        self.assertIs(self.window._process, self.process)
        self.window.close()
        self.assertEqual(self.process.poll(), 0)

    def test_closed_by_user(self):
        self.window.send({"type": "bye"})
        self.assertTrue(wait(lambda: self.window._process is None))
        self.assertEqual(self.process.wait(5), 0)
        self.window.frame(Frame((0, 0, 0), (0, 0, 1), False), 0)  # нікому слухати, і це не помилка
        self.assertEqual(self.got, [])


class FakeUser32:
    def __init__(self):
        self.sent = []

    def MapVirtualKeyW(self, vk, kind):
        return 0x10

    def SendInput(self, count, ref, size):
        assert (count, size) == (1, ctypes.sizeof(actions.INPUT))
        i = ref._obj
        self.sent.append((i.u.ki.wVk, i.u.ki.dwFlags) if i.type == 1
                         else ("wheel", ctypes.c_int32(i.u.mi.mouseData).value, i.u.mi.dwFlags))
        return 1

    def LockWorkStation(self):
        self.sent.append("lock")


class KeysTest(unittest.TestCase):
    def run_keys(self, *steps):
        user32 = FakeUser32()
        with mock.patch.object(ctypes, "WinDLL", lambda *a, **k: user32, create=True):
            sender = actions.Sender(actions.WindowsKeys())
        for text, phase in steps:
            sender.send(actions.parse(text), phase)
        sender.close()
        return user32.sent

    def test_input_struct_matches_64_bit_windows(self):
        self.assertEqual((ctypes.sizeof(actions.INPUT), actions.INPUT.u.offset), (40, 8))

    def test_tap_and_combo(self):
        self.assertEqual(self.run_keys(("F13", "tap")), [(0x7C, 0), (0x7C, 2)])
        self.assertEqual(self.run_keys(("ctrl+m", "tap")), [(0xA2, 0), (0x4D, 0), (0x4D, 2), (0xA2, 2)])
        self.assertEqual(self.run_keys(("Гучність +", "tap")), [(0xAF, 1), (0xAF, 3)])

    def test_special(self):
        self.assertEqual(self.run_keys(("wheel_down", "tap"), ("lock", "down"), ("lock", "up")),
                         [("wheel", -120, 0x0800), "lock"])

    def test_held_key_is_released_on_close(self):
        self.assertEqual(self.run_keys(("F14", "down")), [(0x7D, 0), (0x7D, 2)])

    def test_run_targets(self):
        apps = {"Deadlock": "steam://rungameid/1422450"}
        self.assertEqual(actions.parse("Запустити: Deadlock", apps), ("run", "steam://rungameid/1422450"))
        self.assertEqual(actions.parse("https://Example.com/A"), ("run", "https://Example.com/A"))
        self.assertEqual(actions.parse('"C:\\My Games\\Game.exe"'), ("run", "C:\\My Games\\Game.exe"))
        self.assertEqual(actions.parse(actions.CHOOSE), ())
        with self.assertRaises(ValueError):
            actions.parse("Запустити: Чужа гра", apps)

    def test_many_steps_run_program_once(self):
        ran = []
        backend = SimpleNamespace(run=ran.append)
        with mock.patch.object(actions.Sender, "RUN_PAUSE", 0.2):
            sender = actions.Sender(backend)
            for _ in range(5):
                sender.send(("run", "a"), "tap")
            sender.send(("run", "b"), "down")
            sender.send(("run", "b"), "up")
            self.assertTrue(wait(lambda: len(ran) == 2))
            time.sleep(0.3)
            sender.send(("run", "a"), "tap")
            sender.close()
        self.assertEqual(ran, ["a", "b", "a"])

    def test_failed_run_is_reported(self):
        errors = []
        with mock.patch.object(ctypes, "WinDLL", lambda *a, **k: mock.Mock(SendInput=lambda *a: 1), create=True), \
                mock.patch.object(actions.os, "startfile", side_effect=OSError(2, "немає файлу"), create=True):
            sender = actions.Sender(actions.WindowsKeys(), errors.append)
            sender.send(("run", "C:\\none.exe"), "tap")
            sender.close()
        self.assertEqual(errors, ["Не вдалося запустити C:\\none.exe: немає файлу"])

    def test_unknown_key(self):
        with self.assertRaises(ValueError):
            actions.parse("ctrl+ь")


if __name__ == "__main__":
    unittest.main()
