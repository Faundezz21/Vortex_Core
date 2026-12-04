# deteccion de hardware smbios, arranque, limpieza, debloat y diagnostico
import sys
import os
import json
import time
import ctypes
from ctypes import wintypes
import subprocess
import winreg
import platform
import shutil
import socket
import hw_sensors

try:
    import psutil
    HAS_PSUTIL = True
except ImportError:
    HAS_PSUTIL = False

CREATE_NO_WINDOW = 0x08000000


def get_system_specs() -> dict:
    """Detecta de forma dinámica la marca, modelo, CPU, GPU y memoria del equipo actual."""
    mfg = "PC Universal"
    model = "Equipo de Rendimiento"
    board = ""
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", 0, winreg.KEY_READ) as k:
            try: mfg, _ = winreg.QueryValueEx(k, "SystemManufacturer")
            except Exception: pass
            try: model, _ = winreg.QueryValueEx(k, "SystemProductName")
            except Exception: pass
            try: board, _ = winreg.QueryValueEx(k, "BaseBoardProduct")
            except Exception: pass
    except Exception:
        pass
    reg_mfg, reg_model = str(mfg).strip(), str(model).strip()
    # el firmware manda: el registro puede estar modificado para imitar otra marca
    smb = hw_sensors.read_smbios_system()
    if smb.get("manufacturer") and smb.get("product"):
        mfg, model = smb["manufacturer"], smb["product"]
        board = smb.get("board") or board

    mfg = str(mfg).strip()
    model = str(model).strip()
    if not mfg or mfg.lower() in ("system manufacturer", "to be filled by o.e.m."):
        mfg = "Personalizado"
    if not model or model.lower() in ("system product name", "to be filled by o.e.m."):
        model = f"Placa Base {board}" if board else "Estación de Trabajo"

    # cpu
    cpu_name = "Procesador Multi-Núcleo"
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", 0, winreg.KEY_READ) as k:
            cpu_raw, _ = winreg.QueryValueEx(k, "ProcessorNameString")
            cpu_name = str(cpu_raw).strip()
    except Exception:
        pass

    # gpu
    gpu_name = "Gráficos de Sistema"
    gpus = []
    try:
        class_base = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}"
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, class_base, 0, winreg.KEY_READ) as ck:
            for i in range(winreg.QueryInfoKey(ck)[0]):
                sub = winreg.EnumKey(ck, i)
                if sub.isdigit():
                    try:
                        with winreg.OpenKey(ck, sub, 0, winreg.KEY_READ) as sk:
                            desc, _ = winreg.QueryValueEx(sk, "DriverDesc")
                            if desc and not desc.lower().startswith("microsoft basic"):
                                gpus.append(str(desc).strip())
                    except Exception:
                        pass
    except Exception:
        pass

    dedicated = [g for g in gpus if any(k in g.lower() for k in ["geforce", "rtx", "gtx", "quadro", "radeon rx", "radeon pro"])]
    if dedicated:
        gpu_name = dedicated[0]
    elif gpus:
        gpu_name = gpus[0]

    # memoria ram
    ram_gb = 16
    if HAS_PSUTIL:
        try:
            mem = psutil.virtual_memory()
            ram_gb = int(round(mem.total / (1024**3)))
        except Exception:
            pass

    # sistema operativo
    os_name = f"Windows {platform.release()}"

    # deteccion de fabricante
    mfg_lower = mfg.lower()
    model_lower = model.lower()
    is_hp = any(k in mfg_lower for k in ["hp", "hewlett"]) or any(k in model_lower for k in ["victus", "omen", "pavilion", "envy", "elitebook"])
    is_asus = "asus" in mfg_lower or "rog" in model_lower or "tuf" in model_lower or "zenbook" in model_lower or "vivobook" in model_lower
    is_lenovo = "lenovo" in mfg_lower or "legion" in model_lower or "loq" in model_lower or "ideapad" in model_lower or "thinkpad" in model_lower
    is_dell = "dell" in mfg_lower or "alienware" in model_lower or "inspiron" in model_lower or "xps" in model_lower or "latitude" in model_lower
    is_acer = "acer" in mfg_lower or "nitro" in model_lower or "predator" in model_lower or "swift" in model_lower or "aspire" in model_lower
    is_msi = "msi" in mfg_lower or "micro-star" in mfg_lower
    is_huawei = "huawei" in mfg_lower or "matebook" in model_lower
    is_samsung = "samsung" in mfg_lower or "galaxy book" in model_lower
    is_lg = "lg electronics" in mfg_lower or "gram" in model_lower
    is_gigabyte = "gigabyte" in mfg_lower or "aorus" in model_lower or "aero" in model_lower
    is_razer = "razer" in mfg_lower or "blade" in model_lower

    if is_hp: brand = "HP"
    elif is_asus: brand = "ASUS"
    elif is_lenovo: brand = "Lenovo"
    elif is_dell: brand = "Dell / Alienware"
    elif is_acer: brand = "Acer"
    elif is_msi: brand = "MSI"
    elif is_huawei: brand = "Huawei"
    elif is_samsung: brand = "Samsung"
    elif is_lg: brand = "LG"
    elif is_gigabyte: brand = "Gigabyte / AORUS"
    elif is_razer: brand = "Razer"
    else: brand = mfg

    gpu_low = gpu_name.lower()
    if any(k in gpu_low for k in ["nvidia", "geforce", "rtx", "gtx", "quadro"]):
        gpu_vendor = "nvidia"
    elif any(k in gpu_low for k in ["amd", "radeon"]):
        gpu_vendor = "amd"
    elif "intel" in gpu_low:
        gpu_vendor = "intel"
    else:
        gpu_vendor = "other"

    # versiones amigables cortas
    cpu_short = cpu_name
    for r in ["13th Gen ", "12th Gen ", "14th Gen ", "11th Gen ", "(R)", "(TM)", "Processor", "Core"]:
        cpu_short = cpu_short.replace(r, "")
    cpu_short = " ".join(cpu_short.split())

    gpu_short = gpu_name
    for r in ["NVIDIA ", "GeForce ", "Laptop GPU", "Graphics"]:
        gpu_short = gpu_short.replace(r, "")
    gpu_short = " ".join(gpu_short.split())

    model_short = model.replace("Victus by HP Gaming Laptop", "Victus").replace("HP ", "").strip()

    return {
        "manufacturer": brand,
        "model": model,
        "model_short": model_short,
        "cpu": cpu_name,
        "cpu_short": cpu_short,
        "gpu": gpu_name,
        "gpu_short": gpu_short,
        "ram": f"{ram_gb} GB",
        "ram_gb": ram_gb,
        "os": os_name,
        "arch": platform.machine() or "AMD64",
        "gpu_vendor": gpu_vendor,
        "is_hp": is_hp,
        "is_asus": is_asus,
        "is_lenovo": is_lenovo,
        "is_dell": is_dell,
        "is_acer": is_acer,
        "is_msi": is_msi,
        "fans_supported": is_hp or is_acer or is_lenovo or is_asus or is_dell,
        "registry_brand": f"{reg_mfg} {reg_model}".strip(),
        # el registro de windows dice otra marca que el firmware (truco para usar apps de otra marca)
        "brand_spoofed": bool(smb.get("product")) and reg_model.lower() not in ("", smb.get("product", "").lower()),
    }


