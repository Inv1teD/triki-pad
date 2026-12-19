import math
import unittest
from unittest import mock

from gestures import DT, RATE, Frame
from mouse import Pointer


class Fake:
    def __init__(self):
        self.calls = []
        self.x = self.y = 0
        self.wheels = [0, 0]

    def move(self, dx, dy):
        self.x += dx
        self.y += dy

    def button(self, right, down):
        self.calls.append(("right" if right else "left", "down" if down else "up"))

    def wheel(self, delta, sideways=False):
        self.wheels[sideways] += delta


def lean(degrees, toward):
    """Прискорення кришечки, нахиленої на degrees: toward "forward" (верх літери від себе вниз) або "right" (правий край униз)."""
    s, c = math.sin(math.radians(degrees)), math.cos(math.radians(degrees))
    return (-s, 0, c) if toward == "right" else (0, -s, c) if toward == "forward" else (0, 0, 1)


class PointerTest(unittest.TestCase):
    def setUp(self):
        self.fake = Fake()
        self.p = Pointer(self.fake)
        self.addCleanup(self.p.close)

    def play(self, seconds, accel=(0, 0, 1), button=False, rate=0.0):
        for _ in range(round(seconds * RATE)):
            self.p.update(Frame((0, 0, 0), accel, button), rate)

    def flush(self):
        """Те, що потік мишки зробив би за наступні пів секунди."""
        with mock.patch("time.sleep"), mock.patch("time.monotonic", side_effect=[i * 0.01 for i in range(1, 200)]):
            self.p._fresh = 1.0
            self.p._closed = False
            for _ in range(50):
                self._tick()

    def _tick(self):
        # Один крок _loop без нескінченного циклу.
        self.p._velocity = (0.0, 0.0)  # перевіряємо лише накопичене, а не швидкість
        with self.p._lock:
            for i in (0, 1):
                part, self.p._pending[i] = self.p._pending[i], 0.0
                if i == 0:
                    self.fake.x += round(part)
                else:
                    self.fake.y += round(part)
            for i in (0, 1):
                n = int(self.p._wheel[i])
                self.p._wheel[i] -= n
                self.fake.wheels[i] += n

    def test_off_does_nothing(self):
        self.play(1, accel=lean(30, "right"), button=True)
        self.assertEqual(self.fake.calls, [])
        self.assertEqual(self.p._velocity, (0.0, 0.0))

    def test_tilt_steers_like_a_joystick(self):
        self.p.mode = "tilt"
        self.play(0.1, accel=lean(3, "right"))
        self.assertEqual(self.p._velocity, (0.0, 0.0))  # мертва зона
        self.play(0.1, accel=lean(25, "right"))
        vx, vy = self.p._velocity
        self.assertGreater(vx, 300)
        self.assertAlmostEqual(vy, 0)
        self.play(0.1, accel=lean(25, "forward"))
        vx, vy = self.p._velocity
        self.assertLess(vy, -300)  # верх від себе вниз: курсор угору
        self.play(0.1, accel=(0, 0, -1))
        self.assertEqual(self.p._velocity, (0.0, 0.0))  # перевернули

    def test_letter_turned_in_the_case(self):
        self.p.mode, self.p.mount = "tilt", 90.0  # верх літери дивиться вздовж -X датчика
        self.play(0.1, accel=lean(25, "right"))  # тобто нахил по X датчика тепер уперед-назад
        vx, vy = self.p._velocity
        self.assertAlmostEqual(vx, 0, delta=1)
        self.assertGreater(abs(vy), 300)

    def test_click_hold_and_drag(self):
        self.p.mode = "tilt"
        self.play(0.1, button=True)
        self.play(0.2)
        self.assertEqual(self.fake.calls, [("left", "down"), ("left", "up")])
        self.fake.calls.clear()
        self.play(1.3, button=True)
        self.play(0.2)
        self.assertEqual(self.fake.calls, [("right", "down"), ("right", "up")])
        self.fake.calls.clear()
        self.play(3.2, button=True)  # три секунди: це вимикач керування, а не клік
        self.play(0.2)
        self.assertEqual(self.fake.calls, [])
        self.play(0.1, button=True)
        self.play(0.5, accel=lean(30, "right"), button=True)
        self.assertEqual(self.fake.calls, [("left", "down")])
        self.play(0.1)
        self.assertEqual(self.fake.calls, [("left", "down"), ("left", "up")])

    def test_turning_scrolls_in_tilt_mode(self):
        self.p.mode = "tilt"
        self.play(15 / 90, rate=90)  # 15° праворуч
        self.flush()
        self.assertAlmostEqual(self.fake.wheels[0], -120, delta=8)
        self.play(0.05, button=True)
        self.play(15 / 90, button=True, rate=-90)
        self.play(0.1)
        self.flush()
        self.assertLess(self.fake.wheels[1], -80)  # із кнопкою вбік
        self.assertNotIn(("left", "down"), self.fake.calls)

    def test_turn_mode(self):
        self.p.mode = "turn"
        self.play(0.5, rate=60)  # 30° праворуч
        self.flush()
        self.assertAlmostEqual(self.fake.x, 150, delta=3)
        self.play(0.5, button=True, rate=-60)
        self.play(0.1)
        self.flush()
        self.assertAlmostEqual(self.fake.y, -150, delta=3)
        self.assertEqual(self.fake.calls, [])  # крутив із кнопкою: це не клік
        self.play(0.1, button=True)
        self.play(0.1)
        self.assertEqual(self.fake.calls, [("left", "down"), ("left", "up")])

    def test_release_lets_go_of_a_drag(self):
        self.p.mode = "tilt"
        self.play(0.6, accel=lean(30, "right"), button=True)
        self.p.release()
        self.assertEqual(self.fake.calls, [("left", "down"), ("left", "up")])


if __name__ == "__main__":
    unittest.main()
