# gestor termico, control wmi de ventiladores, perfiles de energia y telemetria en vivo
import sys
import os
import json
import time
import ctypes
from ctypes import wintypes
import threading
import subprocess
import hw_sensors
import dualsense_bridge
from system_maintenance import get_system_specs, select_primary_net_iface
from window_launcher import CREATE_NO_WINDOW, get_app_dir, APP_VERSION

try:
    import psutil
    HAS_PSUTIL = True
except ImportError:
    HAS_PSUTIL = False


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

def apply_thermal_hysteresis(raw_temp: float, prev_eff: float | None, band: float = 2.5) -> float:
    """Histéresis asimétrica: sube al instante ante calor y evita oscilaciones al enfriar."""
    t = float(raw_temp)
    if prev_eff is None or t >= prev_eff:
        return t
    if t <= prev_eff - band:
        return t
    return float(prev_eff)


class _PersistentPsWorker:
    """Mantiene una sesión PowerShell oculta para consultas WMI frecuentes sin abrir procesos por ciclo."""

    _LOOP_SCRIPT = (
        "[Console]::InputEncoding=[System.Text.Encoding]::UTF8;"
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8;"
        "while($null -ne ($line=[Console]::In.ReadLine())){"
        "$parts=$line -split '\\|',3;"
        "$kind=$parts[0];"
        "try{"
        "if($kind -eq 'SCRIPT'){$out=(& $parts[1] -Mode query 2>&1|Out-String)}"
        "elseif($kind -eq 'OEM'){$out=(& $parts[1] -Brand $parts[2] -Mode query 2>&1|Out-String)}"
        "elseif($kind -eq 'ACPI'){$t=Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue|Select-Object -First 1;$out=if($t){[string][int](($t.CurrentTemperature-2732)/10)}else{''}}"
        "else{$out=''}"
        "}catch{$out=$_.Exception.Message};"
        "$b64=[Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes([string]$out));"
        "[Console]::Out.WriteLine(('OK:' + $b64));[Console]::Out.Flush()}"
    )

    def __init__(self):
        self._proc = None
        self._lock = threading.Lock()

    def _ensure(self) -> bool:
        if self._proc is not None and self._proc.poll() is None:
            return True
        try:
            self._proc = subprocess.Popen(
                ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", self._LOOP_SCRIPT],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                text=True,
                encoding="utf-8",
                errors="replace",
                bufsize=1,
                creationflags=CREATE_NO_WINDOW,
            )
            return True
        except Exception:
            self._proc = None
            return False

    def query(self, cmd_line: str) -> tuple[bool, str]:
        import base64
        with self._lock:
            if not self._ensure():
                return False, ""
            try:
                self._proc.stdin.write(cmd_line + "\n")
                self._proc.stdin.flush()
                raw_line = self._proc.stdout.readline()
                if not raw_line:
                    self.stop()
                    return False, ""
                raw_line = raw_line.strip()
                if not raw_line.startswith("OK:"):
                    self.stop()
                    return False, ""
                b64 = raw_line[3:]
                out = base64.b64decode(b64).decode("utf-8", "replace") if b64 else ""
                return True, out
            except Exception:
                self.stop()
                return False, ""

    def stop(self):
        proc, self._proc = self._proc, None
        if proc is not None:
            try:
                proc.terminate()
            except Exception:
                pass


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
        self._ps_worker = _PersistentPsWorker()
        self._manual_c_eff = None
        self._manual_g_eff = None
        self._acer_last_manual = None
        self.current_profile = "DEFAULT"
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
                ok, out = self._ps_worker.query(f"SCRIPT|{self.fan_script}")
                if not ok:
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
                ok, out = self._ps_worker.query(f"SCRIPT|{self.acer_fan_script}")
                if not ok:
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
                ok, out = self._ps_worker.query(f"OEM|{self.oem_fan_script}|{oem_brand}")
                if not ok:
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
                ok, out = self._ps_worker.query("ACPI")
                if not ok:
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
                ve_mod = sys.modules.get("vortex_engine") or sys.modules.get("__main__")
                tray_ref = getattr(ve_mod, "_tray_ref", None) if ve_mod is not None else None
                if tray_ref is not None:
                    detail = f"Le queda {int(pct)}% de batería." if isinstance(pct, (int, float)) else f"Nivel de batería: {level}."
                    tray_ref.notify(f"Batería baja: {name}", f"{detail} Conéctalo para cargarlo.")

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
                is_ds = dtype == "gamepad" and ("dualsense" in nl or "wireless controller" in nl)
                pct = bt["battery"]
                status = f"{pct}% Batería • Bluetooth" if pct is not None else "Conectado (Bluetooth)"
                # el dualsense no informa su bateria a windows: se lee de sus propios reportes
                if pct is None and is_ds:
                    ds = hw_sensors.read_dualsense_battery(force_full=dualsense_bridge.is_vigembus_installed())
                    if ds and ds.get("mode") == "full":
                        pct = ds["percent"]
                        status = f"{pct}% • " + ("Cargando" if ds["charging"] else "Carga completa" if ds["full"] else "Bluetooth")
                    elif ds:
                        status = "Conectado (Bluetooth)"
                bt_battery[nl] = pct
                # windows a veces expone el mismo dualsense en dos nodos ("Wireless Controller" y "DualSense Wireless Controller")
                if is_ds:
                    dup = next((d for d in devs if d["type"] == "gamepad"
                                and ("dualsense" in d["name"].lower() or "wireless controller" in d["name"].lower())), None)
                    if dup is not None:
                        if len(name) > len(dup["name"]):
                            dup["name"] = name
                        if dup["percent"] is None and pct is not None:
                            dup["percent"] = pct
                            dup["status"] = status
                        continue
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

                # 3. gpu nvidia en segundo plano (30s si lhm ya lee la gpu y hay metadata, 2s si es respaldo)
                gpu_native_ok = (time.monotonic() - self._native_gpu_ts) < 12.0
                has_gpu_meta = self.telemetry.get("gpu_vram_mb") is not None
                gpu_interval = 60 if (gpu_native_ok and has_gpu_meta) else (20 if gpu_native_ok else 4)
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

                # 6. deteccion rapida de dispositivos y mandos (cada 1.5s o al cambiar dualsense)
                ds_present = bool((hw_sensors._ds_cache or {}).get("value"))
                if tick % 3 == 0 or ds_present != getattr(self, "_last_ds_present", None):
                    self._last_ds_present = ds_present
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
                    self._manual_c_eff = apply_thermal_hysteresis(c_t, self._manual_c_eff)
                    self._manual_g_eff = apply_thermal_hysteresis(g_t, self._manual_g_eff)
                    c_t = self._manual_c_eff
                    g_t = self._manual_g_eff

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
                    self._manual_c_eff = None
                    self._manual_g_eff = None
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