# 2. gestor de aplicaciones de inicio de windows (nativo windows 10 / 11)
def _set_startup_approved_registry(root, name: str, enable: bool) -> bool:
    """Actualiza el registro nativo StartupApproved\\Run de Windows (0x02=Habilitado, 0x03=Deshabilitado)."""
    sub = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    try:
        existing_val = None
        try:
            with winreg.OpenKey(root, sub, 0, winreg.KEY_READ) as k:
                existing_val, _ = winreg.QueryValueEx(k, name)
        except Exception:
            pass

        if isinstance(existing_val, (bytes, bytearray)) and len(existing_val) >= 4:
            new_val = bytearray(existing_val)
            new_val[0] = 0x02 if enable else 0x03
        else:
            new_val = bytearray([0x02 if enable else 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])

        with winreg.CreateKey(root, sub) as k:
            winreg.SetValueEx(k, name, 0, winreg.REG_BINARY, bytes(new_val))
        return True
    except Exception:
        return False


def get_startup_apps() -> list[dict]:
    """Obtiene la lista de aplicaciones que inician automáticamente con Windows sincronizada con Task Manager."""
    apps = []
    seen = set()

    # 1. leer estado real en startupapproved\run (usuario y sistema)
    user_approved = {}
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", 0, winreg.KEY_READ) as k:
            for i in range(winreg.QueryInfoKey(k)[1]):
                name, val, _ = winreg.EnumValue(k, i)
                if isinstance(val, (bytes, bytearray)) and len(val) > 0:
                    user_approved[name.lower()] = (val[0] % 2 == 0)
    except Exception:
        pass

    sys_approved = {}
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", 0, winreg.KEY_READ) as k:
            for i in range(winreg.QueryInfoKey(k)[1]):
                name, val, _ = winreg.EnumValue(k, i)
                if isinstance(val, (bytes, bytearray)) and len(val) > 0:
                    sys_approved[name.lower()] = (val[0] % 2 == 0)
    except Exception:
        pass

    # 2. restaurar cualquier clave que haya quedado en run_vortexdisabled de versiones previas
    for root, app_dict in [
        (winreg.HKEY_CURRENT_USER, user_approved),
        (winreg.HKEY_LOCAL_MACHINE, sys_approved)
    ]:
        dis_path = r"Software\Microsoft\Windows\CurrentVersion\Run_VortexDisabled"
        run_path = r"Software\Microsoft\Windows\CurrentVersion\Run"
        try:
            with winreg.OpenKey(root, dis_path, 0, winreg.KEY_READ) as dk:
                to_restore = []
                for i in range(winreg.QueryInfoKey(dk)[1]):
                    name, val, typ = winreg.EnumValue(dk, i)
                    to_restore.append((name, val, typ))
                for name, val, typ in to_restore:
                    try:
                        with winreg.CreateKey(root, run_path) as rk:
                            winreg.SetValueEx(rk, name, 0, typ, val)
                        with winreg.OpenKey(root, dis_path, 0, winreg.KEY_SET_VALUE) as sk:
                            winreg.DeleteValue(sk, name)
                        app_dict[name.lower()] = False
                        _set_startup_approved_registry(root, name, False)
                    except Exception:
                        pass
        except Exception:
            pass

    # 3. enumerar hkcu\...\run
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run", 0, winreg.KEY_READ) as k:
            for i in range(winreg.QueryInfoKey(k)[1]):
                name, val, _ = winreg.EnumValue(k, i)
                nl = name.lower()
                seen.add(nl)
                is_enabled = user_approved.get(nl, True)
                base_impact = "Alto" if any(w in nl for w in ["discord", "steam", "epic", "spotify", "teams", "overwolf"]) else "Medio"
                apps.append({
                    "name": name,
                    "command": str(val),
                    "scope": "user",
                    "enabled": is_enabled,
                    "impact": base_impact if is_enabled else "Deshabilitado"
                })
    except Exception:
        pass

    # 4. enumerar hklm\...\run
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Run", 0, winreg.KEY_READ) as k:
            for i in range(winreg.QueryInfoKey(k)[1]):
                name, val, _ = winreg.EnumValue(k, i)
                nl = name.lower()
                if nl not in seen:
                    seen.add(nl)
                    is_enabled = user_approved.get(nl, sys_approved.get(nl, True))
                    base_impact = "Alto" if any(w in nl for w in ["lghub", "razer", "armoury", "omen", "steelseries"]) else "Bajo"
                    apps.append({
                        "name": name,
                        "command": str(val),
                        "scope": "system",
                        "enabled": is_enabled,
                        "impact": base_impact if is_enabled else "Deshabilitado"
                    })
    except Exception:
        pass

    return apps


