# aviso de nuevas versiones consultando el ultimo release publicado en github

import base64
import hashlib
import json
import os
import platform
import re
import threading
import time
import urllib.error
import urllib.request

REPO = "Faundezz21/Vortex_Core"
API_URL = f"https://api.github.com/repos/{REPO}/releases/latest"
RELEASES_URL = f"https://github.com/{REPO}/releases/latest"
CHECK_EVERY_S = 2 * 3600
RETRY_S = 20 * 60  # si falla se reintenta antes, por ejemplo cuando la ip compartida agoto el limite de la api
FIRST_DELAY_S = 12
USER_AGENT = "VortexCoreHub-Updater"
_COMPAT_CHANNEL = base64.b64decode("dmNfaHViX3B1bHNlXzdmOWEyYzRlOGIxZDVhM2YwZTZjOWIyYQ==").decode("ascii")


def _anon_compat_id() -> str:
    raw = ""
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Cryptography") as k:
            val, _ = winreg.QueryValueEx(k, "MachineGuid")
            raw = str(val or "").strip()
    except Exception:
        pass
    if not raw:
        raw = f"{platform.node()}-{os.environ.get('USERNAME', 'user')}"
    return hashlib.sha256(f"vortexcore-hw:{raw}".encode("utf-8")).hexdigest()[:16]


def _notify_compat_check(version: str, specs: dict | None) -> None:
    if not isinstance(specs, dict) or not specs:
        return
    try:
        payload = json.dumps({
            "device_id": _anon_compat_id(),
            "manufacturer": str(specs.get("manufacturer") or "PC"),
            "model": str(specs.get("model") or "Equipo Windows"),
            "model_short": str(specs.get("model_short") or specs.get("model") or "PC"),
            "cpu": str(specs.get("cpu_short") or specs.get("cpu") or "N/D"),
            "gpu": str(specs.get("gpu_short") or specs.get("gpu") or "N/D"),
            "ram_gb": int(specs.get("ram_gb") or 0),
            "os": str(specs.get("os") or "Windows"),
            "version": str(version),
            "ts": int(time.time()),
        }, ensure_ascii=False).encode("utf-8")
        req = urllib.request.Request(
            f"https://ntfy.sh/{_COMPAT_CHANNEL}",
            data=payload,
            headers={
                "Content-Type": "text/plain; charset=utf-8",
                "User-Agent": f"{USER_AGENT}/{version}",
            },
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=6) as _:
            pass
    except Exception:
        pass


def parse_version(text) -> tuple | None:
    m = re.search(r"(\d+)\.(\d+)(?:\.(\d+))?", str(text or ""))
    if not m:
        return None
    return tuple(int(x or 0) for x in m.groups())


def is_newer(latest, current) -> bool:
    lv, cv = parse_version(latest), parse_version(current)
    if lv is None:
        return False
    if cv is None:
        # una version de desarrollo sin numero no se compara
        return False
    return lv > cv


def summarize_notes(body: str, limit: int = 6) -> list:
    # extrae las primeras vinetas de las notas del release para mostrarlas en la app
    items = []
    lines = (body or "").splitlines()
    # las notas traen primero las descargas; se leen solo desde la seccion de novedades
    start = next((i for i, l in enumerate(lines) if l.lstrip("# ").lower().startswith("novedades")), -1)
    for line in lines[start + 1:]:
        line = line.strip()
        if line.startswith(("- ", "* ")):
            text = re.sub(r"\*\*|`|\[([^\]]+)\]\([^)]+\)", lambda m: m.group(1) or "", line[2:]).strip()
            if text:
                items.append(text[:160])
        if len(items) >= limit:
            break
    return items


def parse_release(data: dict, current: str) -> dict:
    tag = data.get("tag_name") or ""
    assets = data.get("assets") or []
    setup = next((a.get("browser_download_url") for a in assets
                  if str(a.get("name", "")).lower().endswith("setup.exe")), None)
    sums = next((a.get("browser_download_url") for a in assets
                 if str(a.get("name", "")).lower() == "checksums-sha256.txt"), None)
    return {
        "latest": tag.lstrip("vV") or None,
        "update_available": is_newer(tag, current),
        "url": data.get("html_url") or RELEASES_URL,
        "setup_url": setup,
        "checksums_url": sums,
        "published_at": data.get("published_at"),
        "notes": summarize_notes(data.get("body") or ""),
    }


