import math
import random
import unittest

from deckmotion.fusion import TiltTracker

DT = 0.004


def up_vector(wheel, back):
    """'Arriba' visto desde una Deck girada `wheel`º a la derecha y reclinada `back`º."""
    w, b = math.radians(wheel), math.radians(back)
    return (-math.sin(w) * math.cos(b), math.cos(w) * math.cos(b), math.sin(b))


class FusionTest(unittest.TestCase):
    def test_static_wheel_angle_ignores_recline(self):
        for back in (0, 30, 60):
            for wheel in (-120, -45, 0, 45, 120):
                t = TiltTracker()
                t.update(up_vector(wheel, back), (0, 0, 0), DT)
                self.assertAlmostEqual(t.wheel, wheel, places=6)

    def test_gyro_alone_follows_a_right_turn(self):
        # Sin gravedad creíble (3 g) manda el giroscopio. Derecha = giro negativo en z.
        t = TiltTracker()
        t.update(up_vector(0, 40), (0, 0, 0), DT)
        for _ in range(250):
            t.update((0, 3, 0), (0, 0, -60), DT)
        self.assertAlmostEqual(t.wheel, 60, delta=0.5)

    def test_no_drift_with_noise_and_bias(self):
        rng = random.Random(1)
        t = TiltTracker()
        for _ in range(250 * 120):
            a = [c + rng.gauss(0, 0.01) for c in up_vector(20, 40)]
            t.update(a, [1.5 + rng.gauss(0, 0.5) for _ in range(3)], DT)
        self.assertAlmostEqual(t.wheel, 20, delta=0.5)

    def test_no_jump_past_180(self):
        t = TiltTracker()
        for deg in range(0, 271):
            for _ in range(5):
                t.update(up_vector(deg, 20), (0, 0, -50), DT)
        self.assertGreater(t.wheel, 200)

    def test_flat_is_flagged_and_recenter_works(self):
        t = TiltTracker()
        t.update((0, 0, 1), (0, 0, 0), DT)
        self.assertFalse(t.reliable)
        t = TiltTracker()
        t.update(up_vector(15, 40), (0, 0, 0), DT)
        t.recenter()
        self.assertAlmostEqual(t.wheel, 0)
        self.assertAlmostEqual(t.pitch, 0)


    def test_starting_flat_does_not_become_neutral(self):
        t = TiltTracker()
        t.update((0, 0, 1), (0, 0, 0), DT)
        for _ in range(2000):
            t.update(up_vector(0, 40), (0, 0, 0), DT)
        self.assertTrue(t.reliable)
        self.assertAlmostEqual(t.pitch, 0, delta=0.5)


if __name__ == "__main__":
    unittest.main()
