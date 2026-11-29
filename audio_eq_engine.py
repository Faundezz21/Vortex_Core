# motor de mezclador coreaudio por aplicacion y equalizer apo
import sys
import os
import json
import ctypes
import subprocess
import winreg

try:
    import psutil
    HAS_PSUTIL = True
except ImportError:
    HAS_PSUTIL = False

try:
    from pycaw.pycaw import AudioUtilities
    import comtypes
    HAS_PYCAW = True
except Exception:
    HAS_PYCAW = False

CREATE_NO_WINDOW = 0x08000000


def is_admin() -> bool:
    try:
        return ctypes.windll.shell32.IsUserAnAdmin() != 0
    except Exception:
        return False


def _parse_audio_session_list(session_enum) -> list[dict]:
    apps = []
    if not session_enum:
        return apps
    from pycaw.pycaw import AudioSession, IAudioSessionControl2
    for j in range(session_enum.GetCount()):
        try:
            ctl = session_enum.GetSession(j)
            if not ctl:
                continue
            s = AudioSession(ctl.QueryInterface(IAudioSessionControl2))
            v = s.SimpleAudioVolume
            vol_pct = int(round(v.GetMasterVolume() * 100))
            muted = bool(v.GetMute())
            if s.Process:
                raw_name = s.Process.name()
                pid = s.ProcessId
            else:
                raw_name = "Sonidos del Sistema"
                pid = 0

            if any(x["pid"] == pid and x["name"] == raw_name for x in apps):
                continue

            nl = raw_name.lower()
            if "spotify" in nl:
                disp, icon = "Spotify", "🎵"
            elif "discord" in nl:
                disp, icon = "Discord", "💬"
            elif "chrome" in nl:
                disp, icon = "Google Chrome", "🌐"
            elif "brave" in nl:
                disp, icon = "Brave Browser", "🦁"
            elif "edge" in nl:
                disp, icon = "Microsoft Edge", "🌊"
            elif "steam" in nl:
                disp, icon = "Steam", "🎮"
            elif any(g in nl for g in ["cs2", "valorant", "cyberpunk", "cod", "fortnite", "apex", "game"]):
                disp, icon = raw_name.replace(".exe", ""), "🎯"
            elif "system" in nl or "sonidos" in nl:
                disp, icon = "Sonidos del Sistema", "🔔"
            else:
                disp, icon = raw_name.replace(".exe", ""), "🔊"

            apps.append({
                "pid": pid,
                "name": raw_name,
                "display_name": disp,
                "volume": vol_pct,
                "muted": muted,
                "icon": icon,
            })
        except Exception:
            pass
    return apps


def get_audio_mixer_data() -> dict:
    """Obtiene volumen maestro, apps por salida activa y estado del micrófono (estilo EarTrumpet)."""
    res = {
        "master": {"volume": None, "muted": None, "device_name": None},
        "apps": [],
        "devices": [],
        "mic": None,
        "mics": [],
    }
    if not HAS_PYCAW:
        return res

    try:
        comtypes.CoInitialize()
        from pycaw.pycaw import EDataFlow, ERole
        enum = AudioUtilities.GetDeviceEnumerator()
        try:
            default_id = enum.GetDefaultAudioEndpoint(
                EDataFlow.eRender.value, ERole.eConsole.value
            ).GetId()
        except Exception:
            default_id = None

        col = enum.EnumAudioEndpoints(EDataFlow.eRender.value, 1)  # DEVICE_STATE_ACTIVE
        for i in range(col.GetCount()):
            try:
                imm_dev = col.Item(i)
                did = imm_dev.GetId()
                ad = AudioUtilities.CreateDevice(imm_dev)
                ev = ad.EndpointVolume
                vol_pct = int(round(ev.GetMasterVolumeLevelScalar() * 100))
                muted = bool(ev.GetMute())
                name = getattr(ad, "FriendlyName", None) or "Dispositivo de audio"
                try:
                    se = ad.AudioSessionManager.GetSessionEnumerator()
                    apps = _parse_audio_session_list(se)
                except Exception:
                    apps = []
                is_def = did == default_id
                dev_entry = {
                    "id": did,
                    "name": str(name),
                    "is_default": is_def,
                    "volume": vol_pct,
                    "muted": muted,
                    "apps": apps,
                }
                res["devices"].append(dev_entry)
                if is_def:
                    res["master"] = {"volume": vol_pct, "muted": muted, "device_name": str(name)}
                    res["apps"] = apps
            except Exception:
                continue

        res["devices"].sort(key=lambda d: (not d["is_default"], d["name"].lower()))
        if res["master"]["volume"] is None and res["devices"]:
            first = res["devices"][0]
            res["master"] = {"volume": first["volume"], "muted": first["muted"], "device_name": first["name"]}
            res["apps"] = first["apps"]

        # dispositivos de entrada (microfonos)
        try:
            default_mic_id = enum.GetDefaultAudioEndpoint(
                EDataFlow.eCapture.value, ERole.eConsole.value
            ).GetId()
        except Exception:
            default_mic_id = None

        try:
            mic_col = enum.EnumAudioEndpoints(EDataFlow.eCapture.value, 1)
            for i in range(mic_col.GetCount()):
                try:
                    imm_mic = mic_col.Item(i)
                    mid = imm_mic.GetId()
                    ad = AudioUtilities.CreateDevice(imm_mic)
                    ev = ad.EndpointVolume
                    m_vol = int(round(ev.GetMasterVolumeLevelScalar() * 100))
                    m_muted = bool(ev.GetMute())
                    m_name = getattr(ad, "FriendlyName", None) or "Micrófono"
                    is_def_mic = mid == default_mic_id
                    if is_def_mic and m_vol >= 100:
                        boost_db = _load_mic_boost_db()
                        if boost_db > 0:
                            m_vol = min(200, 100 + int(round(boost_db / 0.15)))
                    mic_entry = {
                        "id": mid,
                        "name": str(m_name),
                        "is_default": is_def_mic,
                        "volume": m_vol,
                        "muted": m_muted,
                    }
                    res["mics"].append(mic_entry)
                    if is_def_mic:
                        res["mic"] = mic_entry
                except Exception:
                    continue
            res["mics"].sort(key=lambda m: (not m["is_default"], m["name"].lower()))
            if res["mic"] is None and res["mics"]:
                res["mic"] = res["mics"][0]
        except Exception:
            pass
    except Exception:
        pass
    finally:
        try:
            comtypes.CoUninitialize()
        except Exception:
            pass

    return res


