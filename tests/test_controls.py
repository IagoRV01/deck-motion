import struct
import unittest

from deckmotion import controls
from deckmotion.beamng import control_packet


class ControlsTest(unittest.TestCase):
    def test_steering(self):
        self.assertEqual(controls.steering(0.5, 75), 0)
        self.assertLess(controls.steering(1.1, 75), 0.01)  # sin salto
        self.assertEqual(controls.steering(75, 75), 1)
        self.assertEqual(controls.steering(-200, 75), -1)

    def test_pedals(self):
        self.assertEqual(controls.pedal(0.03), 0)
        self.assertEqual(controls.pedal(1), 1)
        self.assertAlmostEqual(controls.pedal(0.52), 0.5)

    def test_commands_fire_once(self):
        self.assertEqual(controls.commands(set(), {"R4"}), ["gear_up"])
        self.assertEqual(controls.commands({"R4"}, {"R4"}), [])
        self.assertEqual(controls.commands({"R4"}, set()), [])
        self.assertEqual(controls.commands(set(), {"R5"}), ["handbrake|1"])
        self.assertEqual(controls.commands({"R5"}, set()), ["handbrake|0"])

    def test_packet_direction(self):
        full_right = control_packet(controls.Drive(1, 0.25, 0))
        self.assertEqual(struct.unpack("<3f", full_right), (1, 0.25, 0))


if __name__ == "__main__":
    unittest.main()
