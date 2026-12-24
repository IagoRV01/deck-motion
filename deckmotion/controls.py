"""Traduce la postura y los botones de la Deck a mandos de conducción."""
from typing import NamedTuple

RECENTER_BUTTON = "L5"
DEFAULT_RANGE = 75       # grados de giro para llegar al tope de dirección
MIN_RANGE, MAX_RANGE = 30, 150
_WHEEL_DEADZONE = 1.0    # grados
_TRIGGER_DEADZONE = 0.04

# Órdenes de Beam-RemotePlus. Las primeras se mandan al pulsar; las segundas
# avisan también al soltar.
PRESS = {
    "R4": "gear_up", "R1": "gear_up", "L4": "gear_down", "L1": "gear_down",
    "B": "cam_next", "X": "lights", "LEFT": "signal_left", "RIGHT": "signal_right",
    "DOWN": "hazard", "VIEW": "shifter_mode",
}
HOLD = {"R5": "handbrake", "A": "horn", "UP": "highbeam", "Y": "recover", "MENU": "starter"}


class Drive(NamedTuple):
    steering: float  # -1 = todo a la izquierda, 1 = todo a la derecha
    throttle: float
    brake: float


def steering(angle, full_range):
    if abs(angle) <= _WHEEL_DEADZONE:
        return 0.0
    # Se resta la zona muerta para que no haya un salto al salir de ella.
    past = abs(angle) - _WHEEL_DEADZONE
    value = min(1.0, past / (full_range - _WHEEL_DEADZONE))
    return value if angle > 0 else -value


def pedal(trigger):
    return max(0.0, (trigger - _TRIGGER_DEADZONE) / (1.0 - _TRIGGER_DEADZONE))


def commands(before, now):
    """Órdenes que corresponden al cambio entre dos conjuntos de botones."""
    out = [PRESS[b] for b in PRESS if b in now and b not in before]
    out += [f"{name}|{int(b in now)}" for b, name in HOLD.items() if (b in now) != (b in before)]
    return out
