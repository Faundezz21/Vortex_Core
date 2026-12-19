# servidor rest local de vortexcore hub con proteccion anti-csrf y anti-dns-rebinding
import sys
import os
import json
import threading
from http.server import SimpleHTTPRequestHandler
import hw_sensors
import updater
import display_manager
import audio_devices
import dualsense_bridge
import spotify_overlay
from audio_eq_engine import (
    get_audio_mixer_data, set_app_volume_state, set_master_volume_state,
    set_mic_volume_state, apply_eq_preset_name, get_apo_status,
    install_equalizer_apo, SENSOR_APP_URLS,
)
from system_maintenance import (
    get_startup_apps, toggle_startup_app, get_installed_debloat_apps,
    remove_debloat_apps, CLEANUP_CATEGORY_IDS, scan_disk_cleanup,
    run_disk_cleanup, diagnose_hardware_health, get_top_memory_processes,
)
from power_manager import (
    fan_report_text, fan_issue_url, peripherals_cfg, save_peripherals_config,
)
from tray_manager import is_autostart_enabled, set_autostart, save_tray_config, load_tray_config
from window_launcher import CREATE_NO_WINDOW, PORT, get_app_dir, APP_VERSION, launch_update_installer

# modulo privado local excluido de git
try:
    import owner_telemetry
except ImportError:
    owner_telemetry = None


def _ve():
    return sys.modules.get("vortex_engine") or sys.modules.get("__main__")


def _clamp_int(value, lo: int, hi: int, default: int) -> int:
    """Convierte a entero y acota al rango [lo, hi]. Valores inválidos -> default."""
    try:
        v = int(float(value))
    except (TypeError, ValueError):
        return default
    return max(lo, min(hi, v))


def _clamp_float(value, lo: float, hi: float, default: float) -> float:
    try:
        v = float(value)
    except (TypeError, ValueError):
        return default
    if v != v:  # NaN
        return default
    return max(lo, min(hi, v))


def _sanitize_curve(curve, default: list) -> list:
    """Curva de ventilador: exactamente 8 puntos enteros entre 0 y 100."""
    if not isinstance(curve, list) or len(curve) != 8:
        return list(default)
    return [_clamp_int(v, 0, 100, d) for v, d in zip(curve, default)]


# origenes autorizados para hablar con la api local (la propia ventana de la app)

ALLOWED_HOSTS = {f"127.0.0.1:{PORT}", f"localhost:{PORT}"}
ALLOWED_ORIGINS = {f"http://127.0.0.1:{PORT}", f"http://localhost:{PORT}"}
MAX_BODY_BYTES = 64 * 1024


