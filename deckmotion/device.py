"""Acceso directo al mando de la Steam Deck por hidraw (sin root, con Steam abierto)."""
import fcntl
import glob
import os
import select
import struct
import time
from typing import NamedTuple

ACCEL_PER_G = 16384.0
GYRO_PER_DPS = 16.0
TRIGGER_MAX = 32767.0
REPORT_SECONDS = 0.004  # el mando envía un informe cada 4 ms

_CMD_SET_SETTING = 0x87
_CMD_GET_SETTING = 0x89
_REG_IMU_MODE = 0x30
_IMU_ON = 0x04 | 0x08 | 0x10  # orientación + acelerómetro + giroscopio
_REPORT_DECK_STATE = 0x09


# Posición de cada botón en los 64 bits que empiezan en el byte 8 del informe.
BUTTONS = {
    "R1": 2, "L1": 3, "Y": 4, "B": 5, "X": 6, "A": 7,
    "UP": 8, "RIGHT": 9, "LEFT": 10, "DOWN": 11, "VIEW": 12, "MENU": 14, "L5": 15,
    "R5": 16, "L4": 41, "R4": 42,
}


class Sample(NamedTuple):
    counter: int
    accel: tuple  # en g.   Ejes: x = derecha, y = borde superior, z = sale de la pantalla
    gyro: tuple   # en º/s, mismos ejes, regla de la mano derecha
    left_trigger: float = 0.0   # 0..1
    right_trigger: float = 0.0  # 0..1
    buttons: frozenset = frozenset()


def find_controller():
    for path in sorted(glob.glob("/sys/class/hidraw/hidraw*")):
        with open(path + "/device/uevent") as f:
            info = dict(line.rstrip("\n").split("=", 1) for line in f if "=" in line)
        if (info.get("HID_ID", "").upper().endswith("28DE:00001205")
                and info.get("HID_PHYS", "").endswith("/input2")):
            return "/dev/" + os.path.basename(path)
    raise RuntimeError("No encuentro el mando de la Steam Deck")


def parse_report(data):
    """Convierte un informe de 64 bytes en Sample, o None si es de otro tipo."""
    if len(data) != 64 or data[2] != _REPORT_DECK_STATE:
        return None
    counter, bits = struct.unpack_from("<IQ", data, 4)
    raw = struct.unpack_from("<6h", data, 24)
    left, right = struct.unpack_from("<2H", data, 44)
    return Sample(
        counter,
        tuple(v / ACCEL_PER_G for v in raw[:3]),
        tuple(v / GYRO_PER_DPS for v in raw[3:]),
        min(left / TRIGGER_MAX, 1.0),
        min(right / TRIGGER_MAX, 1.0),
        frozenset(name for name, bit in BUTTONS.items() if bits >> bit & 1),
    )


class DeckController:
    """Enciende el giroscopio al entrar y restaura el ajuste original al salir."""

    def __init__(self, path=None):
        self.path = path or find_controller()
        self._fd = None
        self._original_mode = 0
        self._last_enable = 0.0

    def __enter__(self):
        self._fd = os.open(self.path, os.O_RDWR | os.O_NONBLOCK)
        try:
            self._original_mode = self._read_imu_mode()
            self._enable()
        except BaseException:
            os.close(self._fd)
            raise
        return self

    def __exit__(self, *exc):
        try:
            self._write_imu_mode(self._original_mode)
        finally:
            os.close(self._fd)

    def _feature(self, number, payload=b""):
        buf = bytearray(65)
        buf[1:1 + len(payload)] = payload
        request = (3 << 30) | (len(buf) << 16) | (ord("H") << 8) | number
        fcntl.ioctl(self._fd, request, buf)
        return bytes(buf[1:])

    def _write_imu_mode(self, mode):
        self._feature(6, struct.pack("<BBBH", _CMD_SET_SETTING, 3, _REG_IMU_MODE, mode))

    def _read_imu_mode(self):
        # Steam habla con el mismo mando: si se cuela otra respuesta, se reintenta.
        for _ in range(5):
            self._feature(6, bytes([_CMD_GET_SETTING, 3, _REG_IMU_MODE]))
            time.sleep(0.02)
            reply = self._feature(7)
            if reply[0] == _CMD_GET_SETTING and reply[2] == _REG_IMU_MODE:
                return struct.unpack_from("<H", reply, 3)[0]
        return 0

    def _enable(self):
        self._write_imu_mode(self._original_mode | _IMU_ON)
        self._last_enable = time.monotonic()

    def read(self, timeout=0.5):
        """Siguiente muestra válida, o None si no llega ninguna a tiempo."""
        deadline = time.monotonic() + timeout
        while (left := deadline - time.monotonic()) > 0:
            if not select.select([self._fd], [], [], left)[0]:
                break
            sample = parse_report(os.read(self._fd, 64))
            if sample is None:
                continue
            if any(sample.accel):
                return sample
            # Todo a cero: Steam (o una suspensión) ha apagado el giroscopio.
            if time.monotonic() - self._last_enable > 0.5:
                self._enable()
        return None
