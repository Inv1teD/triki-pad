import struct
import unittest

from gestures import DT, RATE, Frame, FrameParser, Recognizer


def raw(gyro=(0, 0, 0), accel=(0, 0, 2048), button=False):
    return bytes([0x22, int(button)]) + struct.pack("<6h", *gyro, *accel)


class Sim:
    """Програє рухи кришечки кадр за кадром."""

    def __init__(self, *mapped, **settings):
        self.r = Recognizer()
        for k, v in settings.items():
            setattr(self.r, k, v)
        self.mapped = set(mapped)
        self.events = []
        self.play(0.5)

    def play(self, seconds, gz=0.0, z=1.0, button=False, gyro=None, accel=None):
        f = Frame(gyro or (0, 0, gz), accel or (0, 0, z), button)
        for _ in range(round(seconds * RATE)):
            self.events += self.r.update(f, self.mapped)
        return self

    def names(self):
        return [n for n, _ in self.events]


class ParserTest(unittest.TestCase):
    def test_split_at_any_byte(self):
        data = bytes([0x21, 0, 0, 0, 0]) + raw((100, 0, -100), button=True) + b"\x89\x01" + raw()
        for cut in range(len(data) + 1):
            p = FrameParser()
            frames = p.feed(data[:cut]) + p.feed(data[cut:])
            self.assertEqual([f.button for f in frames], [True, False], cut)
        self.assertAlmostEqual(frames[0].gyro[0], 7.0)
        self.assertEqual(frames[0].accel, (0, 0, 1))


class ButtonTest(unittest.TestCase):
    def test_click_is_instant_when_double_not_mapped(self):
        s = Sim("click").play(0.1, button=True).play(0.02)
        self.assertEqual(s.names(), ["click"])

    def test_slow_press_is_still_a_click(self):
        self.assertEqual(Sim("click").play(1.5, button=True).play(0.1).names(), ["click"])

    def test_series(self):
        for n, name in ((1, "click"), (2, "click2"), (3, "click3")):
            s = Sim("click", "click2", "click3")
            for _ in range(n):
                s.play(0.1, button=True).play(0.1)
            self.assertEqual(s.play(1).names(), [name])

    def test_hold_fires_on_release(self):
        s = Sim("click", "hold").play(1.5, button=True)
        self.assertEqual(s.names(), [])
        self.assertEqual(s.play(0.1).names(), ["hold"])

    def test_three_seconds_toggle_control(self):
        s = Sim("click", "hold").play(3.2, button=True)
        self.assertEqual(s.names(), ["control"])
        self.assertEqual(s.play(1).names(), ["control"])  # відпустив: ні кліку, ні утримання
        s = Sim("button_held").play(5, button=True).play(1)  # тримає, поки говорить
        self.assertNotIn("control", s.names())

    def test_hold_replaces_click(self):
        self.assertEqual(Sim("click", "hold").play(1.5, button=True).play(1).names(), ["hold"])

    def test_push_to_talk(self):
        s = Sim("button_held", "click").play(1, button=True).play(1)
        self.assertEqual(s.events, [("button_held", "down"), ("button_held", "up")])