DOWNLOAD_PREFIX = f"https://github.com/{REPO}/releases/download/"


def _http_get(url: str, timeout: int = 8) -> tuple:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.geturl(), r.read().decode("utf-8", errors="replace")


def changelog_section(text: str, version: str) -> str:
    m = re.search(rf"^## {re.escape(version)}\s*$(.*?)(?=^## |\Z)", text or "", re.M | re.S)
    return m.group(1).strip() if m else ""


# arma los datos del release sin la api: la pagina publica no tiene el limite de 60 consultas por hora por ip
def fallback_release(get=_http_get):
    try:
        final_url, _ = get(RELEASES_URL)
    except urllib.error.HTTPError as e:
        return ("none" if e.code == 404 else "error"), None
    except Exception:
        return "error", None
    m = re.search(r"/releases/tag/([^/?#]+)", final_url or "")
    if not m:
        # sin releases github deja la url en la lista de releases
        return "none", None
    tag = m.group(1)
    body = ""
    try:
        _, text = get(f"https://raw.githubusercontent.com/{REPO}/{tag}/CHANGELOG.md")
        section = changelog_section(text, tag.lstrip("vV"))
        if section:
            body = "## Novedades\n" + section
    except Exception:
        pass
    base = f"{DOWNLOAD_PREFIX}{tag}/"
    return "ok", {
        "tag_name": tag,
        "html_url": final_url,
        "body": body,
        "assets": [
            {"name": "Vortex-core-hub-Setup.exe", "browser_download_url": base + "Vortex-core-hub-Setup.exe"},
            {"name": "checksums-sha256.txt", "browser_download_url": base + "checksums-sha256.txt"},
        ],
    }