def set_app_volume_state(pid: int = None, name: str = None, volume: float = None, muted: bool = None, device_id: str = None) -> bool:
    """Ajusta el volumen o silencio de una app específica en el dispositivo indicado (o el predeterminado)."""
    if not HAS_PYCAW:
        return False
    found = False
    try:
        comtypes.CoInitialize()
        if device_id:
            from pycaw.pycaw import AudioSession, IAudioSessionControl2
            enum = AudioUtilities.GetDeviceEnumerator()
            ad = AudioUtilities.CreateDevice(enum.GetDevice(str(device_id)))
            se = ad.AudioSessionManager.GetSessionEnumerator()
            sessions = [AudioSession(se.GetSession(j).QueryInterface(IAudioSessionControl2)) for j in range(se.GetCount()) if se.GetSession(j)]
        else:
            sessions = AudioUtilities.GetAllSessions()
        for s in sessions:
            match = False
            if pid is not None and pid != 0 and s.ProcessId == pid:
                match = True
            elif s.Process and name and s.Process.name().lower() == name.lower():
                match = True
            elif not s.Process and name and any(k in name.lower() for k in ["system", "sonidos"]):
                match = True

            if match:
                v = s.SimpleAudioVolume
                if volume is not None:
                    target = max(0.0, min(1.0, float(volume) / 100.0))
                    v.SetMasterVolume(target, None)
                if muted is not None:
                    v.SetMute(bool(muted), None)
                found = True
    except Exception:
        pass
    finally:
        try:
            comtypes.CoUninitialize()
        except Exception:
            pass
    return found


def set_master_volume_state(volume: float = None, muted: bool = None, device_id: str = None) -> bool:
    """Ajusta el volumen general del dispositivo de salida indicado (o el predeterminado)."""
    if not HAS_PYCAW:
        return False
    ok = False
    try:
        comtypes.CoInitialize()
        if device_id:
            enum = AudioUtilities.GetDeviceEnumerator()
            spk = AudioUtilities.CreateDevice(enum.GetDevice(str(device_id)))
        else:
            spk = AudioUtilities.GetSpeakers()
        if spk:
            vol = spk.EndpointVolume
            if volume is not None:
                val = max(0.0, min(1.0, float(volume) / 100.0))
                vol.SetMasterVolumeLevelScalar(val, None)
            if muted is not None:
                vol.SetMute(bool(muted), None)
            ok = True
    except Exception:
        pass
    finally:
        try:
            comtypes.CoUninitialize()
        except Exception:
            pass
    return ok


def _vortex_cfg_dir() -> str:
    d = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub")
    os.makedirs(d, exist_ok=True)
    return d


