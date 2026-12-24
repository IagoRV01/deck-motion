"""Prueba la conexión contra un juego de mentira, según el protocolo publicado."""
import json
import socket
import struct
import threading
import time
import unittest

from deckmotion.beamng import GAME_PORT, OUR_PORT, GameLink
from deckmotion.controls import Drive

HOST = "127.0.0.1"


class FakeGame(threading.Thread):
    def __init__(self):
        super().__init__(daemon=True)
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.socket.bind((HOST, GAME_PORT))
        self.socket.settimeout(0.02)
        self.pings, self.commands, self.controls = [], [], []
        self.paired = self.kick = self.silent = self.stopping = False

    def send(self, data):
        self.socket.sendto(data, (HOST, OUR_PORT))

    def run(self):
        while not self.stopping:
            if self.paired and not self.silent:
                self.send(json.dumps({"type": "telemetry", "speed": 10, "gear": "2"}).encode())
            if self.kick:
                self.send(b'{"type":"kicked"}')
                self.kick = self.paired = False
            try:
                data = self.socket.recv(512)
            except OSError:
                continue
            if self.silent:
                continue
            if data == b"beamremoteplus|discover":
                self.send(b"beamremoteplus|hello|12345|PC de prueba")
            elif data.startswith(b"beamremoteplus|ping|12345|2|"):
                self.pings.append(data.decode())
                self.paired = True
                self.send(b"beamremoteplus|pong|12345|2")
            elif data.startswith(b"cmd|"):
                self.commands.append(data.decode()[4:])
            elif len(data) == 12:
                self.controls.append((time.monotonic(), struct.unpack("<3f", data)))
        self.socket.close()


class LinkTest(unittest.TestCase):
    def setUp(self):
        self.game, self.link = FakeGame(), GameLink(HOST)
        self.game.start()
        self.link.start()
        self.addCleanup(self.stop)
        self.wait_for("driving")

    def stop(self):
        self.link.stopping.set()
        self.link.join(2)
        self.game.stopping = True
        self.game.join(2)

    def wait_for(self, status, seconds=8):
        limit = time.monotonic() + seconds
        while self.link.status != status:
            self.assertLess(time.monotonic(), limit, f"sigue en {self.link.status}: {self.link.error}")
            time.sleep(0.01)

    def drive(self, seconds, drive, commands=()):
        limit = time.monotonic() + seconds
        while time.monotonic() < limit:
            self.link.set_drive(drive, commands)
            commands = ()
            time.sleep(0.004)

    def test_drives_and_reads_the_car(self):
        self.drive(1, Drive(-1, 0.5, 0), ["gear_up", "handbrake|1"])
        self.assertEqual(self.game.controls[-1][1], (0, 0.5, 0))
        self.assertTrue(50 <= len(self.game.controls) <= 66, len(self.game.controls))
        self.assertEqual(self.game.commands, ["gear_up", "handbrake|1"])
        self.assertEqual(self.link.telemetry, {"speed": 10, "gear": "2"})
        self.assertRegex(self.game.pings[0], r"\|Steam Deck\|controller\|\|\|[0-9a-f]{16}$")

    def test_goes_quiet_when_the_sensor_stops(self):
        self.drive(0.3, Drive(0, 1, 0))
        stopped = time.monotonic()
        time.sleep(0.8)
        self.assertLess(self.game.controls[-1][0] - stopped, 0.3)

    def test_leaves_on_exit(self):
        self.drive(0.2, Drive(0, 1, 0))
        self.link.stopping.set()
        self.link.join(2)
        time.sleep(0.1)
        self.assertEqual(self.game.commands[-1], "leave")

    def test_kick_waits_for_retry(self):
        self.game.kick = True
        self.wait_for("kicked")
        time.sleep(0.8)
        self.assertEqual(self.link.status, "kicked")
        self.link.retry()
        self.wait_for("driving")

    def test_reconnects_after_losing_the_game(self):
        self.game.silent = True
        self.wait_for("searching")
        self.game.silent = False
        self.wait_for("driving")
        sessions = {p.rsplit("|", 1)[1] for p in self.game.pings}
        self.assertEqual(len(sessions), 1)


if __name__ == "__main__":
    unittest.main()
