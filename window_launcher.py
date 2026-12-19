# gestion de ventana nativa edge webview, icono win32 e instalador de actualizaciones
import sys
import os
import time
import ctypes
from ctypes import wintypes
import threading
import subprocess

try:
    import webview
except Exception:
    webview = None

CREATE_NO_WINDOW = 0x08000000
PORT = 8765
_native_window = None
_allow_close = False


def is_admin() -> bool:
    try:
        return ctypes.windll.shell32.IsUserAnAdmin() != 0
    except Exception:
        return False


def get_app_dir() -> str:
    if getattr(sys, "frozen", False):
        if hasattr(sys, "_MEIPASS"):
            return sys._MEIPASS
        return os.path.dirname(os.path.abspath(sys.executable))
    return os.path.dirname(os.path.abspath(__file__))


def get_app_version() -> str:
    try:
        with open(os.path.join(get_app_dir(), "VERSION"), encoding="utf-8") as vf:
            return vf.read().strip() or "dev"
    except OSError:
        return "dev"


APP_VERSION = get_app_version()


def request_admin_elevation():
    if not is_admin():
        params = " ".join([f'"{arg}"' for arg in sys.argv[1:]])
        if getattr(sys, "frozen", False):
            ret = ctypes.windll.shell32.ShellExecuteW(
                None, "runas", sys.executable, params, None, 1
            )
        else:
            script = os.path.abspath(sys.argv[0])
            ret = ctypes.windll.shell32.ShellExecuteW(
                None, "runas", sys.executable, f'"{script}" {params}', None, 1
            )
        if ret > 32:
            sys.exit(0)


_launch_lock = threading.Lock()
_last_launch_time = 0.0
_window_hicons = None


def _find_suite_window_hwnd():
    """Localiza el HWND de la ventana nativa de VortexCore Hub (descartando pestañas del navegador)."""
    try:
        user32 = ctypes.windll.user32
        found_hwnd = None

        def enum_proc(hwnd, lparam):
            nonlocal found_hwnd
            if not user32.IsWindow(hwnd):
                return True
            length = user32.GetWindowTextLengthW(hwnd)
            if length > 0:
                buff = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, buff, length + 1)
                val_low = buff.value.lower()
                is_suite_title = (val_low == "vortexcore hub" or "vortexcore hub // clean hardware suite" in val_low) or (
                    "clean hardware suite" in val_low and "vortexcore" in val_low
                )
                is_excluded = any(bad in val_low for bad in (
                    "github", "release ", "faundezz21", "tray", "vch_", "setup", "instalador", "downloads", "descargas"
                ))
                if is_suite_title and not is_excluded:
                    rect = wintypes.RECT()
                    user32.GetWindowRect(hwnd, ctypes.byref(rect))
                    w = rect.right - rect.left
                    h = rect.bottom - rect.top
                    if user32.IsIconic(hwnd) or (w > 200 and h > 200):
                        found_hwnd = hwnd
                        return False
            return True

        EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
        user32.EnumWindows(EnumWindowsProc(enum_proc), 0)
        return found_hwnd
    except Exception:
        return None


def close_all_suite_windows():
    """Cierra la ventana nativa pywebview y cualquier proceso Edge dedicado al perfil de VortexCore Hub."""
    global _allow_close, _native_window
    _allow_close = True
    if _native_window is not None:
        try:
            _native_window.destroy()
        except Exception:
            pass
        _native_window = None
    try:
        user32 = ctypes.windll.user32
        hwnds = []

        def enum_proc(hwnd, lparam):
            if not user32.IsWindow(hwnd):
                return True
            length = user32.GetWindowTextLengthW(hwnd)
            if length > 0:
                buff = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, buff, length + 1)
                val_low = buff.value.lower()
                if "vortexcore hub" in val_low and not any(bad in val_low for bad in ("github", "faundezz21", "setup", "instalador")):
                    hwnds.append(hwnd)
            return True

        EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
        user32.EnumWindows(EnumWindowsProc(enum_proc), 0)
        for h in hwnds:
            user32.PostMessageW(h, 0x0010, 0, 0)  # WM_CLOSE
    except Exception:
        pass
    try:
        import psutil
        target_tag = "vortexcorehub\\profile"
        procs = []
        for p in psutil.process_iter(["name", "cmdline"]):
            try:
                nm = (p.info.get("name") or "").lower()
                if nm != "msedge.exe":
                    continue
                cmd = " ".join(p.info.get("cmdline") or []).lower().replace("/", "\\")
                if target_tag in cmd:
                    p.terminate()
                    procs.append(p)
            except Exception:
                pass
        if procs:
            psutil.wait_procs(procs, timeout=0.6)
    except Exception:
        pass


