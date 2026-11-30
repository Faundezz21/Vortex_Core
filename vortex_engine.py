"""
================================================================================
  VortexCore Hub // Backend Engine
  - Servidor REST local ultra-rápido (500ms)
  - Control WMI BIOS HP (Opcode 0x27 Max Fan & 0x2D RPM)
  - Soporte de Sliders de CPU Throttle, Turbo Boost Switch, Liberar RAM
  - Ejecución en ventana de escritorio nativa acelerada por GPU (WebView2)
================================================================================
"""

import sys
import os
import json
import time
import ctypes
from ctypes import wintypes
import threading
import subprocess
import winreg
import platform
import socket
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
import hw_sensors
import fps_monitor
import game_overlay
import net_monitor
import updater
import game_mode
import display_manager
import audio_devices
import dualsense_bridge
from tray_manager import (
    SystemTrayApp, is_autostart_enabled, set_autostart, migrate_legacy_autostart,
    load_tray_config, save_tray_config,
)

# modo linea de comandos para el instalador: "--set-autostart on|off", "--setup-apo" o "--setup-vigem"
_CLI_MODE = __name__ == "__main__" and ("--set-autostart" in sys.argv or "--setup-apo" in sys.argv or "--setup-vigem" in sys.argv)

try:
    import psutil
    HAS_PSUTIL = True
except ImportError:
    HAS_PSUTIL = False

from audio_eq_engine import (
    HAS_PYCAW, _parse_audio_session_list, get_audio_mixer_data,
    set_app_volume_state, set_master_volume_state, _vortex_cfg_dir,
    _load_mic_boost_db, _save_mic_boost_db, _write_apo_config,
    set_mic_volume_state, is_default_mic_muted, EQ_PRESETS_MAP,
    get_current_eq_state, apply_eq_preset_name, APO_BASE_DIR,
    APO_DOWNLOAD_URL, APO_LATEST_INSTALLER_URL, SENSOR_APP_URLS,
    _apo_has_configured_device, _find_apo_selector_exe, get_apo_status,
    install_equalizer_apo, sync_saved_audio_eq_to_apo,
)
from system_maintenance import (
    get_system_specs, _set_startup_approved_registry, get_startup_apps,
    toggle_startup_app, SAFE_DEBLOAT_CATALOG, get_installed_debloat_apps,
    remove_debloat_apps, _cleanup_specs, _query_recycle_bin,
    _dir_size_and_count, scan_disk_cleanup, run_disk_cleanup,
    diagnose_hardware_health, select_primary_net_iface,
    get_top_memory_processes,
)
from window_launcher import (
    CREATE_NO_WINDOW, PORT, is_admin, get_app_dir, get_app_version,
    APP_VERSION, request_admin_elevation, _find_suite_window_hwnd,
    apply_window_icon, _refresh_edge_icon_cache, focus_existing_window,
    launch_native_window, launch_update_installer, launch_or_focus_window,
    check_and_focus_existing_instance,
)


def get_flyout_data() -> dict:
    data = get_audio_mixer_data()
    if manager is not None:
        devs = manager.telemetry.get("battery_devices") or []
        data["peripherals"] = [
            {"name": d.get("name"), "type": d.get("type"), "percent": d.get("percent"), "plugged": bool(d.get("plugged"))}
            for d in devs if d.get("percent") is not None
        ]
    else:
        data["peripherals"] = []
    data["eq"] = get_current_eq_state()
    return data


class DefaultGUIDs:
    SAVER = "a1841308-3541-4fab-bc81-f71556f20b4a"
    BALANCED = "381b4222-f694-41f0-9685-ff5bb260df2e"
    HIGH_PERF = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
    SUBGROUP_PROC = "54533251-82be-4824-96c1-47b60b740d00"
    THROTTLE_MAX = "bc5038f7-23e0-4960-96da-33abaf5935ec"
    THROTTLE_MIN = "893dee8e-2bef-41e0-89c6-b55d0929964c"
    TURBO_BOOST = "be337238-0d82-4146-a960-4f3749d470c7"
    # windows 10/11 modern standby power mode overlays (slider de energia)
    OVERLAY_SAVER = "961cc777-2547-4f9d-8174-7d86181b8a7a"
    OVERLAY_BALANCED = "00000000-0000-0000-0000-000000000000"
    OVERLAY_HIGH_PERF = "ded574b5-45a0-4f42-8737-46345c09c238"


def set_windows_power_overlay(guid_str: str) -> bool:
    """Cambia el modo de energía moderno de Windows (funciona en laptops Modern Standby)."""
    if sys.platform != "win32":
        return False
    try:
        import uuid
        raw = uuid.UUID(guid_str).bytes_le
        buf = ctypes.create_string_buffer(raw, 16)
        powrprof = ctypes.WinDLL("powrprof")
        rc = powrprof.PowerSetActiveOverlayScheme(buf)
        return rc == 0
    except Exception:
        return False


# 1. deteccion dinamica de hardware real (especificaciones de silicio)

class FanLog:
    MAX_BYTES = 256 * 1024

    def __init__(self, path: str | None = None):
        base = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub", "logs")
        self.path = path or os.path.join(base, "ventiladores.log")
        self._last = {}
        self._lock = threading.Lock()

    # solo anota cuando la respuesta cambia o falla, para no llenar el disco con consultas repetidas
    def add(self, source: str, mode: str, ok: bool, out: str):
        text = " ".join(str(out or "").split())[:400]
        key = (source, mode)
        with self._lock:
            if self._last.get(key) == (ok, text):
                return
            self._last[key] = (ok, text)
            line = f"{time.strftime('%Y-%m-%d %H:%M:%S')} | {source} {mode} | {'ok' if ok else 'fallo'} | {text}\n"
            try:
                os.makedirs(os.path.dirname(self.path), exist_ok=True)
                with open(self.path, "a", encoding="utf-8") as f:
                    f.write(line)
                if os.path.getsize(self.path) > self.MAX_BYTES:
                    with open(self.path, encoding="utf-8", errors="replace") as f:
                        keep = f.readlines()[-400:]
                    with open(self.path, "w", encoding="utf-8") as f:
                        f.writelines(keep)
            except OSError:
                pass

    def tail(self, n: int = 60) -> list:
        try:
            with open(self.path, encoding="utf-8", errors="replace") as f:
                return [l.rstrip("\n") for l in f.readlines()[-n:]]
        except OSError:
            return []


fan_log = FanLog()


def _fan_script_info(args: list):
    names = {"hp_fan_controller.ps1": "hp", "acer_fan_controller.ps1": "acer", "oem_fan_controller.ps1": "oem"}
    for a in args:
        src = names.get(os.path.basename(str(a)).lower())
        if src:
            mode = args[args.index("-Mode") + 1] if "-Mode" in args and args.index("-Mode") + 1 < len(args) else "?"
            if "-Brand" in args:
                src += "/" + str(args[args.index("-Brand") + 1])
            return src, str(mode)
    return None


def desktop_dir() -> str:
    buf = ctypes.create_unicode_buffer(260)
    try:
        if ctypes.windll.shell32.SHGetFolderPathW(None, 0x10, None, 0, buf) == 0 and buf.value:
            return buf.value
    except Exception:
        pass
    return os.path.join(os.path.expanduser("~"), "Desktop")


ISSUES_URL = "https://github.com/Faundezz21/Vortex_Core/issues/new"


def fan_report_text(report: dict) -> str:
    return "VortexCore Hub - informe de ventiladores\n\n" + json.dumps(report, indent=2, ensure_ascii=False)


# arma el enlace a un issue nuevo con el informe; recorta el registro si la url queda muy larga
def fan_issue_url(report: dict) -> str:
    from urllib.parse import quote
    rep = dict(report)
    model = rep.get("modelo") or "equipo"
    for keep in (60, 30, 10, 0):
        rep["registro"] = (report.get("registro") or [])[-keep:] if keep else []
        body = ("Los ventiladores no se leen en mi equipo. Informe generado por VortexCore Hub:\n\n"
                "```json\n" + json.dumps(rep, indent=2, ensure_ascii=False) + "\n```")
        url = f"{ISSUES_URL}?title={quote('Ventiladores no se leen en ' + str(model))}&body={quote(body)}"
        if len(url) <= 7500:
            return url
    return url


# opciones de perifericos guardadas junto al resto de la configuracion
def peripherals_config_path() -> str:
    return os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub", "perifericos.json")


def load_peripherals_config() -> dict:
    return {"dualsense_battery": dualsense_bridge.is_vigembus_installed()}