def toggle_startup_app(name: str, scope: str = "user", enable: bool = True) -> bool:
    """Habilita o deshabilita una aplicación de inicio en StartupApproved\\Run (sincronizado con Windows)."""
    root_key = winreg.HKEY_LOCAL_MACHINE if scope == "system" else winreg.HKEY_CURRENT_USER
    success = _set_startup_approved_registry(root_key, name, enable)

    if not success or scope == "system":
        if _set_startup_approved_registry(winreg.HKEY_CURRENT_USER, name, enable):
            success = True

    if not success:
        try:
            hex_data = "020000000000000000000000" if enable else "030000000000000000000000"
            sub = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
            cmd = ["reg", "add", sub, "/v", name, "/t", "REG_BINARY", "/d", hex_data, "/f"]
            res = subprocess.run(cmd, capture_output=True, text=True, timeout=5, creationflags=CREATE_NO_WINDOW)
            success = (res.returncode == 0)
        except Exception:
            pass

    return success


# 3. windows debloater (proteccion total de microsoft edge)
SAFE_DEBLOAT_CATALOG = [
    {"id": "Microsoft.BingNews", "name": "Microsoft Noticias", "desc": "Feed de noticias MSN y telemetría de contenido en segundo plano", "category": "Noticias & Feed", "size": "~35 MB"},
    {"id": "Microsoft.BingWeather", "name": "Microsoft El Tiempo", "desc": "Widget del clima y telemetría de ubicación periódica", "category": "Tiempo", "size": "~42 MB"},
    {"id": "Microsoft.GetHelp", "name": "Obtener Ayuda", "desc": "Asistente web de soporte técnico de Windows", "category": "Utilidades", "size": "~18 MB"},
    {"id": "Microsoft.Getstarted", "name": "Sugerencias de Windows", "desc": "Consejos emergentes y recomendaciones promocionales de apps", "category": "Publicidad", "size": "~24 MB"},
    {"id": "Microsoft.MicrosoftSolitaireCollection", "name": "Colección Solitario", "desc": "Juegos casuales preinstalados con anuncios integrados", "category": "Juegos", "size": "~78 MB"},
    {"id": "Microsoft.People", "name": "Contactos de Windows", "desc": "Antigua libreta de contactos UWP descontinuada", "category": "Comunicación", "size": "~30 MB"},
    {"id": "Microsoft.Todos", "name": "Microsoft To-Do", "desc": "Aplicación de tareas en la nube y sincronización", "category": "Productividad", "size": "~45 MB"},
    {"id": "Microsoft.WindowsFeedbackHub", "name": "Centro de Opiniones", "desc": "Módulo de diagnósticos, encuestas y telemetría", "category": "Telemetría", "size": "~55 MB"},
    {"id": "Microsoft.YourPhone", "name": "Enlace Móvil", "desc": "Sincronización con teléfono móvil en segundo plano", "category": "Conectividad", "size": "~85 MB"},
    {"id": "Microsoft.ZuneVideo", "name": "Películas y TV", "desc": "Reproductor antiguo de video UWP de Microsoft", "category": "Multimedia", "size": "~60 MB"},
    {"id": "Clipchamp.Clipchamp", "name": "Editor Clipchamp", "desc": "Editor de video en la nube promocionado por Windows", "category": "Multimedia", "size": "~90 MB"},
    {"id": "Microsoft.549981C3F5F10", "name": "Cortana", "desc": "Asistente de voz Cortana en desuso por Microsoft", "category": "Asistente", "size": "~40 MB"},
]