def apply_window_icon(hwnd):
    """Fuerza el icono oficial (vortex_icon.ico) en la barra de título y barra de tareas de la ventana."""
    global _window_hicons
    if not hwnd:
        return
    try:
        icon_path = os.path.abspath(os.path.join(get_app_dir(), "vortex_icon.ico"))
        if not os.path.isfile(icon_path):
            return
        user32 = ctypes.windll.user32
        user32.LoadImageW.argtypes = [wintypes.HINSTANCE, wintypes.LPCWSTR, wintypes.UINT, ctypes.c_int, ctypes.c_int, wintypes.UINT]
        user32.LoadImageW.restype = wintypes.HANDLE
        user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
        user32.SendMessageW.restype = ctypes.c_longlong

        if _window_hicons is None:
            sm_cx = user32.GetSystemMetrics(49) or 16
            sm_cy = user32.GetSystemMetrics(50) or 16
            lg_cx = user32.GetSystemMetrics(11) or 32
            lg_cy = user32.GetSystemMetrics(12) or 32
            h_sm = user32.LoadImageW(0, icon_path, 1, sm_cx, sm_cy, 0x00000010)
            h_lg = user32.LoadImageW(0, icon_path, 1, lg_cx, lg_cy, 0x00000010)
            _window_hicons = (h_sm, h_lg)

        h_sm, h_lg = _window_hicons
        WM_SETICON = 0x0080
        if h_sm:
            user32.SendMessageW(hwnd, WM_SETICON, 0, int(h_sm))
        if h_lg:
            user32.SendMessageW(hwnd, WM_SETICON, 1, int(h_lg))
    except Exception:
        pass


def _refresh_edge_icon_cache(user_data: str):
    """Invalida la caché de favicons de Edge si cambió la versión o el icono."""
    try:
        icon_path = os.path.abspath(os.path.join(get_app_dir(), "vortex_icon.ico"))
        icon_sig = f"{APP_VERSION}:{os.path.getsize(icon_path) if os.path.isfile(icon_path) else 0}"
        marker = os.path.join(user_data, ".icon_sig")
        prev = ""
        if os.path.isfile(marker):
            with open(marker, encoding="utf-8", errors="ignore") as f:
                prev = f.read().strip()
        if prev != icon_sig:
            default_dir = os.path.join(user_data, "Default")
            for fname in ("Favicons", "Favicons-journal"):
                fpath = os.path.join(default_dir, fname)
                if os.path.isfile(fpath):
                    try:
                        os.remove(fpath)
                    except Exception:
                        pass
            with open(marker, "w", encoding="utf-8") as f:
                f.write(icon_sig)
    except Exception:
        pass


