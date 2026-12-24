import argparse
import json
import os
import pathlib
import signal
import subprocess
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import controls
from .beamng import GameLink
from .device import REPORT_SECONDS, DeckController
from .fusion import TiltTracker

PAGE = pathlib.Path(__file__).with_name("web") / "index.html"
SETTINGS = pathlib.Path(os.environ.get("XDG_CONFIG_HOME") or "~/.config").expanduser() / "deck-motion.json"


class Settings:
    def __init__(self, path=SETTINGS):
        self.path = path
        self.range = controls.DEFAULT_RANGE
        try:
            self.set_range(json.loads(path.read_text())["range"])
        except (OSError, ValueError, KeyError, TypeError):
            pass

    def set_range(self, degrees):
        self.range = min(controls.MAX_RANGE, max(controls.MIN_RANGE, int(degrees)))

    def save(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.path.write_text(json.dumps({"range": self.range}))


class Motion(threading.Thread):
    """Lee el mando en segundo plano, conduce y guarda el último estado."""

    def __init__(self, controller, settings, link):
        super().__init__(daemon=True)
        self.controller, self.settings, self.link = controller, settings, link
        self.stopping = threading.Event()
        self.recenter = threading.Event()
        self._state = {"live": False}

    @property
    def state(self):
        link = self.link
        return {**self._state, "range": self.settings.range, "link": link.status,
                "host": link.host, "linkError": link.error,
                "car": link.telemetry if link.status == "driving" else {}}

    def run(self):
        try:
            self._loop()
        except OSError as e:
            self._state = {"live": False, "error": f"Se perdió el mando: {e.strerror}"}

    def _loop(self):
        tracker, last, buttons = TiltTracker(), None, frozenset()
        while not self.stopping.is_set():
            s = self.controller.read()
            if s is None:
                self._state = {"live": False}
                last = None
                continue
            steps = 1 if last is None else (s.counter - last) & 0xFFFFFFFF
            last = s.counter
            tracker.update(s.accel, s.gyro, min(max(steps, 1), 25) * REPORT_SECONDS)
            pressed = s.buttons - buttons
            if controls.RECENTER_BUTTON in pressed or self.recenter.is_set():
                self.recenter.clear()
                tracker.recenter()
            drive = controls.Drive(controls.steering(tracker.wheel, self.settings.range),
                                   controls.pedal(s.right_trigger), controls.pedal(s.left_trigger))
            self.link.set_drive(drive, controls.commands(buttons, s.buttons))
            buttons = s.buttons
            self._state = {
                "live": True, "wheel": round(tracker.wheel, 2),
                "pitch": round(tracker.pitch, 2), "reliable": tracker.reliable,
                "steering": round(drive.steering, 3),
                "throttle": round(drive.throttle, 3), "brake": round(drive.brake, 3),
            }


def make_handler(motion, quit_program):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def _reply(self, status, body=b"", kind="text/plain"):
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _is_ours(self):
            """Otra web abierta en el navegador no debe poder mandar aquí."""
            host = f"127.0.0.1:{self.server.server_port}"
            return (self.headers.get("Host") == host
                    and self.headers.get("Origin") in (None, f"http://{host}"))

        def do_GET(self):
            if not self._is_ours():
                self._reply(403)
            elif self.path == "/":
                self._reply(200, PAGE.read_bytes(), "text/html; charset=utf-8")
            elif self.path == "/stream":
                self._stream()
            else:
                self._reply(404)

        def do_POST(self):
            if not self._is_ours():
                return self._reply(403)
            if self.path == "/recenter":
                motion.recenter.set()
            elif self.path == "/retry":
                motion.link.retry()
            elif self.path == "/quit":
                quit_program()
            elif self.path.startswith("/range/") and self.path[7:].isdigit():
                motion.settings.set_range(self.path[7:])
                motion.settings.save()
            else:
                return self._reply(404)
            self._reply(204)

        def _stream(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            try:
                while not motion.stopping.is_set():
                    self.wfile.write(f"data: {json.dumps(motion.state)}\n\n".encode())
                    time.sleep(1 / 60)
            except (BrokenPipeError, ConnectionResetError):
                pass

    return Handler


def screen_environment():
    """Entorno para abrir ventanas en la pantalla de la Deck, también desde SSH. None si no hay escritorio."""
    env = dict(os.environ)
    if env.get("WAYLAND_DISPLAY") or (env.get("DISPLAY") and not env.get("SSH_CONNECTION")):
        return env
    # Por SSH no se hereda la pantalla: se le pregunta a la sesión de escritorio.
    try:
        shown = subprocess.run(["systemctl", "--user", "show-environment"],
                               capture_output=True, text=True, timeout=5).stdout
    except (OSError, subprocess.TimeoutExpired):
        return None
    session = dict(line.split("=", 1) for line in shown.splitlines() if "=" in line)
    if not session.get("WAYLAND_DISPLAY") and not session.get("DISPLAY"):
        return None
    for name in ("DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"):
        env.pop(name, None)
        if name in session:
            env[name] = session[name]
    return env


def open_window(url, env):
    """Abre el cuadro a pantalla completa. Devuelve el proceso, o None si usa el navegador normal."""
    chrome = "com.google.Chrome"
    try:
        installed = subprocess.run(["flatpak", "info", chrome], capture_output=True).returncode == 0
    except OSError:
        installed = False
    if not installed:
        os.environ.update(env)
        threading.Thread(target=webbrowser.open, args=(url,), daemon=True).start()
        return None
    # Perfil propio: no toca ni cierra el Chrome que ya esté abierto. Sin KWallet
    # (password-store=basic): si está bloqueado, Chrome se queda en blanco esperándolo.
    profile = pathlib.Path(f"~/.var/app/{chrome}/data/deck-motion").expanduser()
    return subprocess.Popen(
        ["flatpak", "run", "--die-with-parent", chrome, f"--user-data-dir={profile}", "--kiosk",
         "--password-store=basic", "--no-first-run", "--no-default-browser-check", "--disable-pinch",
         "--overscroll-history-navigation=0", url],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        start_new_session=True, env=env)


def main():
    ap = argparse.ArgumentParser(prog="deck-motion", description="La Steam Deck como volante para BeamNG.drive")
    ap.add_argument("--host", help="IP del PC, si no lo encuentra solo")
    ap.add_argument("--port", type=int, default=8777, help="puerto local del cuadro de mandos")
    ap.add_argument("--no-open", action="store_true", help="no abrir la ventana")
    args = ap.parse_args()

    def stop(*_):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGHUP, stop)

    with DeckController() as controller:
        link = GameLink(args.host)
        motion = Motion(controller, Settings(), link)
        quit_event = threading.Event()
        try:
            server = ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(motion, quit_event.set))
        except OSError as e:
            raise SystemExit(f"No puedo usar el puerto {args.port} ({e.strerror}). ¿Ya está abierto deck-motion?")
        server.daemon_threads = True
        window = None
        try:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            motion.start()
            link.start()
            url = f"http://127.0.0.1:{args.port}"
            print(f"Cuadro de mandos en {url}  (Ctrl+C para salir)", flush=True)
            if not args.no_open:
                env = screen_environment()
                if env:
                    window = open_window(url, env)
                    opened = time.monotonic()
                else:
                    print("No hay escritorio abierto en la Deck: el volante funciona, pero sin pantalla.", flush=True)
            while not quit_event.wait(0.3):
                if window and window.poll() is not None:
                    if window.returncode == 0 and time.monotonic() - opened > 5:
                        print("Se ha cerrado la ventana: deck-motion termina.")
                        break
                    print("La ventana no ha podido abrirse: el volante sigue funcionando sin pantalla.", flush=True)
                    window = None
        except KeyboardInterrupt:
            pass
        finally:
            link.stopping.set()
            motion.stopping.set()
            if link.is_alive():
                link.join(2)
            if motion.is_alive():
                motion.join(2)
            if window and window.poll() is None:
                window.terminate()
            server.server_close()


if __name__ == "__main__":
    main()
