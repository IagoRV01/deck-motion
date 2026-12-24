"""Combina acelerómetro y giroscopio para saber cómo está inclinada la Deck.

Se sigue el vector "arriba" visto desde la consola: el giroscopio lo mueve al
instante y el acelerómetro lo corrige poco a poco, de modo que no hay deriva.
"""
import math

_CORRECTION_SECONDS = 0.5   # cuánto tarda el acelerómetro en imponer su valor
_STILL_DPS = 3.0            # por debajo de esto se considera quieta
_STILL_SECONDS = 1.0
_DEFAULT_RECLINE = 40.0     # postura neutra hasta que el usuario centre
_MIN_UPRIGHT = 0.25         # más tumbada que esto, el ángulo de volante no es fiable


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def _normalized(v):
    n = math.sqrt(sum(c * c for c in v))
    return tuple(c / n for c in v)


def _wrap(deg):
    return (deg + 180.0) % 360.0 - 180.0


class TiltTracker:
    def __init__(self):
        self.up = None
        self.bias = (0.0, 0.0, 0.0)
        self._still_for = 0.0
        self._wheel = 0.0          # continuo: no salta al pasar de 180º
        self._wheel_zero = 0.0
        self._pitch_zero = _DEFAULT_RECLINE

    def update(self, accel, gyro, dt):
        magnitude = math.sqrt(sum(c * c for c in accel))
        if self.up is None:
            if magnitude < 0.5:
                return
            self.up = _normalized(accel)
            self._wheel = self._raw_wheel()
            return

        self._learn_bias(gyro, magnitude, dt)
        w = [math.radians(g - b) for g, b in zip(gyro, self.bias)]
        turn = _cross(self.up, w)  # d(up)/dt = -w x up
        # Solo se cree al acelerómetro si mide algo parecido a la gravedad.
        trust = max(0.0, 1.0 - abs(magnitude - 1.0) / 0.2)
        k = trust * min(1.0, dt / _CORRECTION_SECONDS)
        target = _normalized(accel) if magnitude > 0 else self.up
        self.up = _normalized([u + t * dt + k * (a - u)
                               for u, t, a in zip(self.up, turn, target)])
        if self.reliable:
            self._wheel += _wrap(self._raw_wheel() - self._wheel)

    def _learn_bias(self, gyro, magnitude, dt):
        """Aprende el error de reposo del giroscopio cuando la Deck está quieta."""
        still = (abs(magnitude - 1.0) < 0.05
                 and all(abs(g - b) < _STILL_DPS for g, b in zip(gyro, self.bias)))
        self._still_for = self._still_for + dt if still else 0.0
        if self._still_for > _STILL_SECONDS:
            k = min(1.0, dt / 2.0)
            self.bias = tuple(b + k * (g - b) for g, b in zip(gyro, self.bias))

    def _raw_wheel(self):
        return math.degrees(math.atan2(-self.up[0], self.up[1]))

    def _raw_pitch(self):
        return math.degrees(math.atan2(self.up[2], math.hypot(self.up[0], self.up[1])))

    @property
    def reliable(self):
        return self.up is not None and math.hypot(self.up[0], self.up[1]) > _MIN_UPRIGHT

    @property
    def wheel(self):
        """Giro como volante en grados; positivo = a la derecha."""
        return self._wheel - self._wheel_zero

    @property
    def pitch(self):
        """Inclinación hacia atrás respecto a la postura neutra, en grados."""
        return 0.0 if self.up is None else self._raw_pitch() - self._pitch_zero

    def recenter(self):
        """La postura actual pasa a ser el centro."""
        if self.up is not None:
            self._wheel = self._wheel_zero = self._raw_wheel()
            self._pitch_zero = self._raw_pitch()