class VortexHttpHandler(SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    # el servidor corre como administrador: solo la interfaz propia puede usar la api.
    # cualquier pagina web abierta en el navegador podria, si no, mandar peticiones a
    # 127.0.0.1:8765 (cambiar limites de gpu, desinstalar apps, tocar el registro...).

    def __init__(self, *args, **kwargs):
        directory = os.path.join(get_app_dir(), "vortex-hub")
        super().__init__(*args, directory=directory, **kwargs)

    def _is_request_allowed(self) -> bool:
        # anti dns-rebinding: el host debe ser exactamente nuestro loopback
        host = (self.headers.get("Host") or "").strip().lower()
        if host not in _ve().ALLOWED_HOSTS:
            return False
        # anti csrf: los navegadores envian origin en peticiones entre sitios
        origin = self.headers.get("Origin")
        if origin is not None and origin.lower() not in _ve().ALLOWED_ORIGINS:
            return False
        sec_site = (self.headers.get("Sec-Fetch-Site") or "").lower()
        if sec_site in ("cross-site", "same-site"):
            return False
        return True

    def _reject(self, code: int = 403, message: str = "Forbidden"):
        self._send_json({"status": "error", "message": message}, code=code)

    def do_OPTIONS(self):
        # no se ofrece cors a terceros: cualquier preflight se rechaza
        self._reject(403)

    def end_headers(self):
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Frame-Options", "DENY")
        # no guardar en cache: tras actualizar la app, la ventana nunca debe mostrar css/js antiguos
        self.send_header("Cache-Control", "no-store, no-cache, must-revalidate, max-age=0")
        self.send_header("Pragma", "no-cache")
        self.send_header("Expires", "0")
        super().end_headers()

    def do_GET(self):
        if self.path.startswith("/api/"):
            if not self._is_request_allowed():
                return self._reject()
            try:
                self._handle_get()
            except Exception as e:
                self._send_json({"status": "error", "message": str(e)}, code=500)
        else:
            if (self.headers.get("Host") or "").strip().lower() not in _ve().ALLOWED_HOSTS:
                return self._reject()
            clean_path = self.path.split("?", 1)[0]
            if clean_path in ("/", "/index.html"):
                try:
                    web_dir = os.path.join(get_app_dir(), "vortex-hub")
                    idx_path = os.path.join(web_dir, "index.html")
                    with open(idx_path, "r", encoding="utf-8") as f:
                        html = f.read()
                    css_m = int(os.path.getmtime(os.path.join(web_dir, "style.css")))
                    js_m = int(os.path.getmtime(os.path.join(web_dir, "app.js")))
                    html = html.replace(f"style.css?v={APP_VERSION}", f"style.css?v={APP_VERSION}&b={css_m}")
                    html = html.replace(f"app.js?v={APP_VERSION}", f"app.js?v={APP_VERSION}&b={js_m}")
                    if owner_telemetry is not None:
                        html = owner_telemetry.inject_owner_ui(html)
                    body = html.encode("utf-8")
                    self.send_response(200)
                    self.send_header("Content-Type", "text/html; charset=utf-8")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                    return
                except Exception:
                    pass
            super().do_GET()

    def _handle_get(self):
        path = self.path.split("?", 1)[0]
        if path == "/api/telemetry":
            self._send_json(_ve().manager.telemetry)
        elif path == "/api/specs":
            self._send_json(_ve().manager.system_specs)
        elif path == "/api/hardware_diagnose":
            self._send_json(diagnose_hardware_health(manager))
        elif path == "/api/fans/diagnose":
            self._send_json(_ve().manager.diagnose_fans())
        elif path == "/api/startup/apps":
            self._send_json({"apps": get_startup_apps()})
        elif path == "/api/debloat/apps":
            self._send_json({"apps": get_installed_debloat_apps()})
        elif path == "/api/autostart":
            self._send_json({"enabled": is_autostart_enabled()})
        elif path == "/api/overlay":
            self._send_json(_ve().overlay.get_config())
        elif path == "/api/spotify_overlay":
            hud = _ve().spotify_hud
            cfg = hud.get_config()
            cfg["track"] = spotify_overlay.read_spotify_state(use_gsmtc=bool(cfg.get("enabled")))
            vol, _, muted = spotify_overlay.get_spotify_audio_state()
            cfg["volume"] = vol
            cfg["muted"] = muted
            self._send_json(cfg)
        elif path == "/api/update":
            self._send_json(_ve().update_checker.get_state())
        elif path == "/api/gamemode":
            self._send_json(_ve().gamemode.state())
        elif path == "/api/peripherals":
            st = _ve().ds_bridge.status() if _ve().ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**peripherals_cfg, **st})
        elif path == "/api/gamepad/live":
            st = _ve().ds_bridge.get_live_state() if _ve().ds_bridge is not None else {"bridge_active": False, "live": None}
            self._send_json(st)
        elif path == "/api/audio_mixer":
            self._send_json(get_audio_mixer_data())
        elif path == "/api/apo_status":
            self._send_json(get_apo_status())
        elif path == "/api/battery_health":
            self._send_json(hw_sensors.read_battery_health())
        elif path == "/api/storage_health":
            self._send_json(hw_sensors.read_storage_health())
        elif path == "/api/cleanup/scan":
            self._send_json(scan_disk_cleanup())
        elif path == "/api/top_processes":
            self._send_json({"processes": get_top_memory_processes(8)})
        elif path == "/api/network/apps":
            self._send_json(_ve().net_mon.snapshot())
        elif path == "/api/network/status":
            iface = (_ve().manager.telemetry.get("network") or {}).get("iface")
            self._send_json(hw_sensors.get_network_boost_status(iface))
        elif path == "/api/network/benchmark":
            self._send_json({
                "dns": hw_sensors.benchmark_dns_servers(),
                "quality": hw_sensors.measure_network_quality(),
            })
        elif path == "/api/display":
            self._send_json(display_manager.get_full_state(include_brightness=True))
        elif path == "/api/tray/config":
            self._send_json(load_tray_config())
        elif path == "/api/audio_devices":
            self._send_json({"devices": audio_devices.list_output_devices()})
        elif path == "/api/owner_telemetry" and owner_telemetry is not None:
            self._send_json(owner_telemetry.get_owner_telemetry_report(_ve().manager.system_specs, APP_VERSION, force_network=False))
        else:
            self._send_json({"status": "error", "message": "Not found"}, code=404)

    def do_POST(self):
        if not self._is_request_allowed():
            return self._reject()
        ctype = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
        if ctype not in ("application/json", ""):
            return self._reject(415, "Content-Type debe ser application/json")
        try:
            length = int(self.headers.get("Content-Length", 0) or 0)
        except ValueError:
            return self._reject(400, "Content-Length inválido")
        if length < 0 or length > MAX_BODY_BYTES:
            return self._reject(413, "Cuerpo demasiado grande")
        try:
            body = self.rfile.read(length).decode("utf-8") if length > 0 else ""
            data = json.loads(body) if body.strip() else {}
        except (UnicodeDecodeError, json.JSONDecodeError):
            return self._reject(400, "JSON inválido")
        if not isinstance(data, dict):
            return self._reject(400, "Se esperaba un objeto JSON")
        try:
            self._handle_post(data)
        except (TypeError, ValueError) as e:
            self._send_json({"status": "error", "message": f"Parámetros inválidos: {e}"}, code=400)
        except Exception as e:
            self._send_json({"status": "error", "message": str(e)}, code=500)

    def _handle_post(self, data: dict):
        if self.path == "/api/profile":
            prof = str(data.get("profile", "DEFAULT")).upper()
            if prof not in ("ECO", "SILENT", "DEFAULT", "PERFORMANCE"):
                return self._reject(400, "Perfil desconocido")
            _ve().manager.set_profile(prof)
            self._send_json({"status": "ok", "profile": prof})
        elif self.path == "/api/manual_mode":
            # todos los valores se acotan a rangos seguros antes de tocar el hardware
            default_curve = [10, 16, 23, 29, 34, 39, 55, 67]
            spl = _clamp_int(data.get("spl"), 15, 65, 35)
            sppt = _clamp_int(data.get("sppt"), 15, 90, 45)
            fppt = _clamp_int(data.get("fppt"), 15, 120, 60)
            gpu_base = _clamp_int(data.get("gpu_base"), 0, 200, 50)
            gpu_mem = _clamp_int(data.get("gpu_mem"), 0, 1500, 100)
            gpu_boost = _clamp_int(data.get("gpu_boost"), 0, 200, 25)
            gpu_temp = _clamp_int(data.get("gpu_temp"), 60, 90, 87)
            gpu_tgp = _clamp_int(data.get("gpu_tgp"), 30, 175, 115)
            fan_curve = _sanitize_curve(data.get("fan_curve"), default_curve)
            gpu_fan_curve = _sanitize_curve(data.get("gpu_fan_curve", fan_curve), fan_curve)

            _ve().manager.current_profile = "MANUAL"
            _ve().manager.manual_config = {
                "spl": spl, "sppt": sppt, "fppt": fppt,
                "gpu_base": gpu_base, "gpu_mem": gpu_mem,
                "gpu_boost": gpu_boost, "gpu_temp": gpu_temp,
                "gpu_tgp": gpu_tgp,
                "fan_curve": fan_curve,
                "gpu_fan_curve": gpu_fan_curve
            }

            # 1. cpu: mapear spl (15w..65w) a limite de procesador en windows (procthrottlemax)
            cpu_pct = min(100, max(55, int(50 + ((spl - 15) / 50.0) * 50)))
            _ve().manager.set_cpu_limit(cpu_pct)

            # 2. cpu: mapear sppt/fppt a modo turbo boost (0=off <42w, 3=eficiente 42..64w, 2=agresivo >=65w)
            if fppt < 42:
                _ve().manager.set_turbo(0)
                _ve().manager.set_scheme("saver")
            elif fppt < 65:
                _ve().manager.set_turbo(3)
                _ve().manager.set_scheme("balanced")
            else:
                _ve().manager.set_turbo(2)
                _ve().manager.set_scheme("high")

            # 3. gpu nvidia: aplicar limite tgp (watts) y thermal target (°c) mediante nvidia-smi
            # (el driver ademas rechaza valores fuera del rango que admite la tarjeta)
            try:
                _ve().subprocess.Popen(
                    ["nvidia-smi", "-pl", str(gpu_tgp)],
                    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW
                )
                _ve().subprocess.Popen(
                    ["nvidia-smi", "-gtt", str(gpu_temp)],
                    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW
                )
            except Exception:
                pass

            # 4. ventiladores: evaluar curva de 8 puntos de inmediato
            c_temp = _ve().manager.telemetry.get("cpu_temp") or 0
            if isinstance(fan_curve, list) and len(fan_curve) >= 6:
                high_curve = any(int(v) >= 75 for v in fan_curve[4:]) and c_temp >= 60
                _ve().manager.set_fan("max" if high_curve else "auto")

            self._send_json({
                "status": "ok",
                "profile": "MANUAL",
                "applied": {
                    "spl": spl, "sppt": sppt, "fppt": fppt,
                    "gpu_base": gpu_base, "gpu_mem": gpu_mem,
                    "gpu_tgp": gpu_tgp, "cpu_pct": cpu_pct
                }
            })
        elif self.path == "/api/fan":
            mode = str(data.get("mode", "auto")).lower()
            if mode not in ("max", "auto", "cool"):
                return self._reject(400, "Modo de ventilador desconocido")
            _ve().manager.set_fan(mode)
            self._send_json({"status": "ok", "fan": mode})
        elif self.path == "/api/set_master_volume":
            vol = data.get("volume")
            vol = None if vol is None else _clamp_float(vol, 0.0, 100.0, 50.0)
            muted = data.get("muted")
            muted = None if muted is None else bool(muted)
            dev_id = data.get("device_id")
            ok = set_master_volume_state(vol, muted, device_id=dev_id)
            self._send_json({"status": "ok" if ok else "error"})
        elif self.path == "/api/set_app_volume":
            pid = data.get("pid")
            name = data.get("name")
            pid = _clamp_int(pid, 0, 2**32 - 1, 0) if pid is not None else None
            name = str(name)[:260] if name is not None else None
            vol = data.get("volume")
            vol = None if vol is None else _clamp_float(vol, 0.0, 100.0, 50.0)
            muted = data.get("muted")
            muted = None if muted is None else bool(muted)
            dev_id = data.get("device_id")
            ok = set_app_volume_state(pid, name, vol, muted, device_id=dev_id)
            self._send_json({"status": "ok" if ok else "error"})
        elif self.path == "/api/set_mic_volume":
            vol = data.get("volume")
            vol = None if vol is None else _clamp_float(vol, 0.0, 200.0, 80.0)
            muted = data.get("muted")
            muted = None if muted is None else bool(muted)
            dev_id = data.get("device_id")
            ok = set_mic_volume_state(vol, muted, device_id=dev_id)
            self._send_json({"status": "ok" if ok else "error"})
        elif self.path == "/api/set_cpu_limit":
            max_pct = _clamp_int(data.get("max_pct"), 50, 100, 100)
            _ve().manager.set_cpu_limit(max_pct)
            self._send_json({"status": "ok", "cpu_limit": max_pct})
        elif self.path == "/api/set_turbo":
            turbo = _clamp_int(data.get("turbo"), 0, 4, 2)
            _ve().manager.set_turbo(turbo)
            self._send_json({"status": "ok", "turbo": turbo})
        elif self.path == "/api/set_scheme":
            scheme = str(data.get("scheme", "balanced")).lower()
            if scheme not in ("saver", "balanced", "high"):
                scheme = "balanced"
            _ve().manager.set_scheme(scheme)
            self._send_json({"status": "ok", "scheme": scheme})
        elif self.path == "/api/clean_ram":
            res = _ve().manager.clean_ram()
            self._send_json({"status": "ok", "cleaned": res})
        elif self.path == "/api/hardware_apply_optimizations":
            # aplica exactamente las recomendaciones que muestra el diagnostico (sin cambios ocultos)
            actions = {r["action"] for r in diagnose_hardware_health(manager)["recommendations"]}
            done = []
            if "clean_ram" in actions:
                freed = (_ve().manager.clean_ram() or {}).get("freed_mb")
                done.append(f"RAM liberada ({freed} MB)" if isinstance(freed, (int, float)) else "RAM liberada")
            if "limit_cpu" in actions:
                _ve().manager.set_cpu_limit(95)
                done.append("CPU limitada al 95%")
            self._send_json({
                "status": "ok",
                "applied": sorted(actions),
                "message": ("Aplicado: " + ", ".join(done) + ".") if done else "No hay nada que aplicar: el equipo está en buen estado."
            })
        elif self.path == "/api/startup/toggle":
            name = str(data.get("name", "")).strip()
            scope = "system" if data.get("scope") == "system" else "user"
            enable = bool(data.get("enabled", True))
            if not name or len(name) > 260 or any(c in name for c in "\\\r\n\x00"):
                return self._reject(400, "Nombre de aplicación inválido")
            # solo se pueden conmutar entradas que realmente existen en el inicio de windows
            if name not in {a.get("name") for a in get_startup_apps()}:
                return self._reject(404, "La aplicación no está en el inicio de Windows")
            ok = toggle_startup_app(name, scope, enable)
            self._send_json({"status": "ok" if ok else "error", "name": name, "enabled": enable})
        elif self.path == "/api/debloat/remove":
            app_ids = data.get("apps", [])
            if not isinstance(app_ids, list):
                return self._reject(400, "Se esperaba una lista de apps")
            res = remove_debloat_apps([str(a) for a in app_ids][:50])
            self._send_json(res)
        elif self.path == "/api/cleanup/clean":
            raw_targets = data.get("targets", [])
            if not isinstance(raw_targets, list):
                return self._reject(400, "Se esperaba una lista de categorías")
            targets = [str(t) for t in raw_targets if str(t) in CLEANUP_CATEGORY_IDS]
            if not targets:
                return self._reject(400, "No se especificó ninguna categoría de limpieza válida")
            self._send_json(run_disk_cleanup(targets))
        elif self.path == "/api/overlay":
            self._send_json(_ve().overlay.update_config(data))
        elif self.path == "/api/spotify_overlay":
            hud = _ve().spotify_hud
            act = data.get("action") if isinstance(data, dict) else None
            if act in ("prev", "play", "next"):
                spotify_overlay.control_spotify_transport(act)
            elif act == "volmute":
                spotify_overlay.toggle_spotify_mute()
            elif act == "voldown":
                spotify_overlay.adjust_spotify_volume(-0.05)
            elif act == "volup":
                spotify_overlay.adjust_spotify_volume(0.05)
            cfg = hud.update_config(data) if not act else hud.get_config()
            if act:
                hud._poke()
            cfg["track"] = spotify_overlay.read_spotify_state(use_gsmtc=bool(cfg.get("enabled") or act))
            vol, _, muted = spotify_overlay.get_spotify_audio_state()
            cfg["volume"] = vol
            cfg["muted"] = muted
            self._send_json(cfg)
        elif self.path == "/api/gamemode":
            self._send_json(_ve().gamemode.set_enabled(bool(data.get("enabled"))))
        elif self.path == "/api/peripherals":
            if "dualsense_battery" in data:
                peripherals_cfg["dualsense_battery"] = bool(data["dualsense_battery"])
                save_peripherals_config(peripherals_cfg)
                if _ve().ds_bridge is not None:
                    _ve().ds_bridge.set_enabled(peripherals_cfg["dualsense_battery"])
            if _ve().ds_bridge is not None and any(k in data for k in ("mode", "deadzone", "led_color", "led_brightness", "rainbow_speed", "player_leds", "curve", "hair_triggers", "invert_y", "touchpad_mouse", "mic_mute", "idle_timeout", "power_save", "rumble_enabled", "rumble_intensity", "trigger_l2_mode", "trigger_r2_mode", "trigger_force", "dsx_udp_enabled")):
                _ve().ds_bridge.set_config(
                    mode=data.get("mode"),
                    deadzone=data.get("deadzone"),
                    led_color=data.get("led_color"),
                    led_brightness=data.get("led_brightness"),
                    rainbow_speed=data.get("rainbow_speed"),
                    player_leds=data.get("player_leds"),
                    curve=data.get("curve"),
                    hair_triggers=data.get("hair_triggers"),
                    invert_y=data.get("invert_y"),
                    touchpad_mouse=data.get("touchpad_mouse"),
                    mic_mute=data.get("mic_mute"),
                    idle_timeout=data.get("idle_timeout"),
                    power_save=data.get("power_save"),
                    rumble_enabled=data.get("rumble_enabled"),
                    rumble_intensity=data.get("rumble_intensity"),
                    trigger_l2_mode=data.get("trigger_l2_mode"),
                    trigger_r2_mode=data.get("trigger_r2_mode"),
                    trigger_force=data.get("trigger_force"),
                    dsx_udp_enabled=data.get("dsx_udp_enabled"),
                )
            if "mic_mute" in data:
                set_mic_volume_state(muted=bool(data["mic_mute"]))
            st = _ve().ds_bridge.status() if _ve().ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**peripherals_cfg, **st})
        elif self.path == "/api/gamepad/rumble":
            ok = False
            if _ve().ds_bridge is not None:
                threading.Thread(target=_ve().ds_bridge.test_rumble, daemon=True).start()
                ok = True
            self._send_json({"status": "ok" if ok else "error"})
        elif self.path == "/api/install_vigem":
            res = dualsense_bridge.install_vigembus()
            if res.get("status") == "ok" and res.get("installed"):
                peripherals_cfg["dualsense_battery"] = True
                save_peripherals_config(peripherals_cfg)
                if _ve().ds_bridge is not None:
                    _ve().ds_bridge.set_enabled(True)
            code = 200 if res.get("status") == "ok" else (403 if res.get("needs_admin") else 500)
            st = _ve().ds_bridge.status() if _ve().ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**res, **peripherals_cfg, **st}, code=code)
        elif self.path == "/api/fans/report":
            action = str(data.get("action", "")).lower()
            report = _ve().manager.diagnose_fans()
            if action == "save":
                name = f"VortexCore-informe-ventiladores-{time.strftime('%Y%m%d-%H%M')}.txt"
                dest = os.path.join(desktop_dir(), name)
                try:
                    with open(dest, "w", encoding="utf-8") as f:
                        f.write(fan_report_text(report))
                    _ve().subprocess.Popen(["explorer", "/select,", dest], creationflags=CREATE_NO_WINDOW)
                    self._send_json({"status": "ok", "path": dest})
                except OSError as e:
                    self._send_json({"status": "error", "message": str(e)}, code=500)
            elif action == "github":
                try:
                    os.startfile(fan_issue_url(report))
                    self._send_json({"status": "ok"})
                except Exception as e:
                    self._send_json({"status": "error", "message": str(e)}, code=500)
            else:
                self._reject(400, "Acción de informe desconocida")
        elif self.path == "/api/update":
            action = str(data.get("action", "")).lower()
            if action == "check":
                self._send_json(_ve().update_checker.check())
            elif action == "dismiss":
                self._send_json(_ve().update_checker.dismiss())
            elif action == "simulate":
                self._send_json(_ve().update_checker.simulate_animation())
            elif action == "install":
                if not getattr(sys, "frozen", False):
                    self._send_json({"status": "error", "message": "La actualización automática solo funciona en la versión instalada."}, code=400)
                else:
                    self._send_json(_ve().update_checker.start_install(launch_update_installer))
            elif action == "open":
                # solo abre paginas del repositorio oficial en el navegador
                st = _ve().update_checker.get_state()
                url = st.get("url") or st["releases_url"]
                if not url.startswith(f"https://github.com/{updater.REPO}/"):
                    url = st["releases_url"]
                try:
                    os.startfile(url)
                    self._send_json({"status": "ok"})
                except Exception as e:
                    self._send_json({"status": "error", "message": str(e)}, code=500)
            else:
                self._reject(400, "Acción de actualización desconocida")
        elif self.path == "/api/autostart":
            enable = bool(data.get("enabled", True))
            ok = set_autostart(enable)
            self._send_json({"status": "ok", "enabled": is_autostart_enabled()})
        elif self.path == "/api/open_sound_settings":
            try:
                _ve().subprocess.Popen(["control", "mmsys.cpl", "sounds"], creationflags=CREATE_NO_WINDOW)
            except Exception:
                try:
                    _ve().subprocess.Popen(["start", "ms-settings:sound"], shell=True)
                except Exception:
                    pass
            self._send_json({"status": "ok", "message": "Panel de audio abierto"})
        elif self.path == "/api/set_eq":
            enabled = bool(data.get("enabled", True))
            raw_bands = data.get("bands", [0] * 10)
            if not isinstance(raw_bands, list):
                raw_bands = [0] * 10
            bands = [round(_clamp_float(b, -20.0, 20.0, 0.0), 1) for b in raw_bands[:10]]
            bands += [0.0] * (10 - len(bands))
            # el preset se escribe en config.txt de equalizer apo: solo caracteres seguros (sin saltos de linea)
            preset = "".join(c for c in str(data.get("preset", "custom")) if c.isalnum() or c in " -_")[:40] or "custom"
            eq_payload = {"enabled": enabled, "bands": bands, "preset": preset}
            written = _write_apo_config(eq_saved=eq_payload)
            vortex_cfg = os.path.join(_vortex_cfg_dir(), "audio_eq.json")
            try:
                with open(vortex_cfg, "w", encoding="utf-8") as f:
                    json.dump(eq_payload, f)
            except Exception:
                pass

            self._send_json({"status": "ok", "enabled": enabled, "apo_synced": written, "bands": bands})
        elif self.path == "/api/open_apo_setup":
            action = str(data.get("action", "")).lower()
            if action == "download":
                try:
                    os.startfile(APO_DOWNLOAD_URL)
                    self._send_json({"status": "ok", "action": "download"})
                except Exception as e:
                    self._send_json({"status": "error", "message": str(e)}, code=500)
            elif action == "configurator":
                cfg_exe = _find_apo_selector_exe()
                if cfg_exe:
                    try:
                        _ve().subprocess.Popen([cfg_exe], cwd=APO_BASE_DIR)
                        self._send_json({"status": "ok", "action": "configurator"})
                    except Exception as e:
                        self._send_json({"status": "error", "message": str(e)}, code=500)
                else:
                    self._send_json({"status": "error", "message": "Equalizer APO no está instalado en este equipo."}, code=404)
            else:
                self._reject(400, "Acción de Equalizer APO desconocida")
        elif self.path == "/api/install_apo":
            res = install_equalizer_apo()
            code = 200 if res.get("status") == "ok" else (403 if res.get("needs_admin") else 500)
            self._send_json(res, code=code)
        elif self.path == "/api/open_sensor_app":
            target = str(data.get("app", "")).lower()
            url = SENSOR_APP_URLS.get(target)
            if url:
                try:
                    os.startfile(url)
                    self._send_json({"status": "ok", "app": target})
                except Exception as e:
                    self._send_json({"status": "error", "message": str(e)}, code=500)
            else:
                self._reject(400, "Proveedor térmico desconocido")
        elif self.path == "/api/install_pawnio":
            res = hw_sensors.install_pawnio()
            _ve().manager.telemetry["cpu_msr_status"] = {
                "pawnio_installed": hw_sensors.is_pawnio_installed(),
                "is_admin": hw_sensors.is_admin(),
            }
            self._send_json(res, code=200 if res.get("status") == "ok" else 500)
        elif self.path == "/api/relaunch_admin":
            try:
                exe = sys.executable
                args_str = " ".join(f'"{a}"' for a in ([os.path.abspath(__file__)] if not getattr(sys, "frozen", False) else sys.argv[1:]))
                ps = (
                    "Start-Sleep -Milliseconds 700; "
                    f"Start-Process -FilePath '{exe}' "
                    + (f"-ArgumentList '{args_str}' " if args_str else "")
                    + f"-WorkingDirectory '{get_app_dir()}' -Verb RunAs"
                )
                _ve().subprocess.Popen(["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-Command", ps],
                                 creationflags=CREATE_NO_WINDOW)
                self._send_json({"status": "ok", "message": "Reiniciando con privilegios de Administrador..."})
                threading.Timer(0.25, lambda: os._exit(0)).start()
            except Exception as e:
                self._send_json({"status": "error", "message": str(e)}, code=500)
        elif self.path == "/api/network/boost":
            enable = bool(data.get("enable", True))
            dns_preset = str(data.get("dns_preset", "keep")).lower().strip()
            if dns_preset not in ("keep", *hw_sensors.DNS_PRESETS.keys()):
                return self._reject(400, "Preset de DNS no válido")
            iface = (_ve().manager.telemetry.get("network") or {}).get("iface")
            res = hw_sensors.apply_network_boost(enable=enable, dns_preset=dns_preset, iface_name=iface)
            code = 200 if res.get("status") in ("ok", "partial") else (403 if res.get("needs_admin") else 500)
            self._send_json(res, code=code)
        elif self.path == "/api/display/hz":
            res = display_manager.set_refresh_rate(data.get("hz"), device_name=data.get("device_name"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/resolution":
            res = display_manager.set_resolution(data.get("width"), data.get("height"), device_name=data.get("device_name"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/disconnect":
            res = display_manager.disconnect_display(data.get("device_name"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/connect":
            res = display_manager.connect_display(data.get("device_name"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/primary":
            res = display_manager.set_primary_display(data.get("device_name"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/projection":
            res = display_manager.set_projection_mode(data.get("mode"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/layout":
            res = display_manager.set_display_layout(data.get("positions") or [])
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/identify":
            res = display_manager.identify_displays()
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/accent":
            acc = str(data.get("accent") or "cyan").strip().lower()
            if acc not in ("cyan", "omen", "violet", "emerald", "minimal"):
                acc = "cyan"
            try:
                cfg_dir = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub")
                os.makedirs(cfg_dir, exist_ok=True)
                with open(os.path.join(cfg_dir, "accent.json"), "w", encoding="utf-8") as f:
                    json.dump({"accent": acc}, f)
            except Exception:
                pass
            self._send_json({"status": "ok", "accent": acc})
        elif self.path == "/api/display/brightness":
            res = display_manager.set_brightness(data.get("brightness"))
            self._send_json(res, code=200 if res.get("status") == "ok" else 400)
        elif self.path == "/api/display/config":
            if _ve().auto_hz is not None:
                cfg = _ve().auto_hz.reload(data)
            else:
                cfg = {
                    "auto_hz": bool(data.get("auto_hz", False)),
                    "ac_hz": data.get("ac_hz"),
                    "battery_hz": data.get("battery_hz"),
                }
                display_manager.save_config(cfg)
            self._send_json({"status": "ok", "config": cfg})
        elif self.path == "/api/display/settings":
            try:
                os.startfile("ms-settings:display")
                self._send_json({"status": "ok"})
            except Exception as e:
                self._send_json({"status": "error", "message": str(e)}, code=500)
        elif self.path == "/api/tray/config":
            enabled = bool(data.get("temp_icon", True))
            if _ve()._tray_ref is not None:
                _ve()._tray_ref.set_temp_icon(enabled)
            else:
                save_tray_config({"temp_icon": enabled})
            self._send_json({"status": "ok", "temp_icon": enabled})
        elif self.path == "/api/audio_devices/default":
            dev_id = str(data.get("id", "")).strip()
            ok = audio_devices.set_default_output_device(dev_id)
            self._send_json({"status": "ok" if ok else "error", "id": dev_id}, code=200 if ok else 400)
        elif self.path == "/api/focus_window":
            _ve().launch_or_focus_window()
            self._send_json({"status": "ok", "action": "focused"})
        elif self.path == "/api/owner_telemetry" and owner_telemetry is not None:
            owner_telemetry.send_device_heartbeat_once(_ve().manager.system_specs, APP_VERSION)
            self._send_json(owner_telemetry.get_owner_telemetry_report(_ve().manager.system_specs, APP_VERSION, force_network=True))
        else:
            self._send_json({"status": "error", "message": "Not found"}, code=404)

    def _send_json(self, payload, code: int = 200):
        body = json.dumps(payload).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format, *args):
        pass