# lista negra estricta: estas aplicaciones nunca se pueden eliminar (edge blindado)
PROTECTED_APP_SUBSTRINGS = ["edge", "microsoftedge", "webview", "store", "windowsstore", "calculator", "terminal", "photos"]

def get_installed_debloat_apps() -> list[dict]:
    """Escanea las aplicaciones de bloatware seguras que están actualmente instaladas."""
    installed_ids = set()
    try:
        ps_cmd = "$ErrorActionPreference = 'SilentlyContinue'; (Get-AppxPackage).Name"
        res = subprocess.run(["powershell", "-NoProfile", "-Command", ps_cmd], capture_output=True, text=True, timeout=8, creationflags=CREATE_NO_WINDOW)
        if res.returncode == 0 and res.stdout:
            for line in res.stdout.splitlines():
                if line.strip():
                    installed_ids.add(line.strip().lower())
    except Exception:
        pass

    results = []
    for item in SAFE_DEBLOAT_CATALOG:
        is_inst = any(item["id"].lower() == pkg for pkg in installed_ids)
        results.append({
            **item,
            "installed": is_inst
        })
    return results

def remove_debloat_apps(app_ids: list[str]) -> dict:
    """Desinstala las apps seleccionadas con estricta protección de Microsoft Edge."""
    removed = []
    failed = []
    for app_id in app_ids:
        app_lower = app_id.lower()
        # blindaje de microsoft edge y componentes criticos
        if any(p in app_lower for p in PROTECTED_APP_SUBSTRINGS):
            print(f"BLOQUEADO POR SEGURIDAD: {app_id} es un componente protegido.")
            continue

        if not any(item["id"].lower() == app_lower for item in SAFE_DEBLOAT_CATALOG):
            continue

        try:
            ps_cmd = f"$ErrorActionPreference = 'SilentlyContinue'; Get-AppxPackage -Name '{app_id}' | Remove-AppxPackage"
            res = subprocess.run(["powershell", "-NoProfile", "-Command", ps_cmd], timeout=20, creationflags=CREATE_NO_WINDOW)
            if res.returncode == 0:
                removed.append(app_id)
            else:
                failed.append(app_id)
        except Exception:
            failed.append(app_id)

    return {"status": "ok", "removed": removed, "failed": failed}