def focus_existing_window() -> bool:
    """Busca la ventana gráfica de VortexCore Hub en Windows y la trae al frente."""
    try:
        user32 = ctypes.windll.user32
        kernel32 = ctypes.windll.kernel32
        found_hwnd = _find_suite_window_hwnd()

        if found_hwnd:
            apply_window_icon(found_hwnd)
            # si estaba oculta o minimizada, mostrar y restaurar
            if not user32.IsWindowVisible(found_hwnd):
                user32.ShowWindow(found_hwnd, 5)  # SW_SHOW
            if user32.IsIconic(found_hwnd):
                user32.ShowWindow(found_hwnd, 9)  # SW_RESTORE
            else:
                user32.ShowWindow(found_hwnd, 5)  # SW_SHOW

            # forzar foco al frente (foreground) superando restricciones de foco en windows
            fore_hwnd = user32.GetForegroundWindow()
            if fore_hwnd != found_hwnd:
                fore_thread = user32.GetWindowThreadProcessId(fore_hwnd, None)
                cur_thread = kernel32.GetCurrentThreadId()
                if fore_thread != cur_thread:
                    user32.AttachThreadInput(cur_thread, fore_thread, True)
                    user32.BringWindowToTop(found_hwnd)
                    user32.SetForegroundWindow(found_hwnd)
                    user32.AttachThreadInput(cur_thread, fore_thread, False)
                else:
                    user32.BringWindowToTop(found_hwnd)
                    user32.SetForegroundWindow(found_hwnd)
            else:
                user32.BringWindowToTop(found_hwnd)
                user32.SetForegroundWindow(found_hwnd)
            return True
    except Exception:
        pass
    return False


def _prune_profile_junk(user_data: str) -> None:
    """Elimina cachés y volcados pesados acumulados en el perfil Edge sin tocar preferencias."""
    import shutil
    targets = (
        os.path.join(user_data, "Crashpad", "reports"),
        os.path.join(user_data, "BrowserMetrics"),
        os.path.join(user_data, "GrShaderCache"),
        os.path.join(user_data, "ShaderCache"),
        os.path.join(user_data, "Default", "Code Cache"),
        os.path.join(user_data, "Default", "GPUCache"),
        os.path.join(user_data, "Default", "Service Worker", "CacheStorage"),
    )
    for d in targets:
        if os.path.isdir(d):
            try:
                shutil.rmtree(d, ignore_errors=True)
            except Exception:
                pass


def _hub_url() -> str:
    try:
        _build_tag = int(os.path.getmtime(os.path.join(get_app_dir(), "vortex-hub", "app.js")))
    except Exception:
        _build_tag = int(time.time())
    return f"http://127.0.0.1:{PORT}/?v={APP_VERSION}&b={_build_tag}"


def run_native_loop(is_minimized: bool = False) -> bool:
    """Inicia la ventana nativa WebView2 embebida con pywebview en el hilo principal."""
    global _native_window, _allow_close
    if webview is None:
        return False
    wv_dir = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub", "WebView2")
    os.makedirs(wv_dir, exist_ok=True)
    ico_path = os.path.join(get_app_dir(), "vortex_icon.ico")
    try:
        win = webview.create_window(
            "VortexCore Hub",
            url=_hub_url(),
            width=1260,
            height=820,
            min_size=(960, 620),
            background_color="#070a10",
            hidden=bool(is_minimized),
        )
        _native_window = win
        _allow_close = False

        def _on_closing():
            if not _allow_close:
                try:
                    win.hide()
                except Exception:
                    pass
                return False
            return True

        def _on_loaded():
            hwnd = _find_suite_window_hwnd()
            if hwnd:
                apply_window_icon(hwnd)

        win.events.closing += _on_closing
        win.events.loaded += _on_loaded
        webview.start(
            gui="edgechromium",
            private_mode=False,
            storage_path=wv_dir,
            icon=ico_path if os.path.isfile(ico_path) else None,
        )
        return True
    except Exception:
        _native_window = None
        return False


def launch_native_window():
    if focus_existing_window():
        return

    edge_paths = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    edge_exe = next((p for p in edge_paths if os.path.isfile(p)), "msedge.exe")
    url = _hub_url()
    user_data = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub", "Profile")
    os.makedirs(user_data, exist_ok=True)
    _refresh_edge_icon_cache(user_data)
    threading.Thread(target=_prune_profile_junk, args=(user_data,), daemon=True).start()

    args = [
        edge_exe,
        f"--app={url}",
        f"--user-data-dir={user_data}",
        "--disk-cache-size=1",
        "--new-window",
        "--no-first-run",
        "--no-default-browser-check",
        "--window-size=1260,820",
        "--disable-extensions",
        "--disable-background-networking"
    ]
    subprocess.Popen(args)

    def _apply_icon_when_ready():
        for _ in range(28):
            time.sleep(0.25)
            hwnd = _find_suite_window_hwnd()
            if hwnd:
                apply_window_icon(hwnd)
                break

    threading.Thread(target=_apply_icon_when_ready, daemon=True).start()