def _load_mic_boost_db() -> float:
    try:
        with open(os.path.join(_vortex_cfg_dir(), "audio_mic.json"), encoding="utf-8") as f:
            val = float(json.load(f).get("boost_db", 0.0))
            return max(0.0, min(15.0, val))
    except Exception:
        return 0.0


def _save_mic_boost_db(boost_db: float):
    try:
        with open(os.path.join(_vortex_cfg_dir(), "audio_mic.json"), "w", encoding="utf-8") as f:
            json.dump({"boost_db": round(max(0.0, min(15.0, float(boost_db))), 2)}, f)
    except Exception:
        pass


def _write_apo_config(eq_saved: dict = None, mic_boost_db: float = None) -> bool:
    """Escribe config.txt de Equalizer APO separando reproducción (EQ) y captura (boost de micrófono)."""
    apo_dir = r"C:\Program Files\EqualizerAPO\config"
    if not os.path.isdir(apo_dir):
        return False

    if eq_saved is None:
        try:
            with open(os.path.join(_vortex_cfg_dir(), "audio_eq.json"), encoding="utf-8") as f:
                eq_saved = json.load(f)
        except Exception:
            eq_saved = {}

    if mic_boost_db is None:
        mic_boost_db = _load_mic_boost_db()

    freqs = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]
    enabled = bool((eq_saved or {}).get("enabled", False))
    bands = (eq_saved or {}).get("bands")
    preset = str((eq_saved or {}).get("preset", "custom"))

    lines = ["# VortexCore Hub - Configuración global de audio\n"]
    if isinstance(bands, list) and len(bands) == 10 and enabled:
        lines.append("Stage: playback\n")
        lines.append(f"# EQ Activo ({preset})\n")
        lines.append("GraphicEQ: " + "; ".join(f"{freqs[i]} {bands[i]}" for i in range(10)) + "\n")
    else:
        lines.append("# GraphicEQ desactivado por VortexCore Hub (Modo Normal / Bypass)\n")

    if mic_boost_db and mic_boost_db > 0.05:
        lines.append("Stage: capture\n")
        lines.append(f"Preamp: {round(float(mic_boost_db), 2)} dB\n")

    try:
        with open(os.path.join(apo_dir, "config.txt"), "w", encoding="utf-8") as f:
            f.writelines(lines)
        return True
    except Exception:
        return False


def set_mic_volume_state(volume: float = None, muted: bool = None, device_id: str = None) -> bool:
    """Ajusta el nivel (0-200%: hardware 0-100% + preamp APO hasta +15 dB) o silencio del micrófono."""
    if not HAS_PYCAW:
        return False
    ok = False
    try:
        comtypes.CoInitialize()
        from pycaw.pycaw import EDataFlow, ERole
        enum = AudioUtilities.GetDeviceEnumerator()
        if device_id:
            imm = enum.GetDevice(str(device_id))
        else:
            imm = enum.GetDefaultAudioEndpoint(EDataFlow.eCapture.value, ERole.eConsole.value)
        mic = AudioUtilities.CreateDevice(imm)
        if mic:
            vol = mic.EndpointVolume
            if volume is not None:
                pct = max(0.0, min(200.0, float(volume)))
                hw_scalar = min(1.0, pct / 100.0)
                vol.SetMasterVolumeLevelScalar(hw_scalar, None)
                boost_db = round((pct - 100.0) * 0.15, 2) if pct > 100.0 else 0.0
                _save_mic_boost_db(boost_db)
                _write_apo_config(mic_boost_db=boost_db)
            if muted is not None:
                vol.SetMute(bool(muted), None)
                if manager is not None:
                    manager.telemetry["mic_muted"] = bool(muted)
            ok = True
    except Exception:
        pass
    finally:
        try:
            comtypes.CoUninitialize()
        except Exception:
            pass
    return ok


def is_default_mic_muted() -> bool:
    if not HAS_PYCAW:
        return False
    muted = False
    try:
        comtypes.CoInitialize()
        from pycaw.pycaw import EDataFlow, ERole
        enum = AudioUtilities.GetDeviceEnumerator()
        imm = enum.GetDefaultAudioEndpoint(EDataFlow.eCapture.value, ERole.eConsole.value)
        mic = AudioUtilities.CreateDevice(imm)
        if mic:
            muted = bool(mic.EndpointVolume.GetMute())
    except Exception:
        pass
    finally:
        try:
            comtypes.CoUninitialize()
        except Exception:
            pass
    return muted


EQ_PRESETS_MAP = {
    "fps": [2, -1, -2, 0, 1, 2, 5, 6, 4, 2],
    "bass": [8, 7, 5, 2, 0, 0, 1, 2, 2, 1],
    "music": [4, 3, 1, 0, -1, 0, 2, 3, 4, 3],
    "movie": [3, 2, 1, 2, 3, 4, 3, 2, 1, 1],
    "flat": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
}


