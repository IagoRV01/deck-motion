"""Conexión con BeamNG.drive a través del mod Beam-RemotePlus.

Protocolo: https://github.com/LucienLassalle/Beam-RemotePlus-Mod/blob/main/docs/PROTOCOL.md
"""
import json
import secrets
import select
import socket
import struct
import threading
import time
from collections import deque

GAME_PORT, OUR_PORT = 4446, 4447
_PREFIX = "beamremoteplus"
_DISCOVER = f"{_PREFIX}|discover".encode()
_CONTROL_SECONDS = 1 / 60
_LOST_SECONDS = 5.0       # sin noticias del juego: se vuelve a buscar
_FRESH_SECONDS = 0.25     # mandos más viejos que esto no se envían
_SEARCH_SECONDS = 0.5
_BROADCAST = ["127.0.0.1", "255.255.255.255"]


def control_packet(drive):
    """0 = todo a la izquierda, 0.5 = centro, 1 = todo a la derecha.

    La documentación del mod dice lo contrario, pero así es como gira el coche en
    el juego real (comprobado con la versión 1.0.1-0.40.4 del mod).
    """
    return struct.pack("<3f", 0.5 + drive.steering / 2, drive.throttle, drive.brake)


def ping_message(code, session):
    return f"{_PREFIX}|ping|{code}|2|Steam Deck|controller|||{session}".encode()


class GameLink(threading.Thread):
    """Busca el juego, se empareja y le manda los mandos 60 veces por segundo."""

    def __init__(self, host=None):
        super().__init__(daemon=True)
        self.fixed_host = host
        self.stopping = threading.Event()
        self.status = "searching"   # searching, pairing, driving, kicked, error
        self.error = None
        self.host = host
        self.telemetry = {}
        self._drive = None
        self._drive_time = 0.0
        self._commands = deque(maxlen=32)
        self._retry = threading.Event()
        self._session = secrets.token_hex(8)
        self._socket = None

    # Llamadas desde otros hilos ------------------------------------------------

    def set_drive(self, drive, commands):
        self._drive, self._drive_time = drive, time.monotonic()
        if self.status == "driving":
            self._commands.extend(commands)

    def retry(self):
        self._retry.set()

    # Hilo de red ---------------------------------------------------------------

    def run(self):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
                s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
                s.bind(("0.0.0.0", OUR_PORT))
                s.setblocking(False)
                self._socket = s
                while not self.stopping.is_set():
                    code = self._search()
                    if code:
                        self._play(code)
        except OSError as e:
            self.status, self.error = "error", f"Fallo de red: {e.strerror}"

    def _send(self, data, host):
        try:
            self._socket.sendto(data, (host, GAME_PORT))
        except OSError:
            pass  # wifi cortado o equipo inalcanzable: se reintenta solo

    def _receive(self, timeout):
        """Mensajes que lleguen antes de `timeout`, como (texto, ip)."""
        if not select.select([self._socket], [], [], max(0, timeout))[0]:
            return
        while True:
            try:
                data, (ip, _) = self._socket.recvfrom(65535)
            except OSError:
                return
            yield data.decode("utf-8", "replace"), ip

    def _search(self):
        self.status = "searching"
        next_search = 0.0
        while not self.stopping.is_set():
            if time.monotonic() >= next_search:
                targets = [self.fixed_host] if self.fixed_host else _BROADCAST
                for target in targets:
                    self._send(_DISCOVER, target)
                next_search = time.monotonic() + _SEARCH_SECONDS
            for text, ip in self._receive(0.1):
                parts = text.split("|")
                if parts[:2] == [_PREFIX, "hello"] and len(parts) >= 3:
                    self.host = ip
                    return parts[2]
        return None

    def _play(self, code):
        """Emparejado con un PC, hasta que se pierda, nos expulse o salgamos."""
        self.status = "pairing"
        self.telemetry = {}
        self._commands.clear()
        paired, heard = False, time.monotonic()
        next_ping = next_control = 0.0
        while not self.stopping.is_set():
            now = time.monotonic()
            if now - heard > _LOST_SECONDS:
                return
            if now >= next_ping:
                self._send(ping_message(code, self._session), self.host)
                next_ping = now + (2.0 if paired else 0.5)
            if paired and now >= next_control:
                next_control = max(next_control + _CONTROL_SECONDS, now)
                # Si el giroscopio calla no se repite lo último: el mod nota el
                # silencio y frena el coche.
                if self._drive and now - self._drive_time < _FRESH_SECONDS:
                    self._send(control_packet(self._drive), self.host)
                while self._commands:
                    self._send(f"cmd|{self._commands.popleft()}".encode(), self.host)
            wait = (next_control if paired else next_ping) - time.monotonic()
            for text, ip in self._receive(min(wait, 0.1)):
                if ip != self.host:
                    continue
                heard = time.monotonic()
                if text.startswith(f"{_PREFIX}|pong|{code}"):
                    paired, self.status = True, "driving"
                elif text.startswith("{") and self._message(text) == "kicked":
                    return self._wait_after_kick()
        if paired:
            self._send(b"cmd|leave", self.host)  # el mod frena y suelta el coche

    def _message(self, text):
        try:
            message = json.loads(text)
        except ValueError:
            return None
        kind = message.pop("type", None)
        if kind == "telemetry":
            self.telemetry = message
        return kind

    def _wait_after_kick(self):
        self.status = "kicked"
        self._retry.clear()
        while not self.stopping.is_set() and not self._retry.wait(0.2):
            pass