# ejecuta el instalador verificado en un proceso aparte y cierra la app para que pueda reemplazarse
def launch_update_installer(setup_path: str):
    q = lambda v: str(v).replace("'", "''")
    app_exe = sys.executable
    was_visible = False
    try:
        hwnd = _find_suite_window_hwnd()
        if hwnd:
            was_visible = bool(ctypes.windll.user32.IsWindowVisible(hwnd) and not ctypes.windll.user32.IsIconic(hwnd))
            ctypes.windll.user32.PostMessageW(hwnd, 0x0010, 0, 0)
    except Exception:
        pass
    relaunch_arg = "" if was_visible else " -ArgumentList '--minimized'"
    verb_arg = "" if is_admin() else " -Verb RunAs"
    ps = (
        f"Wait-Process -Id {os.getpid()} -Timeout 25 -ErrorAction SilentlyContinue; "
        f"Get-Process -Name 'VortexCoreHub','PresentMon' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; "
        f"Start-Process -FilePath '{q(setup_path)}' -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS'{verb_arg} -Wait; "
        f"Start-Process -FilePath '{q(app_exe)}' -WorkingDirectory '{q(os.path.dirname(app_exe))}'{relaunch_arg}"
    )
    cmd = ["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-Command", ps]
    flags = 0x00000008 | 0x00000200 | CREATE_NO_WINDOW  # detached, nuevo grupo y sin ventana
    try:
        # sale del job de la tarea programada para no morir cuando la app se cierre
        subprocess.Popen(cmd, creationflags=flags | 0x01000000, close_fds=True)
    except OSError:
        # si el job no permite salir, wmi crea el proceso fuera de el
        line = subprocess.list2cmdline(cmd).replace("'", "''")
        subprocess.run(["powershell", "-NoProfile", "-Command",
                        f"Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{CommandLine='{line}'}} | % {{ if ($_.ReturnValue) {{ exit 1 }} }}"],
                       creationflags=CREATE_NO_WINDOW, capture_output=True, timeout=30, check=True)
    threading.Timer(1.2, lambda: os._exit(0)).start()


def launch_or_focus_window():
    """
    Garantiza una ÚNICA ventana abierta. Si el usuario hace doble clic o
    múltiples clics seguidos, solo se restaura o enfoca la ventana existente,
    impidiendo la apertura de procesos duplicados.
    """
    global _last_launch_time
    with _launch_lock:
        if _native_window is not None:
            try:
                _native_window.show()
                _native_window.restore()
            except Exception:
                pass
            focus_existing_window()
            return

        # 1. si la ventana ya existe, enfocarla de inmediato
        if focus_existing_window():
            return

        now = time.time()
        # 2. si se solicito abrir hace menos de 2.2 segundos, esperar a que aparezca la ventana en vez de lanzar otra
        if now - _last_launch_time < 2.2:
            for _ in range(6):
                time.sleep(0.25)
                if focus_existing_window():
                    return
            return

        _last_launch_time = now
        launch_native_window()


def check_and_focus_existing_instance():
    """
    Si VortexCore Hub ya se encuentra abierto, envía una petición local
    para enfocar la ventana existente y termina el nuevo proceso de inmediato.
    """
    import urllib.request
    try:
        req = urllib.request.Request(f"http://127.0.0.1:{PORT}/api/focus_window", data=b"{}", method="POST",
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=1.2) as resp:
            if resp.status == 200:
                print("VortexCore Hub ya está activo. Enfocando ventana existente...")
                sys.exit(0)
    except Exception:
        pass