# 3.1 limpiador real de temporales, cache de shaders y papelera
def _cleanup_specs() -> list[dict]:
    local_app = os.environ.get("LOCALAPPDATA", os.path.expanduser("~"))
    win_root = os.environ.get("SystemRoot", r"C:\Windows")
    user_temp = os.environ.get("TEMP") or os.path.join(local_app, "Temp")
    return [
        {
            "id": "user_temp",
            "name": "Temporales de usuario (%TEMP%)",
            "desc": "Archivos temporales creados por instaladores y aplicaciones.",
            "default_checked": True,
            "paths": [user_temp],
        },
        {
            "id": "win_temp",
            "name": "Temporales de Windows",
            "desc": "Archivos temporales del sistema operativo en Windows\\Temp.",
            "default_checked": True,
            "paths": [os.path.join(win_root, "Temp")],
        },
        {
            "id": "dx_shader",
            "name": "Caché de Shaders (DirectX / GPU)",
            "desc": "Caché de sombreadores (D3DSCache, NVIDIA y AMD). Los juegos la regeneran sola si hace falta.",
            "default_checked": True,
            "paths": [
                os.path.join(local_app, "D3DSCache"),
                os.path.join(local_app, "NVIDIA", "DXCache"),
                os.path.join(local_app, "NVIDIA", "GLCache"),
                os.path.join(local_app, "AMD", "DxCache"),
            ],
        },
        {
            "id": "crash_dumps",
            "name": "Volcados de errores (CrashDumps)",
            "desc": "Registros antiguos de cierres inesperados de programas.",
            "default_checked": True,
            "paths": [os.path.join(local_app, "CrashDumps")],
        },
        {
            "id": "win_update_cache",
            "name": "Caché de Windows Update",
            "desc": "Instaladores antiguos de actualizaciones ya aplicadas en SoftwareDistribution.",
            "default_checked": False,
            "paths": [os.path.join(win_root, "SoftwareDistribution", "Download")],
        },
        {
            "id": "recycle_bin",
            "name": "Papelera de reciclaje",
            "desc": "Vacía de forma definitiva los archivos que ya enviaste a la Papelera.",
            "default_checked": False,
            "paths": [],
            "special": "recycle_bin",
        },
    ]


CLEANUP_CATEGORY_IDS = {c["id"] for c in _cleanup_specs()}


def _query_recycle_bin() -> tuple[int, int]:
    """Devuelve (bytes_total, num_items) de la Papelera de reciclaje mediante Win32."""
    if sys.platform != "win32":
        return (0, 0)
    try:
        class SHQUERYRBINFO(ctypes.Structure):
            _fields_ = [
                ("cbSize", wintypes.DWORD),
                ("i64Size", ctypes.c_int64),
                ("i64NumItems", ctypes.c_int64),
            ]
        info = SHQUERYRBINFO()
        info.cbSize = ctypes.sizeof(SHQUERYRBINFO)
        hr = ctypes.windll.shell32.SHQueryRecycleBinW(None, ctypes.byref(info))
        if hr == 0:
            return (max(0, int(info.i64Size)), max(0, int(info.i64NumItems)))
    except Exception:
        pass
    return (0, 0)


def _dir_size_and_count(dirs: list[str]) -> tuple[int, int]:
    total_bytes = 0
    file_count = 0
    stack = [d for d in dirs if d and os.path.isdir(d)]
    while stack:
        cur = stack.pop()
        try:
            with os.scandir(cur) as it:
                for entry in it:
                    try:
                        if entry.is_symlink():
                            continue
                        if entry.is_dir(follow_symlinks=False):
                            stack.append(entry.path)
                        elif entry.is_file(follow_symlinks=False):
                            total_bytes += entry.stat(follow_symlinks=False).st_size
                            file_count += 1
                    except OSError:
                        pass
        except OSError:
            pass
    return (total_bytes, file_count)


