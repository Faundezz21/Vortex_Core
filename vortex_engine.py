# punto de entrada y orquestacion principal de vortexcore hub
import sys
import os
import time
import ctypes
import threading
import subprocess
from http.server import ThreadingHTTPServer
import hw_sensors
import fps_monitor
import game_overlay
import spotify_overlay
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
from audio_eq_engine import (
    get_audio_mixer_data, set_app_volume_state, set_master_volume_state,
    set_mic_volume_state, get_current_eq_state, apply_eq_preset_name,
    get_apo_status, install_equalizer_apo, sync_saved_audio_eq_to_apo,
)
from system_maintenance import (
    get_system_specs, get_startup_apps, toggle_startup_app,
    SAFE_DEBLOAT_CATALOG, get_installed_debloat_apps, remove_debloat_apps,
    CLEANUP_CATEGORY_IDS, scan_disk_cleanup, run_disk_cleanup,
    diagnose_hardware_health, select_primary_net_iface, get_top_memory_processes,
)
from window_launcher import (
    CREATE_NO_WINDOW, PORT, is_admin, get_app_dir, get_app_version,
    APP_VERSION, request_admin_elevation, launch_update_installer,
    launch_or_focus_window, check_and_focus_existing_instance,
    close_all_suite_windows, run_native_loop,
)
from power_manager import (
    DefaultGUIDs, set_windows_power_overlay, FanLog, _fan_script_info,
    ISSUES_URL, desktop_dir, fan_report_text, fan_issue_url,
    peripherals_cfg, VortexCoreManager,
)
from http_server import (
    _clamp_int, _clamp_float, _sanitize_curve,
    ALLOWED_HOSTS, ALLOWED_ORIGINS, MAX_BODY_BYTES, VortexHttpHandler,
)

# modo linea de comandos para el instalador: "--set-autostart on|off", "--setup-apo" o "--setup-vigem"
_CLI_MODE = __name__ == "__main__" and ("--set-autostart" in sys.argv or "--setup-apo" in sys.argv or "--setup-vigem" in sys.argv)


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
def _is_exe_running(exe_name: str) -> bool:
    try:
        import psutil
        target = exe_name.lower()
        return any((p.info.get("name") or "").lower() == target for p in psutil.process_iter(["name"]))
    except Exception:
        return True


# modo juego: rendimiento automatico mientras hay un juego en primer plano
gamemode = None if manager is None else game_mode.GameMode(
    get_profile=lambda: manager.current_profile,
    set_profile=manager.set_profile,
    get_snapshot=fps_mon.snapshot,
    is_manual=lambda: manager.current_profile == "MANUAL",
    fps_start=lambda: fps_mon.start("gamemode"),
    fps_stop=lambda: fps_mon.stop("gamemode"),
    is_app_running=_is_exe_running)
overlay = None if manager is None else game_overlay.GameOverlay(
    lambda: manager.telemetry, fps_mon, get_net=net_mon.snapshot)
spotify_hud = None if manager is None else spotify_overlay.SpotifyOverlay(
    fps_mon,
    get_theme=lambda: overlay._theme_key if overlay else "vortex",
    get_game_hud_rect=lambda: overlay.visible_rect() if overlay else None,
)
auto_hz = None if manager is None else display_manager.AutoHzWatcher()
ds_bridge = None if manager is None else dualsense_bridge.DualSenseBridge(enabled=True)
_tray_ref = None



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
            close_all_suite_windows()
        except Exception:
            pass
        try:
            spotify_overlay._GSMTC.stop()
        except Exception:
            pass
        try:
            if hasattr(manager, "_ps_worker") and manager._ps_worker is not None:
                manager._ps_worker.stop()
        except Exception:
            pass
        try:
            if ds_bridge is not None:
                ds_bridge.stop()
        except Exception:
            pass
        try:
            if gamemode is not None:
                gamemode.stop()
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
    spotify_hud.start()
    update_checker.notify = tray.notify
    update_checker.start()
    gamemode.start()
    ds_bridge.start()
    try:
        import owner_telemetry
        owner_telemetry.start_heartbeat_daemon(manager.system_specs, APP_VERSION)
    except ImportError:
        pass

    # si se inicia automaticamente con windows (--minimized o --tray), inicia oculta en bandeja
    is_minimized = any(arg in sys.argv for arg in ["--minimized", "--tray", "-m"])
    if not run_native_loop(is_minimized=is_minimized):
        if not is_minimized:
            launch_or_focus_window()
        try:
            while True:
                time.sleep(1)
        except KeyboardInterrupt:
            pass

    manager.running = False
    try:
        spotify_overlay._GSMTC.stop()
    except Exception:
        pass
    try:
        if hasattr(manager, "_ps_worker") and manager._ps_worker is not None:
            manager._ps_worker.stop()
    except Exception:
        pass
    server.shutdown()