class MotionTest(unittest.TestCase):
    def test_rotation_steps_and_direction(self):
        self.assertEqual(Sim("rot_right").play(1, gz=-92).names(), ["rot_right"] * 6)
        self.assertEqual(Sim("rot_left").play(1, gz=92).names(), ["rot_left"] * 6)
        self.assertEqual(Sim(reverse=True).play(1, gz=92).names(), ["rot_right"] * 6)

    def test_direction_is_same_seen_from_above_when_face_down(self):
        s = Sim().play(1, z=-1)
        s.events.clear()
        self.assertEqual(set(s.play(1, z=-1, gz=92).names()), {"rot_right"})

    def test_drift_and_tiny_moves_do_nothing(self):
        self.assertEqual(Sim().play(60, gz=3).names(), [])
        s = Sim()
        for _ in range(20):
            s.play(0.1, gz=90).play(0.5)
        self.assertEqual(s.names(), [])

    def test_rotation_with_button_is_not_a_click(self):
        s = Sim("click", "rot_right_held").play(0.3, gz=-100, button=True).play(1)
        self.assertEqual(set(s.names()), {"rot_right_held"})

    def test_flip_there_and_back(self):
        s = Sim()
        for z in (-1, 1):
            s.play(0.3, gyro=(600, 0, 50), accel=(0, 1, 0)).play(1, z=z)
        self.assertEqual(s.names(), ["flip_down", "flip_up"])

    def test_calibrated_upside_down(self):
        s = Sim()
        s.r.up_sign = -1
        s.r.reset()
        self.assertEqual(s.play(1, z=-1).names(), [])
        self.assertEqual(s.play(1, z=1).names(), ["flip_down"])

    def test_shake_once_and_no_rotation(self):
        s = Sim()
        for _ in range(5):
            s.play(0.08, accel=(2.5, 0, 1), gz=300).play(0.08, accel=(0.3, 0, 1), gz=40)
        self.assertEqual(s.names(), ["shake"])

    def test_real_shake(self):
        # |a| у g, записано зі справжньої кришечки: між ривками прискорення не повертається до 1 g.
        recorded = [2.3, 3.5, 3.8, 2.8, 3.9, 7.4, 11.0, 7.0, 2.6, 2.1, 2.9, 4.4, 5.2, 4.8, 3.2, 2.6, 5.3, 11.6,
                    10.2, 5.0, 4.4, 5.9, 8.3, 7.6, 4.6, 3.1, 3.7, 6.9, 12.9, 10.1, 4.6, 3.6, 4.3, 6.9, 7.8, 5.7,
                    3.2, 2.8, 4.9, 10.0, 11.3, 6.2, 4.1, 4.1, 6.3, 7.2, 4.9, 2.9, 2.0, 2.1, 3.2, 5.4, 8.2, 8.1,
                    4.4, 2.3]
        s = Sim()
        for _ in range(2):
            for a in recorded:
                s.play(DT, accel=(0, 0, a))
            s.play(1.5)
        self.assertEqual(s.names(), ["shake", "shake"])

    def test_single_bump_is_not_a_shake(self):
        self.assertNotIn("shake", Sim().play(0.05, accel=(0, 0, 4)).play(1).names())


if __name__ == "__main__":
    unittest.main()


class TapTest(unittest.TestCase):
    KNOCK = (0.35, 0.2, 1.55)  # корпус смикнувся від удару пальцем

    def knock(self, s, button=False):
        return s.play(DT, accel=self.KNOCK, button=button).play(DT, accel=(0.1, 0, 0.8), button=button)

    def test_tap(self):
        s = self.knock(Sim("tap")).play(0.5)
        self.assertEqual(s.names(), ["tap"])

    def test_double_tap(self):
        s = Sim("tap", "tap2")
        self.knock(s).play(0.2)
        self.knock(s).play(0.6)
        self.assertEqual(s.names(), ["tap2"])

    def test_one_tap_waits_for_second_only_when_it_matters(self):
        s = self.knock(Sim("tap", "tap2")).play(0.2)
        self.assertEqual(s.names(), [])
        self.assertEqual(s.play(0.4).names(), ["tap"])

    def test_button_press_is_not_a_tap(self):
        s = Sim("tap", "click")
        self.knock(s, button=True).play(0.1, button=True).play(0.5)
        self.assertEqual(s.names(), ["click"])

    def test_moving_or_shaking_is_not_a_tap(self):
        s = Sim("tap", "shake")
        for i in range(30):
            s.play(DT, accel=(1.8 if i % 3 == 0 else -0.4, 0, 1))
        s.play(1)
        self.assertEqual(s.names(), ["shake"])
        s = Sim("tap")
        for i in range(20):  # взяли в руку й несуть
            s.play(DT, accel=(0.05 * i, 0.2, 1 + 0.03 * i), gyro=(80, 20, 0))
        self.assertEqual(s.play(1).names(), [])

    def test_soft_tap_and_side_tap(self):
        s = Sim("tap").play(DT, accel=(0.12, 0.05, 1.17)).play(0.5)  # легкий стук згори
        self.assertEqual(s.names(), ["tap"])
        s = Sim("tap").play(DT, gyro=(150, -40, 30), accel=(0.03, 0, 1.02)).play(DT, gyro=(-60, 10, 0)).play(0.5)  # збоку
        self.assertEqual(s.names(), ["tap"])

    def test_desk_vibration_is_not_a_tap(self):
        s = Sim("tap")
        for i in range(100):  # хтось друкує поруч
            s.play(DT, accel=(0.02 * (i % 3 - 1), 0, 1 + 0.04 * (i % 2)), gyro=(3 * (i % 2), 0, 0))
        self.assertEqual(s.play(0.5).names(), [])

    def test_rate_follows_turning(self):
        s = Sim().play(0.2, gz=-90)
        self.assertAlmostEqual(s.r.rate, 90)
        self.assertEqual(s.play(0.1, gz=5).r.rate, 0)