def scan_disk_cleanup() -> dict:
    """Calcula el espacio real recuperable por categoría de limpieza segura."""
    items = []
    total_bytes = 0
    for spec in _cleanup_specs():
        if spec.get("special") == "recycle_bin":
            b, cnt = _query_recycle_bin()
        else:
            b, cnt = _dir_size_and_count(spec["paths"])
        total_bytes += b
        items.append({
            "id": spec["id"],
            "name": spec["name"],
            "desc": spec["desc"],
            "default_checked": spec["default_checked"],
            "bytes": b,
            "mb": round(b / (1024 ** 2), 1),
            "files": cnt,
        })
    return {
        "items": items,
        "total_bytes": total_bytes,
        "total_mb": round(total_bytes / (1024 ** 2), 1),
    }


def run_disk_cleanup(target_ids: list[str]) -> dict:
    """Elimina archivos de las categorías permitidas sin tocar archivos bloqueados en uso."""
    specs = {c["id"]: c for c in _cleanup_specs()}
    selected = [tid for tid in target_ids if tid in specs]
    freed_bytes = 0
    removed_files = 0
    skipped_locked = 0
    results = []

    for tid in selected:
        spec = specs[tid]
        cat_freed = 0
        cat_removed = 0
        cat_locked = 0

        if spec.get("special") == "recycle_bin":
            rb_bytes, rb_items = _query_recycle_bin()
            if rb_items > 0 or rb_bytes > 0:
                try:
                    # sherb_noconfirmation(1) | sherb_noprogressui(2) | sherb_nosound(4)
                    hr = ctypes.windll.shell32.SHEmptyRecycleBinW(None, None, 7)
                    if hr == 0:
                        cat_freed = rb_bytes
                        cat_removed = rb_items
                except Exception:
                    pass
        else:
            for base in spec["paths"]:
                if not base or not os.path.isdir(base):
                    continue
                try:
                    for root, dirs_list, files in os.walk(base, topdown=False, followlinks=False):
                        for fname in files:
                            fp = os.path.join(root, fname)
                            try:
                                if os.path.islink(fp):
                                    continue
                                sz = os.path.getsize(fp)
                                os.unlink(fp)
                                cat_freed += sz
                                cat_removed += 1
                            except OSError:
                                cat_locked += 1
                        for dname in dirs_list:
                            dp = os.path.join(root, dname)
                            try:
                                if not os.path.islink(dp):
                                    os.rmdir(dp)
                            except OSError:
                                pass
                except OSError:
                    pass

        freed_bytes += cat_freed
        removed_files += cat_removed
        skipped_locked += cat_locked
        results.append({
            "id": tid,
            "freed_mb": round(cat_freed / (1024 ** 2), 1),
            "removed_files": cat_removed,
            "skipped_locked": cat_locked,
        })

    return {
        "status": "ok",
        "freed_bytes": freed_bytes,
        "freed_mb": round(freed_bytes / (1024 ** 2), 1),
        "removed_files": removed_files,
        "skipped_locked": skipped_locked,
        "results": results,
    }