def get_current_eq_state() -> dict:
    try:
        with open(os.path.join(_vortex_cfg_dir(), "audio_eq.json"), encoding="utf-8") as f:
            d = json.load(f)
        if isinstance(d, dict):
            return {"enabled": bool(d.get("enabled", True)), "preset": str(d.get("preset", "fps"))}
    except Exception:
        pass
    return {"enabled": True, "preset": "fps"}


def apply_eq_preset_name(preset: str) -> dict:
    p = str(preset or "flat").lower()
    if p not in EQ_PRESETS_MAP:
        p = "flat"
    enabled = p != "flat"
    bands = EQ_PRESETS_MAP[p]
    payload = {"enabled": enabled, "bands": bands, "preset": p}
    try:
        with open(os.path.join(_vortex_cfg_dir(), "audio_eq.json"), "w", encoding="utf-8") as f:
            json.dump(payload, f)
    except Exception:
        pass
    _write_apo_config(eq_saved=payload)
    return payload



APO_BASE_DIR = r"C:\Program Files\EqualizerAPO"
APO_DOWNLOAD_URL = "https://sourceforge.net/projects/equalizerapo/"
APO_LATEST_INSTALLER_URL = "https://sourceforge.net/projects/equalizerapo/files/latest/download"
SENSOR_APP_URLS = {
    "lhm": "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/latest",
    "coretemp": "https://www.alcpu.com/CoreTemp/",
}


def _apo_has_configured_device() -> bool:
    if sys.platform != "win32":
        return False
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\EqualizerAPO\Child APOs", 0, winreg.KEY_READ) as k:
            subkeys, _, _ = winreg.QueryInfoKey(k)
            return subkeys > 0
    except OSError:
        return False


def _find_apo_selector_exe() -> str | None:
    for exe_name in ("DeviceSelector.exe", "Configurator.exe"):
        path = os.path.join(APO_BASE_DIR, exe_name)
        if os.path.isfile(path):
            return path
    return None


def get_apo_status() -> dict:
    """Comprueba si Equalizer APO, su selector de dispositivos y al menos un dispositivo están listos."""
    config_dir = os.path.join(APO_BASE_DIR, "config")
    config_txt = os.path.join(config_dir, "config.txt")
    selector = _find_apo_selector_exe()
    installed = os.path.isdir(config_dir) or selector is not None
    return {
        "installed": installed,
        "configured": installed and _apo_has_configured_device(),
        "config_dir": config_dir,
        "config_exists": os.path.isfile(config_txt),
        "configurator_exists": selector is not None,
        "download_url": APO_DOWNLOAD_URL,
    }


def install_equalizer_apo() -> dict:
    """Descarga e instala Equalizer APO de forma silenciosa en 1 clic."""
    if sys.platform != "win32":
        return {"status": "error", "message": "Solo compatible con Windows."}
    if not is_admin():
        return {"status": "error", "needs_admin": True, "message": "Ejecuta VortexCore como Administrador para instalar Equalizer APO."}
    import tempfile
    import urllib.request
    installer_path = os.path.join(tempfile.gettempdir(), "EqualizerAPO-Setup.exe")
    try:
        req = urllib.request.Request(
            APO_LATEST_INSTALLER_URL,
            headers={"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"},
        )
        with urllib.request.urlopen(req, timeout=45) as resp, open(installer_path, "wb") as out:
            while True:
                chunk = resp.read(65536)
                if not chunk:
                    break
                out.write(chunk)
        with open(installer_path, "rb") as chk:
            if chk.read(2) != b"MZ":
                return {"status": "error", "message": "La descarga desde SourceForge no devolvió un instalador válido."}
        r = subprocess.run([installer_path, "/S"], timeout=90, creationflags=CREATE_NO_WINDOW)
        if r.returncode != 0:
            return {"status": "error", "message": f"El instalador falló con código {r.returncode}."}
        st = get_apo_status()
        if not st["installed"]:
            return {"status": "error", "message": "La instalación terminó pero Equalizer APO no aparece en Archivos de programa."}
        return {"status": "ok", **st}
    except Exception as e:
        return {"status": "error", "message": str(e)}
    finally:
        try:
            if os.path.isfile(installer_path):
                os.remove(installer_path)
        except OSError:
            pass



def sync_saved_audio_eq_to_apo() -> None:
    """Si Equalizer APO está instalado, sincroniza al arrancar la última curva EQ y el boost del micrófono."""
    _write_apo_config()