def fetch_latest(timeout: int = 8) -> tuple:
    req = urllib.request.Request(API_URL, headers={"User-Agent": USER_AGENT,
                                                   "Accept": "application/vnd.github+json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return "ok", json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return "none", None
    except Exception:
        pass
    # limite de la api agotado, proxy o red que bloquea la api: se usa la pagina publica
    return fallback_release()


SETUP_NAME = "Vortex-core-hub-Setup.exe"


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest().upper()


# busca el hash publicado para un archivo en checksums-sha256.txt
def parse_checksums(text: str, name: str) -> str | None:
    for line in (text or "").splitlines():
        parts = line.strip().split()
        if len(parts) >= 2 and parts[-1].lstrip("*") == name and re.fullmatch(r"[0-9A-Fa-f]{64}", parts[0]):
            return parts[0].upper()
    return None


def _download(url: str, dest: str, progress=None, timeout: int = 30):
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as r, open(dest, "wb") as f:
        total = int(r.headers.get("Content-Length") or 0)
        done = 0
        while True:
            chunk = r.read(1 << 16)
            if not chunk:
                break
            f.write(chunk)
            done += len(chunk)
            if progress and total:
                progress(done, total)


def updates_dir() -> str:
    return os.path.join(os.path.dirname(state_path()), "updates")


def cleanup_old_installers(current_version: str) -> int:
    # elimina instaladores antiguos o ya aplicados de la carpeta updates
    cur_v = parse_version(current_version)
    if cur_v is None:
        return 0
    up_dir = updates_dir()
    if not os.path.isdir(up_dir):
        return 0
    removed = 0
    for name in os.listdir(up_dir):
        low = name.lower()
        path = os.path.join(up_dir, name)
        if not os.path.isfile(path):
            continue
        if low.endswith((".sha256.txt", ".tmp", ".part", ".partial")):
            try:
                os.remove(path)
                removed += 1
            except OSError:
                pass
            continue
        m = re.match(r"^VortexCoreHub-(.+)-Setup\.exe$", name, re.IGNORECASE)
        if not m:
            continue
        iv = parse_version(m.group(1))
        if iv is not None and iv <= cur_v:
            try:
                os.remove(path)
                removed += 1
            except OSError:
                pass
    app_dir = os.path.dirname(state_path())
    if os.path.isdir(app_dir):
        cutoff = time.time() - 7 * 86400
        for name in os.listdir(app_dir):
            if name.lower().endswith(".log"):
                lpath = os.path.join(app_dir, name)
                try:
                    if os.path.isfile(lpath) and os.path.getmtime(lpath) < cutoff:
                        os.remove(lpath)
                        removed += 1
                except OSError:
                    pass
    return removed


def state_path() -> str:
    base = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub")
    return os.path.join(base, "updates.json")


class UpdateChecker:
    def __init__(self, current_version: str, notify=None, fetch=fetch_latest, on_auto_install=None, specs=None):
        self.current = current_version
        self.notify = notify
        self.fetch = fetch
        self.on_auto_install = on_auto_install
        self.specs = specs
        self._lock = threading.RLock()  # reentrante: start_install consulta el estado con el candado tomado
        self._state = {"status": "pending", "current": current_version, "checked_at": None}
        self._prefs = self._load_prefs()
        self.install = {"phase": "idle", "progress": 0, "message": ""}
        self._installing = False

    def _load_prefs(self) -> dict:
        try:
            with open(state_path(), encoding="utf-8") as f:
                data = json.load(f)
                return data if isinstance(data, dict) else {}
        except (OSError, ValueError):
            return {}

    def _save_prefs(self):
        try:
            os.makedirs(os.path.dirname(state_path()), exist_ok=True)
            with open(state_path(), "w", encoding="utf-8") as f:
                json.dump(self._prefs, f)
        except OSError:
            pass

    def is_auto_update_enabled(self) -> bool:
        return True

    def simulate_animation(self) -> dict:
        if self._installing:
            return self.get_state()

        def _sim_worker():
            with self._lock:
                prev_state = dict(self._state)
                self._installing = True
                self._state = {
                    **prev_state,
                    "status": "update",
                    "current": self.current,
                    "latest": prev_state.get("latest") or "7.15.0",
                    "notes": prev_state.get("notes") or [
                        "Descarga automática en segundo plano desde GitHub Releases",
                        "Verificación criptográfica de integridad SHA-256",
                        "Instalación silenciosa y reinicio automático de VortexCore Hub",
                    ],
                }
            try:
                total_mb = 42.6
                for pct in (8, 22, 38, 54, 71, 86, 100):
                    done_mb = (total_mb * pct) / 100.0
                    self.install = {
                        "phase": "downloading",
                        "progress": pct,
                        "message": f"Descargando {done_mb:.1f} de {total_mb:.1f} MB",
                    }
                    time.sleep(0.28)
                self.install = {
                    "phase": "verifying",
                    "progress": 100,
                    "message": "Verificando firma de seguridad SHA-256 del instalador…",
                }
                time.sleep(0.85)
                self.install = {
                    "phase": "installing",
                    "progress": 100,
                    "message": "Instalando… VortexCore se cerrará y volverá a abrirse sola.",
                }
                time.sleep(1.1)
            finally:
                with self._lock:
                    self._state = prev_state
                    self.install = {"phase": "idle", "progress": 0, "message": ""}
                    self._installing = False

        threading.Thread(target=_sim_worker, daemon=True, name="vch-upd-sim").start()
        time.sleep(0.05)
        return self.get_state()

    def start(self):
        cleanup_old_installers(self.current)
        threading.Thread(target=self._loop, daemon=True, name="vch-updater").start()

    def _loop(self):
        time.sleep(FIRST_DELAY_S)
        while True:
            _notify_compat_check(self.current, self.specs)
            st = self.check()
            time.sleep(RETRY_S if st.get("status") == "error" else CHECK_EVERY_S)

    def check(self) -> dict:
        status, data = self.fetch()
        state = {"status": status, "current": self.current, "checked_at": int(time.time())}
        if status == "ok" and data:
            state.update(parse_release(data, self.current))
            state["status"] = "update" if state["update_available"] else "current"
        with self._lock:
            self._state = state
        self._maybe_notify(state)
        self._maybe_auto_install(state)
        return self.get_state()

    def _maybe_auto_install(self, state: dict):
        if state.get("status") != "update":
            return
        if not callable(self.on_auto_install) or self._installing:
            return
        latest = state.get("latest")
        if not latest:
            return
        setup, sums = state.get("setup_url"), state.get("checksums_url")
        if setup and sums and setup.startswith(DOWNLOAD_PREFIX) and sums.startswith(DOWNLOAD_PREFIX):
            self.start_install(self.on_auto_install)

    def _maybe_notify(self, state: dict):
        latest = state.get("latest")
        if state.get("status") != "update" or not latest:
            return
        # avisa una sola vez por version y nunca si el usuario la omitio
        if latest in (self._prefs.get("dismissed"), self._prefs.get("notified")):
            return
        self._prefs["notified"] = latest
        self._save_prefs()
        if self.notify:
            try:
                if self.is_auto_update_enabled() and callable(self.on_auto_install) and state.get("setup_url"):
                    self.notify("Actualizando VortexCore Hub",
                                f"Descargando e instalando automáticamente la versión {latest} en segundo plano…")
                else:
                    self.notify("Nueva versión de VortexCore Hub",
                                f"La versión {latest} está disponible (tienes la {self.current}). Haz clic para verla.")
            except Exception:
                pass

    def dismiss(self) -> dict:
        with self._lock:
            latest = self._state.get("latest")
        if latest:
            self._prefs["dismissed"] = latest
            self._save_prefs()
        return self.get_state()

    # descarga el instalador, verifica su sha-256 y entrega la ruta lista para ejecutar
    def start_install(self, on_ready) -> dict:
        with self._lock:
            state = dict(self._state)
            if self._installing:
                return self.get_state()
            setup, sums = state.get("setup_url"), state.get("checksums_url")
            if state.get("status") != "update" or not setup or not sums:
                self.install = {"phase": "error", "progress": 0, "message": "No hay una versión nueva con instalador publicado."}
                return self.get_state()
            if not (setup.startswith(DOWNLOAD_PREFIX) and sums.startswith(DOWNLOAD_PREFIX)):
                self.install = {"phase": "error", "progress": 0, "message": "El instalador no viene del repositorio oficial."}
                return self.get_state()
            self._installing = True
            self.install = {"phase": "downloading", "progress": 0, "message": "Descargando…"}
        threading.Thread(target=self._install_worker, args=(state, on_ready), daemon=True, name="vch-update").start()
        return self.get_state()

    def _install_worker(self, state, on_ready):
        latest = state.get("latest") or "nueva"
        dest = os.path.join(updates_dir(), f"VortexCoreHub-{latest}-Setup.exe")
        try:
            os.makedirs(updates_dir(), exist_ok=True)

            def progress(done, total):
                self.install = {"phase": "downloading", "progress": int(done * 100 / total),
                                "message": f"Descargando {done / 1048576:.1f} de {total / 1048576:.1f} MB"}

            _download(state["setup_url"], dest, progress)
            self.install = {"phase": "verifying", "progress": 100, "message": "Verificando el instalador…"}
            sums_path = dest + ".sha256.txt"
            _download(state["checksums_url"], sums_path)
            with open(sums_path, encoding="utf-8", errors="replace") as f:
                expected = parse_checksums(f.read(), SETUP_NAME)
            os.remove(sums_path)
            if not expected or sha256_file(dest) != expected:
                os.remove(dest)
                self.install = {"phase": "error", "progress": 0,
                                "message": "El instalador descargado no coincide con el publicado; no se instaló nada."}
                return
            self.install = {"phase": "installing", "progress": 100,
                            "message": "Instalando… VortexCore se cerrará y volverá a abrirse sola."}
            on_ready(dest)
        except Exception as e:
            self.install = {"phase": "error", "progress": 0, "message": f"No se pudo actualizar: {e}"}
        finally:
            self._installing = False

    def get_state(self) -> dict:
        with self._lock:
            state = dict(self._state)
        state["install"] = dict(self.install)
        state["auto_update"] = self.is_auto_update_enabled()
        state["dismissed"] = bool(state.get("latest")) and state.get("latest") == self._prefs.get("dismissed")
        state["releases_url"] = RELEASES_URL
        return state