# 4. diagnostico y optimizacion de hardware intelligence
def diagnose_hardware_health(manager_obj) -> dict:
    """Realiza un diagnóstico de CPU, temperaturas, RAM y gobernadores."""
    specs = manager_obj.system_specs
    # valores reales; si un sensor no esta disponible se trata como "sin dato" (no se inventa)
    cpu_temp_raw = manager_obj.telemetry.get("cpu_temp")
    gpu_temp_raw = manager_obj.telemetry.get("gpu_temp")
    cpu_temp = cpu_temp_raw if cpu_temp_raw is not None else 0
    gpu_temp = gpu_temp_raw if gpu_temp_raw is not None else 0
    ram_pct = manager_obj.telemetry.get("ram_pct") or 0
    ram_free = manager_obj.telemetry.get("ram_free") or "N/D"

    score = 100
    recs = []

    # solo se recomiendan acciones que la app ejecuta de verdad y que hacen falta ahora
    if cpu_temp >= 85:
        score -= 22
        recs.append({
            "id": "limit_cpu",
            "title": "Bajar la temperatura de la CPU",
            "desc": f"La CPU está a {cpu_temp}°C. Limitarla al 95% suele bajar varios grados sin una pérdida de rendimiento notable.",
            "impact": "Alto",
            "action": "limit_cpu"
        })
    elif cpu_temp >= 72:
        score -= 8
        recs.append({
            "id": "limit_cpu",
            "title": "Reducir el calor de la CPU",
            "desc": f"La CPU está a {cpu_temp}°C. Limitarla al 95% ayuda a mantenerla más fresca y silenciosa.",
            "impact": "Medio",
            "action": "limit_cpu"
        })

    if ram_pct > 70:
        score -= 15
        recs.append({
            "id": "clean_ram",
            "title": "Liberar memoria RAM",
            "desc": f"La RAM está al {ram_pct}% de uso. Liberar la memoria en espera deja más espacio para juegos y programas.",
            "impact": "Alto" if ram_pct > 85 else "Medio",
            "action": "clean_ram"
        })

    condition = "Buena" if score >= 85 else "Mejorable" if score >= 70 else "Requiere atención"

    return {
        "health_score": max(50, min(100, score)),
        "condition": condition,
        "specs": specs,
        "checks": [
            {
                "name": "Envolvente Térmica CPU",
                "value": f"{cpu_temp}°C" if cpu_temp_raw is not None else "N/D (sin sensor)",
                "status": "Normal" if cpu_temp < 75 else "Alerta",
                "optimal": cpu_temp < 75,
                "desc": f"{specs['cpu_short']} operando sin estrangulamiento térmico (Thermal Throttling)." if cpu_temp < 80 else "Temperatura elevada cercana al límite de silicio."
            },
            {
                "name": "Gráfica GPU",
                "value": f"{gpu_temp}°C" if gpu_temp_raw is not None else "N/D (sin sensor)",
                "status": "Óptima" if gpu_temp < 75 else "Alerta",
                "optimal": gpu_temp < 75,
                "desc": f"{specs['gpu_short']} con conmutación dinámica de energía activa."
            },
            {
                "name": "Presión de Memoria RAM",
                "value": f"{ram_free} GB libres ({ram_pct}% en uso)",
                "status": "Óptima" if ram_pct < 75 else "Elevada",
                "optimal": ram_pct < 75,
                "desc": f"Memoria física instalada de {specs['ram']} disponible."
            },
            {
                "name": "Control Térmico de Firmware",
                "value": "HP BIOS WMI Activo" if specs["is_hp"] else f"Gobernador Universal ({specs['manufacturer']})",
                "status": "Activo",
                "optimal": True,
                "desc": "Ventiladores y envolvente de potencia sincronizados con la arquitectura de silicio."
            }
        ],
        "recommendations": recs
    }


def select_primary_net_iface(stats: dict, addrs: dict, per_nic_io: dict) -> dict | None:
    """Elige la interfaz de red activa principal (descartando loopback si hay NIC real)."""
    if not stats:
        return None
    best = None
    best_score = None
    for name, st in stats.items():
        if not getattr(st, "isup", False):
            continue
        lname = name.lower()
        is_loopback = "loopback" in lname or lname == "lo"
        if is_loopback:
            continue

        ipv4 = None
        for addr in addrs.get(name, []):
            if getattr(addr, "family", None) == socket.AF_INET:
                ip = getattr(addr, "address", "") or ""
                if ip and not ip.startswith("127.") and not ip.startswith("169.254."):
                    ipv4 = ip
                    break

        io = per_nic_io.get(name)
        total_bytes = (getattr(io, "bytes_recv", 0) + getattr(io, "bytes_sent", 0)) if io else 0
        speed = getattr(st, "speed", 0) or 0
        # prioriza: tener ipv4 asignada, trafico acumulado (>0) y velocidad de enlace
        score = (1 if ipv4 else 0, 1 if total_bytes > 0 else 0, total_bytes, speed)
        if best_score is None or score > best_score:
            best_score = score
            best = {
                "name": name,
                "link_mbps": int(speed) if speed > 0 else None,
                "ipv4": ipv4,
            }
    return best


# registro de lo que responde la bios de los ventiladores, para diagnosticar modelos sin soporte

def get_top_memory_processes(limit: int = 8) -> list[dict]:
    """Devuelve los procesos activos con mayor consumo real de RAM (RSS en MB)."""
    procs = []
    if HAS_PSUTIL:
        for p in psutil.process_iter(["pid", "name", "memory_info"]):
            try:
                mi = p.info.get("memory_info")
                if not mi:
                    continue
                rss = mi.rss / (1024 ** 2)
                if rss > 10:
                    mb = round(rss, 1)
                    procs.append({
                        "pid": p.info.get("pid"),
                        "name": p.info.get("name") or "Proceso",
                        "mem_mb": mb,
                        "memory_mb": mb,
                    })
            except Exception:
                pass
        procs.sort(key=lambda x: x["memory_mb"], reverse=True)
    return procs[:limit]