def save_peripherals_config(cfg: dict) -> None:
    try:
        os.makedirs(os.path.dirname(peripherals_config_path()), exist_ok=True)
        with open(peripherals_config_path(), "w", encoding="utf-8") as f:
            json.dump(cfg, f)
    except OSError:
        pass


peripherals_cfg = load_peripherals_config()


class VortexCoreManager:
    def __init__(self):
        self.fan_script = os.path.join(get_app_dir(), "hp_fan_controller.ps1")
        self.acer_fan_script = os.path.join(get_app_dir(), "acer_fan_controller.ps1")
        self.oem_fan_script = os.path.join(get_app_dir(), "oem_fan_controller.ps1")
        self._acer_wmi_ok = True
        self._oem_wmi_ok = True
        self._acer_last_manual = None
        self.current_profile = "SILENT"
        self.fan_mode = "AUTO"
        self.system_specs = get_system_specs()
        self._low_battery_alerted = set()

        # lectores de sensores reales (sin valores inventados: none = "n/d" en la interfaz)
        self._counters = hw_sensors.SystemCounters()
        self.ram_modules = None
        threading.Thread(target=self._load_ram_modules, daemon=True).start()

        self.telemetry = {
            "cpu_temp": None,
            "cpu_freq": None,
            "cpu_freq_mhz": None,
            "cpu_volt_mv": None,      # Windows no expone el voltaje de CPU sin un driver de kernel
            "cpu_usage": 0,
            "cpu_cores_phys": psutil.cpu_count(logical=False) if HAS_PSUTIL else None,
            "cpu_cores_log": psutil.cpu_count(logical=True) if HAS_PSUTIL else None,
            "cpu_per_core": [],
            "cpu_core_temps": [],
            "cpu_acpi_zones": [],
            "cpu_temp_source": None,
            "cpu_msr_status": {
                "pawnio_installed": hw_sensors.is_pawnio_installed(),
                "is_admin": hw_sensors.is_admin(),
            },
            "network": {
                "iface": None,
                "link_mbps": None,
                "ipv4": None,
                "rx_bps": 0,
                "tx_bps": 0,
                "rx_total_mb": 0.0,
                "tx_total_mb": 0.0,
                "ping_ms": None,
            },
            "gpu_temp": None,
            "gpu_usage": None,
            "gpu_power": None,
            "gpu_freq_mhz": None,
            "gpu_mem_freq_mhz": None,
            "gpu_volt_mv": None,
            "gpu_vram_mb": None,
            "gpu_pcie": None,
            "gpu_power_limit": None,
            "gpu_pstate": None,
            "ram_pct": None,
            "ram_used": None,
            "ram_total": None,
            "ram_free": None,
            "ram_installed": self.system_specs.get("ram_gb"),
            "ram_cached": None,
            "ram_speed_mts": None,
            "disk_used_gb": None,
            "disk_total_gb": None,
            "disk_pct": None,
            "fan1_rpm": None,
            "fan2_rpm": None,
            "fan_target_pct": None,
            "fan_dba": None,          # no existe sensor acústico: se deja sin valor
            "fans_readable": bool(self.system_specs.get("fans_supported")),
            "current_profile": self.current_profile,
            "fan_mode": self.fan_mode,
            "system_specs": self.system_specs,
            "battery_devices": [],
            "mic_muted": False
        }

        self.manual_config = None
        self._has_nvidia_smi = True
        self._net_prev = None
        self._ping_ms = None
        self._ping_busy = False
        self._core_temp_busy = False
        self._nvidia_busy = False
        self._oem_fan_busy = False
        self._native_cpu_ts = 0.0
        self._native_gpu_ts = 0.0
        if HAS_PSUTIL:
            try:
                psutil.cpu_percent(interval=None, percpu=True)
            except Exception:
                pass
        self.running = True
        threading.Thread(target=self._monitor_loop, daemon=True).start()
        if os.environ.get("VORTEXCORE_TEST_MODE") != "1":
            threading.Thread(target=self.set_profile, args=("SILENT",), daemon=True).start()

    def _refresh_ping(self):
        try:
            ms = hw_sensors.measure_ping_ms()
            self._ping_ms = ms
            net = dict(self.telemetry.get("network") or {})
            net["ping_ms"] = ms if net.get("iface") else None
            self.telemetry["network"] = net
        except Exception:
            pass
        finally:
            self._ping_busy = False

    def _refresh_core_temps(self):
        try:
            res = hw_sensors.read_per_core_temps()
            cores = res.get("cores") or []
            zones = res.get("acpi_zones") or []
            self.telemetry["cpu_core_temps"] = cores
            self.telemetry["cpu_acpi_zones"] = zones
            self.telemetry["cpu_temp_source"] = res.get("source")
            if self.telemetry.get("cpu_temp") is None:
                if cores:
                    v = int(round(max(c["temp_c"] for c in cores)))
                    if 0 < v <= 115:
                        self.telemetry["cpu_temp"] = v
                elif zones:
                    v = int(round(zones[0]["temp_c"]))
                    if 0 < v <= 115:
                        self.telemetry["cpu_temp"] = v
        except Exception:
            pass
        finally:
            self._core_temp_busy = False

    def _refresh_nvidia_smi(self):
        try:
            gpu_proc = subprocess.run(
                ["nvidia-smi", "--query-gpu=temperature.gpu,utilization.gpu,power.draw,clocks.gr,clocks.mem,memory.total,pcie.link.gen.current,pcie.link.width.current,power.limit,pstate", "--format=csv,noheader,nounits"],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                creationflags=CREATE_NO_WINDOW, timeout=2
            )
            if gpu_proc.returncode == 0 and gpu_proc.stdout:
                parts = [p.strip() for p in gpu_proc.stdout.strip().split(",")]
                native_fresh = (time.monotonic() - self._native_gpu_ts) < 2.5
                if len(parts) >= 3:
                    try:
                        if not native_fresh:
                            self.telemetry["gpu_temp"] = int(float(parts[0]))
                            self.telemetry["gpu_usage"] = int(float(parts[1]))
                            self.telemetry["gpu_power"] = f"{float(parts[2]):.1f}"
                    except Exception:
                        pass
                if len(parts) >= 5 and not native_fresh:
                    try:
                        g_clk = int(float(parts[3]))
                        m_clk = int(float(parts[4]))
                        self.telemetry["gpu_freq_mhz"] = g_clk
                        self.telemetry["gpu_mem_freq_mhz"] = m_clk if m_clk > 0 else None
                    except Exception:
                        pass
                if len(parts) >= 10:
                    def _num(x):
                        try:
                            return float(x)
                        except ValueError:
                            return None
                    vram = _num(parts[5])
                    gen, width = _num(parts[6]), _num(parts[7])
                    plim = _num(parts[8])
                    self.telemetry["gpu_vram_mb"] = int(vram) if vram else None
                    self.telemetry["gpu_pcie"] = f"PCIe Gen{int(gen)} x{int(width)}" if gen and width else None
                    self.telemetry["gpu_power_limit"] = f"{plim:.0f}" if plim else None
                    self.telemetry["gpu_pstate"] = parts[9] if parts[9].startswith("P") else None
        except FileNotFoundError:
            self._has_nvidia_smi = False
        except Exception:
            pass
        finally:
            self._nvidia_busy = False

    def _refresh_oem_fans(self):
        try:
            native_fresh = (time.monotonic() - self._native_cpu_ts) < 2.5
            if self.system_specs.get("is_hp", False):
                ok, out = self._run_cmd(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", self.fan_script, "-Mode", "query"])
                if ok and "CPU_TEMP=" in out:
                    for item in out.strip().splitlines()[-1].split("|"):
                        try:
                            k, v = item.strip().split("=", 1)
                            v = int(v)
                        except ValueError:
                            continue
                        if k == "CPU_TEMP" and 0 < v <= 115 and not native_fresh:
                            self.telemetry["cpu_temp"] = v
                        elif k == "FAN1_RPM" and v > 0:
                            self.telemetry["fan1_rpm"] = v
                        elif k == "FAN2_RPM" and v > 0:
                            self.telemetry["fan2_rpm"] = v
            elif self.system_specs.get("is_acer", False) and self._acer_wmi_ok:
                ok, out = self._run_cmd(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", self.acer_fan_script, "-Mode", "query"])
                if "NO_WMI:" in out:
                    self._acer_wmi_ok = False
                elif ok and "CPU_TEMP=" in out:
                    for item in out.strip().splitlines()[-1].split("|"):
                        try:
                            k, v = item.strip().split("=", 1)
                            v = int(v)
                        except ValueError:
                            continue
                        if k == "CPU_TEMP" and 0 < v <= 115 and not native_fresh:
                            self.telemetry["cpu_temp"] = v
                        elif k == "FAN1_RPM" and v > 0:
                            self.telemetry["fan1_rpm"] = v
                        elif k == "FAN2_RPM" and v > 0:
                            self.telemetry["fan2_rpm"] = v
            elif self._oem_wmi_ok and any(
                self.system_specs.get(k, False) for k in ("is_lenovo", "is_asus", "is_dell")
            ):
                oem_brand = (
                    "lenovo" if self.system_specs.get("is_lenovo")
                    else "asus" if self.system_specs.get("is_asus")
                    else "dell"
                )
                ok, out = self._run_cmd([
                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", self.oem_fan_script, "-Brand", oem_brand, "-Mode", "query",
                ])
                if "NO_WMI:" in out:
                    self._oem_wmi_ok = False
                    self.telemetry["fans_readable"] = False
                elif ok and "FAN1_RPM=" in out:
                    for item in out.strip().splitlines()[-1].split("|"):
                        try:
                            k, v = item.strip().split("=", 1)
                            v = int(v)
                        except ValueError:
                            continue
                        if k == "CPU_TEMP" and 0 < v <= 115 and not native_fresh:
                            self.telemetry["cpu_temp"] = v
                        elif k == "FAN1_RPM" and v > 0:
                            self.telemetry["fan1_rpm"] = v
                        elif k == "FAN2_RPM" and v > 0:
                            self.telemetry["fan2_rpm"] = v
            elif not native_fresh:
                ok, out = self._run_cmd(["powershell", "-NoProfile", "-Command",
                    "$t=Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | Select-Object -First 1; if($t){[int](($t.CurrentTemperature-2732)/10)}"])
                if ok and out.strip().lstrip("-").isdigit():
                    v = int(out.strip())
                    if 0 < v <= 115:
                        self.telemetry["cpu_temp"] = v
        except Exception:
            pass
        finally:
            self._oem_fan_busy = False

    def _load_ram_modules(self):
        info = hw_sensors.read_ram_modules()
        if info:
            self.ram_modules = info
            self.telemetry["ram_installed"] = info["installed_gb"]
            self.telemetry["ram_speed_mts"] = info["speed_mts"]
            self.system_specs["ram_gb"] = info["installed_gb"]
            self.system_specs["ram"] = f"{info['installed_gb']} GB" + (f" @ {info['speed_mts']} MT/s" if info["speed_mts"] else "")

    def _check_low_battery_alerts(self, devs: list[dict]) -> None:
        """Envía una notificación de Windows una sola vez cuando un periférico inalámbrico baja de 15%."""
        for dev in devs or []:
            dtype = dev.get("type")
            if dtype in ("battery", "laptop") or dev.get("plugged"):
                continue
            name = str(dev.get("name") or "").strip()
            if not name or "portátil" in name.lower():
                continue
            key = name.lower()
            pct = dev.get("percent")
            level = str(dev.get("level") or "")
            is_low = (isinstance(pct, (int, float)) and pct <= 15) or level in ("Baja", "Vacía")
            is_recovered = (isinstance(pct, (int, float)) and pct >= 30) or level in ("Media", "Llena")
            if is_recovered:
                self._low_battery_alerted.discard(key)
            elif is_low and key not in self._low_battery_alerted:
                self._low_battery_alerted.add(key)
                if _tray_ref is not None:
                    detail = f"Le queda {int(pct)}% de batería." if isinstance(pct, (int, float)) else f"Nivel de batería: {level}."
                    _tray_ref.notify(f"Batería baja: {name}", f"{detail} Conéctalo para cargarlo.")

    def _get_battery_devices(self) -> list[dict]:
        """
        Batería y periféricos conectados. Solo valores reales:
          - "percent": % informado por el dispositivo / Windows, o None si no lo informa.
          - "level": nivel aproximado que entrega XInput (Vacía/Baja/Media/Llena), si aplica.
        """
        devs = []

        def add(name, dtype, percent=None, plugged=False, status="Conectado", level=None):
            if any(d["name"].lower() == name.lower() for d in devs):
                return
            devs.append({"name": name, "type": dtype, "percent": percent, "level": level,
                         "plugged": plugged, "icon": dtype, "status": status})

        # 1. bateria interna (laptop) o alimentacion directa (sobremesa)
        if HAS_PSUTIL:
            try:
                bat = psutil.sensors_battery()
                if bat:
                    mfg = self.system_specs.get("manufacturer", "Laptop")
                    model_s = self.system_specs.get("model_short", "")
                    bname = f"Batería {mfg}" if not model_s else f"Batería {mfg} ({model_s})"
                    pct = int(round(bat.percent))
                    add(bname, "laptop", pct, bool(bat.power_plugged),
                        f"{pct}% • {'Cargando (AC)' if bat.power_plugged else 'En Batería'}")
                else:
                    add("Alimentación de Red AC", "desktop", None, True, "PC de Sobremesa (Directo AC)")
            except Exception:
                pass

        # 2. xinput: mandos xbox y compatibles (cable, 2.4 ghz o bluetooth).
        # xinput solo entrega un nivel (no un %): se muestra tal cual.
        xinput_levels = {0: "Vacía", 1: "Baja", 2: "Media", 3: "Llena"}
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"]:
            try:
                xi = ctypes.windll.LoadLibrary(dll)
                class XINPUT_STATE(ctypes.Structure):
                    _fields_ = [("dwPacketNumber", wintypes.DWORD), ("Gamepad", wintypes.BYTE * 12)]
                class XINPUT_BAT(ctypes.Structure):
                    _fields_ = [("BatteryType", wintypes.BYTE), ("BatteryLevel", wintypes.BYTE)]

                for i in range(4):
                    st = XINPUT_STATE()
                    if xi.XInputGetState(i, ctypes.byref(st)) != 0:
                        continue
                    level, wired = None, False
                    bat_info = XINPUT_BAT()
                    try:
                        if xi.XInputGetBatteryInformation(i, 0, ctypes.byref(bat_info)) == 0:
                            btype = bat_info.BatteryType & 0xFF
                            wired = (btype == 1)  # BATTERY_TYPE_WIRED
                            if btype in (2, 3):   # alcalina / NiMH: nivel real
                                level = xinput_levels.get(bat_info.BatteryLevel)
                    except Exception:
                        pass
                    if wired:
                        status = "Conectado por cable USB"
                    elif level:
                        status = f"Batería {level} • Inalámbrico"
                    else:
                        status = "Inalámbrico"
                    add(f"Mando Xbox / XInput #{i+1}", "gamepad", None, wired, status, level)
                break
            except Exception:
                pass

        # 3. bluetooth: dispositivos conectados con el % de bateria que informa windows
        bt_battery = {}
        try:
            for bt in hw_sensors.read_bluetooth_devices():
                name = bt["name"]
                nl = name.lower()
                if any(w in nl for w in ["controller", "dualsense", "dualshock", "gamepad", "xbox", "joystick"]):
                    dtype = "gamepad"
                elif any(w in nl for w in ["buds", "airpods", "headphone", "auricular", "headset", "soundcore", "redmi", "jbl", "sony wh", "sony wf"]):
                    dtype = "headphone"
                elif any(w in nl for w in ["mouse", "raton", "ratón"]):
                    dtype = "mouse"
                elif any(w in nl for w in ["keyboard", "teclado"]):
                    dtype = "keyboard"
                else:
                    dtype = "bluetooth"
                pct = bt["battery"]
                status = f"{pct}% Batería • Bluetooth" if pct is not None else "Conectado (Bluetooth)"
                # el dualsense no informa su bateria a windows: se lee de sus propios reportes
                if pct is None and dtype == "gamepad" and ("dualsense" in nl or "wireless controller" in nl):
                    ds = hw_sensors.read_dualsense_battery(force_full=dualsense_bridge.is_vigembus_installed())
                    if ds and ds.get("mode") == "full":
                        pct = ds["percent"]
                        status = f"{pct}% • " + ("Cargando" if ds["charging"] else "Carga completa" if ds["full"] else "Bluetooth")
                    elif ds:
                        status = "Conectado (Bluetooth)"
                bt_battery[nl] = pct
                add(name, dtype, pct, False, status)
        except Exception:
            pass

        # 4. winmm: mandos directinput (dualsense, dualshock, switch, receptores 2.4 ghz)
        try:
            winmm = ctypes.windll.winmm
            class JOYINFOEX(ctypes.Structure):
                _fields_ = [("dwSize", wintypes.DWORD), ("dwFlags", wintypes.DWORD), ("dwData", wintypes.DWORD * 11)]
            class JOYCAPSW(ctypes.Structure):
                _fields_ = [("wMid", wintypes.WORD), ("wPid", wintypes.WORD), ("szPname", wintypes.WCHAR * 32), ("wOther", wintypes.BYTE * 400)]

            for j in range(min(winmm.joyGetNumDevs(), 16)):
                info = JOYINFOEX()
                info.dwSize = ctypes.sizeof(JOYINFOEX)
                info.dwFlags = 255
                if winmm.joyGetPosEx(j, ctypes.byref(info)) == 0:
                    caps = JOYCAPSW()
                    winmm.joyGetDevCapsW(j, ctypes.byref(caps), ctypes.sizeof(caps))
                    pname = (caps.szPname or f"Mando #{j+1}").strip()
                    if "wireless controller" in pname.lower():
                        pname = "Mando Sony DualSense / Wireless Controller"
                    already = any(d["type"] == "gamepad" and (d["name"].lower() == pname.lower()
                                  or "xbox" in d["name"].lower() or "dualsense" in d["name"].lower()
                                  or "controller" in d["name"].lower()) for d in devs)
                    if not already:
                        add(pname, "gamepad", None, False, "Mando conectado")
        except Exception:
            pass

        # 5. perifericos usb (raton, teclado, auriculares, mandos, receptores 2.4 ghz).
        # deteccion generica por la clase de windows de cada dispositivo; nombre real del dispositivo.
        try:
            for usb in hw_sensors.read_usb_peripherals():
                # un mando ya detectado por xinput/winmm (con su nivel de bateria) no se repite
                if usb["type"] == "gamepad" and any(d["type"] == "gamepad" for d in devs):
                    continue
                conn = "Inalámbrico 2.4 GHz (receptor USB)" if usb["wireless"] else "Conectado por USB"
                pct = None
                if usb["wireless"] and "barracuda" in usb["name"].lower():
                    pct = hw_sensors.read_razer_headset_battery()
                    if pct is not None:
                        conn = f"{pct}% Batería • 2.4 GHz"
                add(usb["name"], usb["type"], pct, not usb["wireless"], conn)
        except Exception:
            pass

        # 6. auriculares activos como salida de audio (mmdevices): se asocia la bateria bluetooth si existe
        try:
            mm_base = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render"
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, mm_base, 0, winreg.KEY_READ) as mk:
                for i in range(winreg.QueryInfoKey(mk)[0]):
                    guid = winreg.EnumKey(mk, i)
                    try:
                        with winreg.OpenKey(mk, guid, 0, winreg.KEY_READ) as gk:
                            state, _ = winreg.QueryValueEx(gk, "DeviceState")
                            if state != 1:
                                continue
                            with winreg.OpenKey(gk, "Properties", 0, winreg.KEY_READ) as pk:
                                ep_name, _ = winreg.QueryValueEx(pk, "{a45c254e-df1c-4efd-8020-67d146a850e0},2")
                            ep_lower = ep_name.lower()
                            if not any(k in ep_lower for k in ["barracuda", "razer", "hyperx", "headset", "audífono", "auricular", "headphone", "buds", "airpods", "redmi", "soundcore"]):
                                continue
                            if any(d["name"].lower() in ep_lower or ep_lower in d["name"].lower() for d in devs):
                                continue
                            pct = next((v for n, v in bt_battery.items() if n in ep_lower or ep_lower in n), None)
                            conn = "2.4 GHz" if any(x in ep_lower for x in ["2.4", "barracuda", "hyperx", "wireless"]) else "Audio activo"
                            status = f"{pct}% Batería • {conn}" if pct is not None else f"Conectado ({conn})"
                            add(ep_name, "headphone", pct, False, status)
                    except Exception:
                        pass
        except Exception:
            pass

        return devs

    # informe de ventiladores para ajustar el soporte de modelos que no se leen
    def diagnose_fans(self) -> dict:
        specs = self.system_specs or {}
        report = {
            "version": APP_VERSION,
            "modelo": specs.get("model"),
            "marca_detectada": specs.get("manufacturer"),
            "ventiladores_soportados": bool(specs.get("fans_supported")),
            "rpm_actuales": {"cpu": self.telemetry.get("fan1_rpm"), "gpu": self.telemetry.get("fan2_rpm")},
            "es_admin": is_admin(),
            "registro_windows": specs.get("registry_brand"),
            "marca_modificada_en_registro": bool(specs.get("brand_spoofed")),
        }
        script = None
        if specs.get("is_acer"):
            script = self.acer_fan_script
            report["acer_wmi_activo"] = self._acer_wmi_ok
        elif specs.get("is_hp"):
            script = self.fan_script
        if script:
            mode = "diag" if script == self.acer_fan_script else "query"
            ok, out = self._run_cmd(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, "-Mode", mode])
            try:
                report["bios"] = json.loads(out)
            except ValueError:
                report["bios"] = out[-2000:]
        report["registro"] = fan_log.tail(60)
        return report

    def _run_cmd(self, args: list[str]) -> tuple[bool, str]:
        try:
            res = subprocess.run(
                args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, text=True, creationflags=CREATE_NO_WINDOW, timeout=8
            )
            out = res.stdout.strip() or res.stderr.strip()
            info = _fan_script_info(args)
            if info:
                fan_log.add(info[0], info[1], res.returncode == 0, out)
            return (res.returncode == 0, out)
        except Exception as e:
            info = _fan_script_info(args)
            if info:
                fan_log.add(info[0], info[1], False, str(e))
            return (False, str(e))

    def _monitor_loop(self):
        tick = 0
        while self.running:
            try:
                # 1. ram exacta y almacenamiento
                if HAS_PSUTIL:
                    mem = psutil.virtual_memory()
                    total_gb = mem.total / (1024**3)
                    available_gb = mem.available / (1024**3)
                    used_gb = (mem.total - mem.available) / (1024**3)
                    ram_pct = int(((mem.total - mem.available) / mem.total) * 100)

                    # capacidad instalada real (modulos fisicos via wmi); si aun no esta, la visible del sistema
                    inst_gb = self.ram_modules["installed_gb"] if self.ram_modules else int(round(total_gb))


                    self.telemetry["ram_pct"] = ram_pct
                    # bateria del portatil para avisar en el hud si se juega desenchufado
                    try:
                        bat = psutil.sensors_battery()
                        self.telemetry["battery_pct"] = int(round(bat.percent)) if bat else None
                        self.telemetry["on_battery"] = bool(bat) and not bat.power_plugged
                    except Exception:
                        self.telemetry["battery_pct"] = None
                    self.telemetry["ram_used"] = f"{used_gb:.1f}"
                    self.telemetry["ram_total"] = f"{total_gb:.1f}"
                    self.telemetry["ram_free"] = f"{available_gb:.1f}"
                    self.telemetry["ram_installed"] = inst_gb

                    # almacenamiento total cada 5s
                    if tick % 10 == 0 or self.telemetry.get("disk_total_gb") is None:
                        try:
                            d_tot = 0
                            d_used = 0
                            for p in psutil.disk_partitions(all=False):
                                if "fixed" in p.opts.lower() or p.fstype:
                                    try:
                                        u = psutil.disk_usage(p.mountpoint)
                                        d_tot += u.total
                                        d_used += u.used
                                    except Exception:
                                        pass
                            if d_tot > 0:
                                self.telemetry["disk_used_gb"] = f"{d_used / (1024**3):.1f}"
                                self.telemetry["disk_total_gb"] = f"{d_tot / (1024**3):.0f}"
                                self.telemetry["disk_pct"] = int((d_used / d_tot) * 100)
                        except Exception:
                            pass

                    # 2. cpu (uso global y por hilo logico)
                    c_usage = int(psutil.cpu_percent(interval=None))
                    self.telemetry["cpu_usage"] = c_usage
                    per_cpu = psutil.cpu_percent(interval=None, percpu=True)
                    if per_cpu:
                        self.telemetry["cpu_per_core"] = [round(float(v), 1) for v in per_cpu]

                    # 2b. uso de red en tiempo real cada 1s (tick % 2 == 0)
                    if tick % 2 == 0:
                        try:
                            net_io = psutil.net_io_counters(pernic=True)
                            net_stats = psutil.net_if_stats()
                            net_addrs = psutil.net_if_addrs()
                            primary = select_primary_net_iface(net_stats, net_addrs, net_io)
                            if primary and primary["name"] in net_io:
                                iface = primary["name"]
                                io = net_io[iface]
                                now_ts = time.monotonic()
                                rx_bps = 0
                                tx_bps = 0
                                if self._net_prev and self._net_prev[3] == iface:
                                    dt = now_ts - self._net_prev[0]
                                    if dt > 0.1:
                                        rx_bps = max(0, int((io.bytes_recv - self._net_prev[1]) / dt))
                                        tx_bps = max(0, int((io.bytes_sent - self._net_prev[2]) / dt))
                                self._net_prev = (now_ts, io.bytes_recv, io.bytes_sent, iface)
                                self.telemetry["network"] = {
                                    "iface": iface,
                                    "link_mbps": primary["link_mbps"],
                                    "ipv4": primary["ipv4"],
                                    "rx_bps": rx_bps,
                                    "tx_bps": tx_bps,
                                    "rx_total_mb": round(io.bytes_recv / (1024 * 1024), 1),
                                    "tx_total_mb": round(io.bytes_sent / (1024 * 1024), 1),
                                    "ping_ms": self._ping_ms,
                                }
                            else:
                                self._net_prev = None
                                self.telemetry["network"] = {
                                    "iface": None, "link_mbps": None, "ipv4": None,
                                    "rx_bps": 0, "tx_bps": 0, "rx_total_mb": 0.0, "tx_total_mb": 0.0,
                                    "ping_ms": None,
                                }
                        except Exception:
                            pass

                # 2c. lectura nativa pawnio / librehardwaremonitor en tiempo real cada 500ms (estilo hwmonitor)
                try:
                    native = hw_sensors.read_native_cpu_sensors()
                    if native:
                        if native.get("cores"):
                            self.telemetry["cpu_core_temps"] = native["cores"]
                            self.telemetry["cpu_temp_source"] = native["source"]
                        pkg = native.get("package_c")
                        if pkg is None and native.get("cores"):
                            pkg = max(c["temp_c"] for c in native["cores"])
                        if pkg is not None and 0 < pkg <= 125:
                            self.telemetry["cpu_temp"] = int(round(pkg))
                            self._native_cpu_ts = time.monotonic()
                        if native.get("vcore_mv") is not None:
                            self.telemetry["cpu_volt_mv"] = native["vcore_mv"]
                        self.telemetry["cpu_power_w"] = native.get("cpu_power_w")
                        ngpu = native.get("gpu") or {}
                        self.telemetry["gpu_hotspot"] = ngpu.get("hotspot")
                        self.telemetry["gpu_vram_used_mb"] = ngpu.get("vram_used_mb")
                        self.telemetry["gpu_vram_total_mb"] = ngpu.get("vram_total_mb")
                        if ngpu:
                            if ngpu.get("temp") is not None:
                                self.telemetry["gpu_temp"] = ngpu["temp"]
                                self._native_gpu_ts = time.monotonic()
                            if ngpu.get("usage") is not None:
                                self.telemetry["gpu_usage"] = ngpu["usage"]
                            if ngpu.get("freq_mhz") is not None:
                                self.telemetry["gpu_freq_mhz"] = ngpu["freq_mhz"]
                            if ngpu.get("mem_freq_mhz") is not None:
                                self.telemetry["gpu_mem_freq_mhz"] = ngpu["mem_freq_mhz"]
                            if ngpu.get("power_w") is not None:
                                self.telemetry["gpu_power"] = ngpu["power_w"]
                        nfans = native.get("fans") or []
                        if nfans:
                            if self.telemetry.get("fan1_rpm") is None and len(nfans) >= 1:
                                self.telemetry["fan1_rpm"] = nfans[0]
                            if self.telemetry.get("fan2_rpm") is None and len(nfans) >= 2:
                                self.telemetry["fan2_rpm"] = nfans[1]
                            self.telemetry["fans_readable"] = True
                    if not (native and native.get("cores")) and tick % 2 == 0:
                        shm_cores, shm_src = hw_sensors.read_shm_core_temps()
                        if shm_cores:
                            self.telemetry["cpu_core_temps"] = shm_cores
                            self.telemetry["cpu_temp_source"] = shm_src
                except Exception:
                    pass
                if tick % 10 == 0:
                    self.telemetry["cpu_msr_status"] = {
                        "pawnio_installed": hw_sensors.is_pawnio_installed(),
                        "is_admin": hw_sensors.is_admin(),
                    }
                if tick % 12 == 0 and not self._ping_busy:
                    self._ping_busy = True
                    threading.Thread(target=self._refresh_ping, daemon=True).start()
                if tick % 10 == 0 and not self._core_temp_busy:
                    self._core_temp_busy = True
                    threading.Thread(target=self._refresh_core_temps, daemon=True).start()
                if tick % 4 == 0 and auto_hz is not None:
                    auto_hz.tick()
                # contadores de windows: frecuencia efectiva de cpu (incluye turbo) y memoria en cache
                counters = self._counters.read()
                if counters["cached_bytes"] is not None:
                    self.telemetry["ram_cached"] = f"{counters['cached_bytes'] / (1024**3):.1f}"
                live_mhz = counters["cpu_mhz"]
                if live_mhz is None and HAS_PSUTIL:
                    freq = psutil.cpu_freq()
                    live_mhz = int(freq.current) if freq and freq.current > 0 else None
                self.telemetry["cpu_freq_mhz"] = live_mhz
                self.telemetry["cpu_freq"] = f"{live_mhz / 1000.0:.2f}" if live_mhz else None
                # respaldo universal wddm gpu (intel iris/uhd, amd radeon o si falla nvidia-smi)
                if not self._has_nvidia_smi:
                    if counters.get("gpu_usage_pct") is not None:
                        self.telemetry["gpu_usage"] = counters["gpu_usage_pct"]
                    if counters.get("gpu_vram_mb") is not None and self.telemetry.get("gpu_vram_mb") is None:
                        self.telemetry["gpu_vram_mb"] = counters["gpu_vram_mb"]

                # 3. gpu nvidia en segundo plano (10s si lhm ya lee la gpu, 2s si es respaldo)
                gpu_interval = 20 if (time.monotonic() - self._native_gpu_ts) < 12.0 else 4
                if tick % gpu_interval == 0 and self._has_nvidia_smi and not self._nvidia_busy:
                    self._nvidia_busy = True
                    threading.Thread(target=self._refresh_nvidia_smi, daemon=True).start()

                # voltaje real del nucleo gpu (si el driver nvidia lo expone) cada 8s
                if tick % 16 == 0 and self._has_nvidia_smi:
                    self.telemetry["gpu_volt_mv"] = hw_sensors.read_nvidia_voltage_mv()

                # 4. telemetria bios hp / acer / oem wmi (rpm & respaldo temp) cada 5s (3s en manual)
                fan_interval = 6 if self.current_profile == "MANUAL" else 10
                if tick % fan_interval == 0 and not self._oem_fan_busy:
                    self._oem_fan_busy = True
                    threading.Thread(target=self._refresh_oem_fans, daemon=True).start()


                # 5. calculo de diagnostico e inteligencia de hardware (health score)
                c_temp = self.telemetry.get("cpu_temp") or 0
                g_temp = self.telemetry.get("gpu_temp") or 0
                r_pct = self.telemetry.get("ram_pct") or 0

                health = 100
                if c_temp > 85: health -= 25
                elif c_temp > 75: health -= 12
                elif c_temp > 65: health -= 5

                if g_temp > 80: health -= 20
                elif g_temp > 70: health -= 10

                if r_pct > 85: health -= 15
                elif r_pct > 70: health -= 5

                self.telemetry["health_score"] = max(45, health)
                self.telemetry["health_status"] = "ÓPTIMO" if health >= 85 else "MODERADO" if health >= 70 else "ELEVADO"

                # 6. deteccion de dispositivos y mandos (2.4ghz y bluetooth) cada 5s
                if tick % 10 == 0:
                    devs = self._get_battery_devices()
                    self.telemetry["battery_devices"] = devs
                    self._check_low_battery_alerts(devs)
                    self.telemetry["mic_muted"] = is_default_mic_muted()

                # si esta activo el laboratorio de tuning manual, interpolar la curva de 8 puntos en vivo
                manual_cfg = getattr(self, "manual_config", None)
                if self.current_profile == "MANUAL" and manual_cfg:
                    curve_temps = [30, 49, 57, 62, 70, 80, 90, 100]
                    cpu_curve = manual_cfg.get("fan_curve") or [10, 16, 23, 29, 34, 39, 55, 67]
                    gpu_curve = manual_cfg.get("gpu_fan_curve") or cpu_curve
                    c_t = self.telemetry.get("cpu_temp")
                    g_t = self.telemetry.get("gpu_temp")
                    if c_t is None:
                        c_t = g_t if g_t is not None else 0
                    if g_t is None:
                        g_t = c_t

                    def _interp_curve(temp_val, curve_pts):
                        if not curve_pts or len(curve_pts) < 8:
                            return 45
                        if temp_val <= curve_temps[0]:
                            return int(curve_pts[0])
                        if temp_val >= curve_temps[-1]:
                            return int(curve_pts[-1])
                        for idx in range(len(curve_temps) - 1):
                            t0, t1 = curve_temps[idx], curve_temps[idx + 1]
                            if t0 <= temp_val <= t1:
                                ratio = (temp_val - t0) / float(max(1, t1 - t0))
                                return int(curve_pts[idx] + ratio * (curve_pts[idx + 1] - curve_pts[idx]))
                        return 50

                    target_cpu_fan_pct = _interp_curve(c_t, cpu_curve)
                    target_gpu_fan_pct = _interp_curve(g_t, gpu_curve)
                    # objetivo de la curva (las rpm mostradas siguen siendo las leidas del bios)
                    self.telemetry["fan_target_pct"] = max(target_cpu_fan_pct, target_gpu_fan_pct)

                    # conmutar turbina fisica wmi cada 3s si la curva exige >= 75% (o curva manual directa en acer nitro)
                    if tick % 6 == 0:
                        if self.system_specs.get("is_acer", False) and self._acer_wmi_ok:
                            pair = (target_cpu_fan_pct, target_gpu_fan_pct)
                            if pair != self._acer_last_manual:
                                ok, out = self._run_cmd([
                                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                                    "-File", self.acer_fan_script, "-Mode", "manual",
                                    "-CpuPct", str(target_cpu_fan_pct), "-GpuPct", str(target_gpu_fan_pct),
                                ])
                                if "NO_WMI:" in out:
                                    self._acer_wmi_ok = False
                                elif ok:
                                    self._acer_last_manual = pair
                                    self.fan_mode = f"MANUAL ({max(pair)}% Nitro)"
                        else:
                            want_max = max(target_cpu_fan_pct, target_gpu_fan_pct) >= 75
                            if want_max and "TURBO" not in self.fan_mode:
                                self.set_fan("max")
                            elif not want_max and "TURBO" in self.fan_mode:
                                self.set_fan("auto")
                else:
                    self._acer_last_manual = None
                    self.telemetry["fan_target_pct"] = None

                self.telemetry["current_profile"] = self.current_profile
                self.telemetry["fan_mode"] = self.fan_mode
            except Exception:
                pass
            # el contador siempre avanza (antes, una excepcion lo dejaba fijo y el ciclo se repetia fallando)
            tick += 1
            time.sleep(0.5)

    def set_fan(self, mode: str) -> bool:
        if mode not in ("max", "auto", "cool"):
            mode = "auto"
        self._acer_last_manual = None
        if getattr(self, "system_specs", {}).get("is_hp", False):
            ok, out = self._run_cmd(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", self.fan_script, "-Mode", mode])
            if mode == "max":
                self.fan_mode = "TURBO (100%)"
            else:
                self.fan_mode = "AUTO"
            return ok
        elif getattr(self, "system_specs", {}).get("is_acer", False) and self._acer_wmi_ok:
            ok, out = self._run_cmd(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", self.acer_fan_script, "-Mode", mode])
            if "NO_WMI:" in out:
                self._acer_wmi_ok = False
            elif ok and "OK:" in out:
                if mode == "max":
                    self.fan_mode = "TURBO (100% Nitro)"
                    self.set_scheme("high")
                    self.set_cpu_limit(100)
                    self.set_turbo(2)
                else:
                    self.fan_mode = "AUTO (Nitro)"
                return True
        elif self._oem_wmi_ok and any(
            getattr(self, "system_specs", {}).get(k, False) for k in ("is_lenovo", "is_asus", "is_dell")
        ):
            oem_brand = (
                "lenovo" if self.system_specs.get("is_lenovo")
                else "asus" if self.system_specs.get("is_asus")
                else "dell"
            )
            ok, out = self._run_cmd([
                "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                "-File", self.oem_fan_script, "-Brand", oem_brand, "-Mode", mode,
            ])
            if "NO_WMI:" in out:
                self._oem_wmi_ok = False
            elif ok and "OK:" in out:
                tag = oem_brand.upper()
                if mode == "max":
                    self.fan_mode = f"TURBO ({tag})"
                    self.set_scheme("high")
                    self.set_cpu_limit(100)
                    self.set_turbo(2)
                elif mode == "cool":
                    self.fan_mode = f"SILENCIOSO ({tag})"
                else:
                    self.fan_mode = f"AUTO ({tag})"
                return True
        if mode == "max":
            self.fan_mode = "TURBO (Universal)"
            self.set_scheme("high")
            self.set_cpu_limit(100)
            self.set_turbo(2)
        else:
            self.fan_mode = "AUTO (Universal)"
            self.set_scheme("balanced")
            self.set_cpu_limit(95)
            self.set_turbo(2)
        return True

    def set_cpu_limit(self, max_pct: int) -> bool:
        val = str(max(50, min(100, max_pct)))
        self._run_cmd(["powercfg", "/setacvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MAX, val])
        self._run_cmd(["powercfg", "/setdcvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MAX, val])
        self._run_cmd(["powercfg", "/setactive", "SCHEME_CURRENT"])
        return True

    def set_turbo(self, turbo_val: int) -> bool:
        # perfboostmode de windows: 0=desactivado 1=activado 2=agresivo 3=eficiente 4=eficiente agresivo
        # (antes cualquier valor distinto de 2 apagaba turbo boost, incluido el modo 3 del laboratorio manual)
        try:
            turbo_val = int(turbo_val)
        except (TypeError, ValueError):
            turbo_val = 2
        val = str(turbo_val if turbo_val in (0, 1, 2, 3, 4) else 2)
        self._run_cmd(["powercfg", "/setacvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.TURBO_BOOST, val])
        self._run_cmd(["powercfg", "/setdcvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.TURBO_BOOST, val])
        self._run_cmd(["powercfg", "/setactive", "SCHEME_CURRENT"])
        return True

    def set_scheme(self, scheme_name: str) -> bool:
        if scheme_name == "saver":
            set_windows_power_overlay(DefaultGUIDs.OVERLAY_SAVER)
            self._run_cmd(["powercfg", "/setactive", DefaultGUIDs.SAVER])
        elif scheme_name == "high":
            set_windows_power_overlay(DefaultGUIDs.OVERLAY_HIGH_PERF)
            self._run_cmd(["powercfg", "/setactive", DefaultGUIDs.HIGH_PERF])
        else:
            set_windows_power_overlay(DefaultGUIDs.OVERLAY_BALANCED)
            self._run_cmd(["powercfg", "/setactive", DefaultGUIDs.BALANCED])
        return True

    def clean_ram(self) -> dict:
        """Libera la memoria en caché y reduce el working set de los procesos."""
        try:
            mem_before = psutil.virtual_memory().available if HAS_PSUTIL else 0
            handle = ctypes.windll.kernel32.GetCurrentProcess()
            ctypes.windll.psapi.EmptyWorkingSet(handle)
            # tambien vaciar procesos accesibles
            if HAS_PSUTIL:
                for proc in psutil.process_iter(['pid', 'name']):
                    try:
                        p_handle = ctypes.windll.kernel32.OpenProcess(0x1F0FFF, False, proc.info['pid'])
                        if p_handle:
                            ctypes.windll.psapi.EmptyWorkingSet(p_handle)
                            ctypes.windll.kernel32.CloseHandle(p_handle)
                    except Exception:
                        pass
                mem_after = psutil.virtual_memory().available
                freed_mb = max(0, int((mem_after - mem_before) / (1024**2)))
            else:
                freed_mb = 0
            return {"status": "ok", "freed_mb": freed_mb}
        except Exception as e:
            return {"status": "error", "message": str(e), "freed_mb": 0}

    def set_profile(self, profile: str) -> bool:
        self.current_profile = profile
        if profile == "ECO":
            self.set_scheme("balanced")
            self._set_cpu(min_pct=5, max_pct=60, boost=0)
            self.set_fan("cool")
        elif profile == "SILENT":
            self.set_scheme("balanced")
            self._set_cpu(min_pct=5, max_pct=80, boost=0)
            self.set_fan("auto")
        elif profile == "DEFAULT":
            self.set_scheme("balanced")
            self._set_cpu(min_pct=5, max_pct=100, boost=2)
            self.set_fan("auto")
        elif profile == "PERFORMANCE":
            self.set_scheme("high")
            self._set_cpu(min_pct=100, max_pct=100, boost=2)
            self.set_fan("max")
        return True

    def _set_cpu(self, min_pct: int, max_pct: int, boost: int):
        self._run_cmd(["powercfg", "/setacvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MAX, str(max_pct)])
        self._run_cmd(["powercfg", "/setdcvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MAX, str(max_pct)])
        self._run_cmd(["powercfg", "/setacvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MIN, str(min_pct)])
        self._run_cmd(["powercfg", "/setdcvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.THROTTLE_MIN, str(min_pct)])
        self._run_cmd(["powercfg", "/setacvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.TURBO_BOOST, str(boost)])
        self._run_cmd(["powercfg", "/setdcvalueindex", "SCHEME_CURRENT", DefaultGUIDs.SUBGROUP_PROC, DefaultGUIDs.TURBO_BOOST, str(boost)])
        self._run_cmd(["powercfg", "/setactive", "SCHEME_CURRENT"])


# en modo prueba (tests automaticos) o cli no se inicia el gestor de hardware real
manager = None if (os.environ.get("VORTEXCORE_TEST_MODE") == "1" or _CLI_MODE) else VortexCoreManager()
# overlay en juego con fps de presentmon
# aviso e instalacion automatica de nuevas versiones publicadas en github
update_checker = updater.UpdateChecker(
    APP_VERSION,
    on_auto_install=launch_update_installer if getattr(sys, "frozen", False) else None,
    specs=manager.system_specs if manager is not None else None,
)
fps_mon = fps_monitor.FpsMonitor(fps_monitor.find_presentmon(get_app_dir()))
# consumo de red por app y ping al servidor del juego (se enciende solo cuando se consulta)
net_mon = net_monitor.NetMonitor(ping_func=hw_sensors.measure_ping_ms, prefer_game=fps_mon.recent_game)
# modo juego: rendimiento automatico mientras hay un juego en primer plano
gamemode = None if manager is None else game_mode.GameMode(
    get_profile=lambda: manager.current_profile,
    set_profile=manager.set_profile,
    get_snapshot=fps_mon.snapshot,
    is_manual=lambda: manager.current_profile == "MANUAL",
    fps_start=lambda: fps_mon.start("gamemode"),
    fps_stop=lambda: fps_mon.stop("gamemode"))
overlay = None if manager is None else game_overlay.GameOverlay(
    lambda: manager.telemetry, fps_mon, get_net=net_mon.snapshot)
auto_hz = None if manager is None else display_manager.AutoHzWatcher()
ds_bridge = None if manager is None else dualsense_bridge.DualSenseBridge(enabled=True)
_tray_ref = None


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
        if host not in ALLOWED_HOSTS:
            return False
        # anti csrf: los navegadores envian origin en peticiones entre sitios
        origin = self.headers.get("Origin")
        if origin is not None and origin.lower() not in ALLOWED_ORIGINS:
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
            if (self.headers.get("Host") or "").strip().lower() not in ALLOWED_HOSTS:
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
            self._send_json(manager.telemetry)
        elif path == "/api/specs":
            self._send_json(manager.system_specs)
        elif path == "/api/hardware_diagnose":
            self._send_json(diagnose_hardware_health(manager))
        elif path == "/api/fans/diagnose":
            self._send_json(manager.diagnose_fans())
        elif path == "/api/startup/apps":
            self._send_json({"apps": get_startup_apps()})
        elif path == "/api/debloat/apps":
            self._send_json({"apps": get_installed_debloat_apps()})
        elif path == "/api/autostart":
            self._send_json({"enabled": is_autostart_enabled()})
        elif path == "/api/overlay":
            self._send_json(overlay.get_config())
        elif path == "/api/update":
            self._send_json(update_checker.get_state())
        elif path == "/api/gamemode":
            self._send_json(gamemode.state())
        elif path == "/api/peripherals":
            st = ds_bridge.status() if ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**peripherals_cfg, **st})
        elif path == "/api/gamepad/live":
            st = ds_bridge.get_live_state() if ds_bridge is not None else {"bridge_active": False, "live": None}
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
            self._send_json(net_mon.snapshot())
        elif path == "/api/network/status":
            iface = (manager.telemetry.get("network") or {}).get("iface")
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
            manager.set_profile(prof)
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

            manager.current_profile = "MANUAL"
            manager.manual_config = {
                "spl": spl, "sppt": sppt, "fppt": fppt,
                "gpu_base": gpu_base, "gpu_mem": gpu_mem,
                "gpu_boost": gpu_boost, "gpu_temp": gpu_temp,
                "gpu_tgp": gpu_tgp,
                "fan_curve": fan_curve,
                "gpu_fan_curve": gpu_fan_curve
            }

            # 1. cpu: mapear spl (15w..65w) a limite de procesador en windows (procthrottlemax)
            cpu_pct = min(100, max(55, int(50 + ((spl - 15) / 50.0) * 50)))
            manager.set_cpu_limit(cpu_pct)

            # 2. cpu: mapear sppt/fppt a modo turbo boost (0=off <42w, 3=eficiente 42..64w, 2=agresivo >=65w)
            if fppt < 42:
                manager.set_turbo(0)
                manager.set_scheme("saver")
            elif fppt < 65:
                manager.set_turbo(3)
                manager.set_scheme("balanced")
            else:
                manager.set_turbo(2)
                manager.set_scheme("high")

            # 3. gpu nvidia: aplicar limite tgp (watts) y thermal target (°c) mediante nvidia-smi
            # (el driver ademas rechaza valores fuera del rango que admite la tarjeta)
            try:
                subprocess.Popen(
                    ["nvidia-smi", "-pl", str(gpu_tgp)],
                    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW
                )
                subprocess.Popen(
                    ["nvidia-smi", "-gtt", str(gpu_temp)],
                    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL, creationflags=CREATE_NO_WINDOW
                )
            except Exception:
                pass

            # 4. ventiladores: evaluar curva de 8 puntos de inmediato
            c_temp = manager.telemetry.get("cpu_temp") or 0
            if isinstance(fan_curve, list) and len(fan_curve) >= 6:
                high_curve = any(int(v) >= 75 for v in fan_curve[4:]) and c_temp >= 60
                manager.set_fan("max" if high_curve else "auto")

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
            manager.set_fan(mode)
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
            manager.set_cpu_limit(max_pct)
            self._send_json({"status": "ok", "cpu_limit": max_pct})
        elif self.path == "/api/set_turbo":
            turbo = _clamp_int(data.get("turbo"), 0, 4, 2)
            manager.set_turbo(turbo)
            self._send_json({"status": "ok", "turbo": turbo})
        elif self.path == "/api/set_scheme":
            scheme = str(data.get("scheme", "balanced")).lower()
            if scheme not in ("saver", "balanced", "high"):
                scheme = "balanced"
            manager.set_scheme(scheme)
            self._send_json({"status": "ok", "scheme": scheme})
        elif self.path == "/api/clean_ram":
            res = manager.clean_ram()
            self._send_json({"status": "ok", "cleaned": res})
        elif self.path == "/api/hardware_apply_optimizations":
            # aplica exactamente las recomendaciones que muestra el diagnostico (sin cambios ocultos)
            actions = {r["action"] for r in diagnose_hardware_health(manager)["recommendations"]}
            done = []
            if "clean_ram" in actions:
                freed = (manager.clean_ram() or {}).get("freed_mb")
                done.append(f"RAM liberada ({freed} MB)" if isinstance(freed, (int, float)) else "RAM liberada")
            if "limit_cpu" in actions:
                manager.set_cpu_limit(95)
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
            self._send_json(overlay.update_config(data))
        elif self.path == "/api/gamemode":
            self._send_json(gamemode.set_enabled(bool(data.get("enabled"))))
        elif self.path == "/api/peripherals":
            if "dualsense_battery" in data:
                peripherals_cfg["dualsense_battery"] = bool(data["dualsense_battery"])
                save_peripherals_config(peripherals_cfg)
                if ds_bridge is not None:
                    ds_bridge.set_enabled(peripherals_cfg["dualsense_battery"])
            if ds_bridge is not None and any(k in data for k in ("mode", "deadzone", "led_color", "led_brightness", "rainbow_speed", "player_leds", "curve", "hair_triggers", "invert_y", "touchpad_mouse", "mic_mute", "idle_timeout", "power_save", "rumble_enabled", "rumble_intensity", "trigger_l2_mode", "trigger_r2_mode", "trigger_force", "dsx_udp_enabled")):
                ds_bridge.set_config(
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
            st = ds_bridge.status() if ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**peripherals_cfg, **st})
        elif self.path == "/api/gamepad/rumble":
            ok = False
            if ds_bridge is not None:
                threading.Thread(target=ds_bridge.test_rumble, daemon=True).start()
                ok = True
            self._send_json({"status": "ok" if ok else "error"})
        elif self.path == "/api/install_vigem":
            res = dualsense_bridge.install_vigembus()
            if res.get("status") == "ok" and res.get("installed"):
                peripherals_cfg["dualsense_battery"] = True
                save_peripherals_config(peripherals_cfg)
                if ds_bridge is not None:
                    ds_bridge.set_enabled(True)
            code = 200 if res.get("status") == "ok" else (403 if res.get("needs_admin") else 500)
            st = ds_bridge.status() if ds_bridge is not None else {"vigem_installed": dualsense_bridge.is_vigembus_installed(), "bridge_active": False}
            self._send_json({**res, **peripherals_cfg, **st}, code=code)
        elif self.path == "/api/fans/report":
            action = str(data.get("action", "")).lower()
            report = manager.diagnose_fans()
            if action == "save":
                name = f"VortexCore-informe-ventiladores-{time.strftime('%Y%m%d-%H%M')}.txt"
                dest = os.path.join(desktop_dir(), name)
                try:
                    with open(dest, "w", encoding="utf-8") as f:
                        f.write(fan_report_text(report))
                    subprocess.Popen(["explorer", "/select,", dest], creationflags=CREATE_NO_WINDOW)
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
                self._send_json(update_checker.check())
            elif action == "dismiss":
                self._send_json(update_checker.dismiss())
            elif action == "auto_update":
                self._send_json(update_checker.set_auto_update(bool(data.get("enabled", True))))
            elif action == "install":
                if not getattr(sys, "frozen", False):
                    self._send_json({"status": "error", "message": "La actualización automática solo funciona en la versión instalada."}, code=400)
                else:
                    self._send_json(update_checker.start_install(launch_update_installer))
            elif action == "open":
                # solo abre paginas del repositorio oficial en el navegador
                st = update_checker.get_state()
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
                subprocess.Popen(["control", "mmsys.cpl", "sounds"], creationflags=CREATE_NO_WINDOW)
            except Exception:
                try:
                    subprocess.Popen(["start", "ms-settings:sound"], shell=True)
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
                        subprocess.Popen([cfg_exe], cwd=APO_BASE_DIR)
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
            manager.telemetry["cpu_msr_status"] = {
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
                subprocess.Popen(["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-Command", ps],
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
            iface = (manager.telemetry.get("network") or {}).get("iface")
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
            if auto_hz is not None:
                cfg = auto_hz.reload(data)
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
            if _tray_ref is not None:
                _tray_ref.set_temp_icon(enabled)
            else:
                save_tray_config({"temp_icon": enabled})
            self._send_json({"status": "ok", "temp_icon": enabled})
        elif self.path == "/api/audio_devices/default":
            dev_id = str(data.get("id", "")).strip()
            ok = audio_devices.set_default_output_device(dev_id)
            self._send_json({"status": "ok" if ok else "error", "id": dev_id}, code=200 if ok else 400)
        elif self.path == "/api/focus_window":
            launch_or_focus_window()
            self._send_json({"status": "ok", "action": "focused"})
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



if __name__ == "__main__":
    if "--set-autostart" in sys.argv:
        _idx = sys.argv.index("--set-autostart")
        _val = sys.argv[_idx + 1].lower() if len(sys.argv) > _idx + 1 else "on"
        sys.exit(0 if set_autostart(_val in ("on", "1", "true", "yes")) else 1)
    if "--setup-apo" in sys.argv:
        if not get_apo_status()["installed"]:
            install_equalizer_apo()
        sys.exit(0)
    if "--setup-vigem" in sys.argv:
        if not dualsense_bridge.is_vigembus_installed():
            dualsense_bridge.install_vigembus()
        sys.exit(0)

    # 1. guardia de instancia unica (evita abrir ventanas duplicadas)
    check_and_focus_existing_instance()

    # 2. asignar identidad nativa en barra de tareas de windows (appusermodelid)
    try:
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("Faundezz21.VortexCoreHub.Suite.7.8")
    except Exception:
        pass

    if not is_admin():
        request_admin_elevation()

    # servidor multihilo: una peticion lenta (debloat, apps de inicio) ya no congela la telemetria
    ThreadingHTTPServer.daemon_threads = True
    ThreadingHTTPServer.request_queue_size = 64
    ThreadingHTTPServer.allow_reuse_address = False  # en Windows permitiría dos instancias en el mismo puerto
    try:
        server = ThreadingHTTPServer(("127.0.0.1", PORT), VortexHttpHandler)
    except OSError:
        # puerto ocupado: probablemente otra instancia arrancando; intentar enfocarla y salir
        check_and_focus_existing_instance()
        try:
            ctypes.windll.user32.MessageBoxW(
                None,
                f"VortexCore Hub no pudo iniciar: el puerto {PORT} está en uso por otro programa.",
                "VortexCore Hub", 0x10)
        except Exception:
            pass
        sys.exit(1)
    threading.Thread(target=server.serve_forever, daemon=True).start()

    # migrar auto-inicio de versiones anteriores (run / carpeta inicio) a tarea programada
    if is_admin():
        threading.Thread(target=migrate_legacy_autostart, daemon=True).start()

    print("=====================================================")
    print("  VORTEXCORE HUB // SYSTEM TRAY & REST ACTIVE")
    print(f"  Local Host: http://127.0.0.1:{PORT}")
    print("=====================================================")

    # flyout estilo eartrumpet al hacer un clic izquierdo en el icono de la bandeja
    from audio_flyout import AudioFlyout
    audio_flyout = AudioFlyout(
        get_data_cb=get_flyout_data,
        set_master_cb=set_master_volume_state,
        set_app_cb=set_app_volume_state,
        set_default_cb=audio_devices.set_default_output_device,
        on_open_hub_cb=launch_or_focus_window,
        set_mic_cb=set_mic_volume_state,
        set_eq_cb=apply_eq_preset_name,
    )
    audio_flyout.start()

    def _open_hub_from_tray():
        audio_flyout.hide()
        launch_or_focus_window()

    def _quit_completely():
        try:
            hwnd = _find_suite_window_hwnd()
            if hwnd:
                ctypes.windll.user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE
        except Exception:
            pass
        try:
            if ds_bridge is not None:
                ds_bridge.stop()
        except Exception:
            pass
        os._exit(0)

    def _watch_minimize_to_tray():
        u32 = ctypes.windll.user32
        while True:
            time.sleep(0.25)
            try:
                hwnd = _find_suite_window_hwnd()
                if hwnd and u32.IsWindowVisible(hwnd) and u32.IsIconic(hwnd):
                    u32.ShowWindow(hwnd, 0)  # SW_HIDE -> ocultar de la barra de tareas
            except Exception:
                pass

    # iniciar icono en la bandeja del sistema (system tray junto al reloj)
    manager._overlay_ref = overlay
    manager._gamemode_ref = gamemode
    tray = SystemTrayApp(
        manager,
        on_open_callback=_open_hub_from_tray,
        on_exit_callback=_quit_completely,
        on_flyout_callback=audio_flyout.toggle,
    )
    _tray_ref = tray
    threading.Thread(target=tray.run, daemon=True).start()
    threading.Thread(target=_watch_minimize_to_tray, daemon=True).start()
    threading.Thread(target=sync_saved_audio_eq_to_apo, daemon=True).start()
    threading.Thread(target=dualsense_bridge.ensure_vigembus_in_background, daemon=True).start()
    overlay.start()
    update_checker.notify = tray.notify
    update_checker.start()
    gamemode.start()
    ds_bridge.start()

    # si se inicia automaticamente con windows (--minimized o --tray), no abre la ventana
    is_minimized = any(arg in sys.argv for arg in ["--minimized", "--tray", "-m"])
    if not is_minimized:
        launch_or_focus_window()

    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        manager.running = False
        server.shutdown()
