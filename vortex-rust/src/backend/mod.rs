// coordinador central autonomo en rust (watchdog bios hp, puente dualsense usb/bt + vigem, audio com y bandeja win32)
pub mod audio_startup;
pub mod cleanup;
pub mod display;
pub mod dualsense;
pub mod hardware;
pub mod overlays;
pub mod tray;

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

use audio_startup::{
    detect_steam_and_active_game, eq_preset_gains, get_default_audio_output_name,
    get_master_volume_com, is_apo_installed, is_vortex_autostart_enabled, list_audio_app_sessions,
    list_audio_output_devices, list_startup_apps, set_audio_app_volume,
    set_default_audio_output_com, set_device_app_volume, set_device_volume_com,
    set_master_volume_com, set_vortex_autostart, toggle_startup_app, write_apo_eq,
    AudioAppSession, AudioOutputDevice, StartupApp,
};
use cleanup::{
    clean_selected_leftovers, remove_uwp_bloat, run_deep_refresh_native, run_selected_cleanup,
    scan_deep_leftovers_native, scan_disk_categories, scan_uwp_bloat, CleanupCategory,
    LeftoverItem, UwpApp,
};
use display::{
    apply_monitor_layout, connect_monitor, detect_projection_mode, disconnect_monitor,
    enumerate_monitors, get_brightness, place_monitor_relative, set_brightness, set_monitor_hz,
    set_monitor_resolution, set_primary_monitor, set_projection_mode,
    show_identify_overlays_native, solo_monitor, MonitorEntry,
};
use dualsense::{
    install_vigembus_driver, load_ds_config, open_bluetooth_pairing_panel, save_ds_config,
    send_dualsense_output_now, spawn_dualsense_bridge, DualSenseBridgeHandle, DualSenseConfig,
    GamepadStatus,
};
use hardware::{
    apply_manual_limits_native, apply_network_boost_native, apply_profile_native,
    clean_ram_native, collect_snapshot, interpolate_fan_curve, measure_internet_ping_ms,
    query_hp_bios_sensors, read_acpi_battery_health, read_connected_usb_peripherals,
    read_smbios_names, set_hp_fan_mode, HardwareSnapshot,
};
use overlays::{
    control_spotify_app_volume, load_hud_configs, poll_spotify_state, save_hud_configs,
    spotify_transport_native, FpsMonitor, FpsSnapshot, GameHudConfig, SpotifyHudConfig,
    SpotifyTrackState,
};

#[derive(Clone, Default)]
pub struct EngineState {
    pub hw: HardwareSnapshot,
    pub cpu_history: Vec<f32>,
    pub gpu_history: Vec<f32>,
    pub current_profile: String,
    pub manual_curve: [i32; 8],
    pub game_mode_auto: bool,
    pub gamepad: GamepadStatus,
    pub ds_cfg: DualSenseConfig,
    pub monitors: Vec<MonitorEntry>,
    pub projection_mode: String,
    pub brightness: i32,
    pub apo_ready: bool,
    pub eq_enabled: bool,
    pub active_eq_preset: String,
    pub audio_device_name: String,
    pub audio_devices: Vec<AudioOutputDevice>,
    pub master_vol: i32,
    pub master_muted: bool,
    pub audio_apps: Vec<AudioAppSession>,
    pub tray_temp_icon: bool,
    pub startup_apps: Vec<StartupApp>,
    pub autostart_vortex: bool,
    pub cleanup_cats: Vec<CleanupCategory>,
    pub leftovers: Vec<LeftoverItem>,
    pub leftovers_scanned: bool,
    pub uwp_apps: Vec<UwpApp>,
    pub game_hud: GameHudConfig,
    pub spotify_hud: SpotifyHudConfig,
    pub spotify_track: SpotifyTrackState,
    pub fps_snap: FpsSnapshot,
    pub accent_key: String,
    pub busy: bool,
    pub status_msg: String,
}

#[derive(Clone)]
pub struct VortexBackend {
    pub state: Arc<Mutex<EngineState>>,
    pub fps_mon: Arc<FpsMonitor>,
    pub ds_handle: Arc<DualSenseBridgeHandle>,
}

impl VortexBackend {
    pub fn start() -> Self {
        let mv_init = get_master_volume_com().unwrap_or((80, false));
        let (gh_cfg, sp_cfg) = load_hud_configs();
        let ds_init = load_ds_config();
        let fps_mon = FpsMonitor::new();
        fps_mon.set_wanted(gh_cfg.enabled);
        let initial = EngineState {
            current_profile: String::from("DEFAULT"),
            manual_curve: [12, 18, 26, 34, 45, 58, 74, 90],
            game_mode_auto: true,
            ds_cfg: ds_init,
            brightness: 80,
            apo_ready: is_apo_installed(),
            eq_enabled: true,
            active_eq_preset: String::from("Plano (0 dB)"),
            audio_device_name: get_default_audio_output_name(),
            master_vol: mv_init.0,
            master_muted: mv_init.1,
            autostart_vortex: is_vortex_autostart_enabled(),
            game_hud: gh_cfg,
            spotify_hud: sp_cfg,
            accent_key: String::from("cyan"),
            status_msg: String::from("VortexCore Hub listo."),
            ..Default::default()
        };
        let state = Arc::new(Mutex::new(initial));
        let ds_handle = Arc::new(spawn_dualsense_bridge(Arc::clone(&state)));

        let bg = Arc::clone(&state);
        let fps_bg = Arc::clone(&fps_mon);
        thread::spawn(move || {
            let (mfg, model) = read_smbios_names();
            let os_name = System::long_os_version().unwrap_or_else(|| "Windows 11".into());
            let mut sys = System::new_all();
            let mut disks = Disks::new_with_refreshed_list();
            let mut nets = Networks::new_with_refreshed_list();
            let (mut cached_cpu_temp, mut fan1_rpm, mut fan2_rpm) =
                query_hp_bios_sensors(&mfg, &model);
            let mut cached_ping = measure_internet_ping_ms();
            let mut cached_usb = read_connected_usb_peripherals();
            let mut cached_bat_health = read_acpi_battery_health();
            let mut last_bat_health = Instant::now();
            let mut fan_mode = String::from("Automático");
            let mut last_slow = Instant::now();
            let mut last_fan_keepalive = Instant::now();
            let mut auto_boosted_for_game = false;
            let mut manual_turbo_on = false;

            let my_exe = std::env::current_exe().ok();
            let startup_len = my_exe
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            let startup_mtime = my_exe
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok());
            let dev_dist_exe = std::path::PathBuf::from(
                r"D:\Programacion\laragon\www\omen\dist\VortexCoreHub\VortexCoreHub.exe",
            );

            let mons = enumerate_monitors();
            let init_proj = detect_projection_mode(&mons);
            let br = get_brightness().unwrap_or(80);
            let st_apps = list_startup_apps();
            let cats = scan_disk_categories();
            let init_audio_devs = list_audio_output_devices(&sys);
            let (steam_init, game_init) = detect_steam_and_active_game(&sys);
            if let Ok(mut g) = bg.lock() {
                g.monitors = mons;
                g.projection_mode = init_proj;
                g.brightness = br;
                g.startup_apps = st_apps;
                g.cleanup_cats = cats;
                if let Some(def) = init_audio_devs.iter().find(|d| d.is_default) {
                    g.audio_device_name = def.name.clone();
                    g.master_vol = def.volume_pct;
                    g.master_muted = def.muted;
                }
                g.audio_devices = init_audio_devs;
                g.gamepad.steam_running = steam_init;
                g.gamepad.active_game = game_init;
            }

            loop {
                if last_slow.elapsed() >= Duration::from_secs(4) {
                    let (ct, f1, f2) = query_hp_bios_sensors(&mfg, &model);
                    cached_cpu_temp = ct.or(cached_cpu_temp);
                    fan1_rpm = f1.or(fan1_rpm);
                    fan2_rpm = f2.or(fan2_rpm);
                    cached_ping = measure_internet_ping_ms().or(cached_ping);
                    cached_usb = read_connected_usb_peripherals();
                    if last_bat_health.elapsed() >= Duration::from_secs(24) {
                        let bh = read_acpi_battery_health();
                        if bh.present {
                            cached_bat_health = bh;
                        }
                        last_bat_health = Instant::now();
                    }

                    // auto-reinicio silencioso si hay una nueva compilacion en disco o en dist\VortexCoreHub
                    if let (Some(me), Some(st_mt)) = (my_exe.as_ref(), startup_mtime) {
                        let cand = if dev_dist_exe.is_file() {
                            &dev_dist_exe
                        } else {
                            me
                        };
                        if let Ok(meta) = std::fs::metadata(cand)
                            && let Ok(mt) = meta.modified()
                            && mt.elapsed().unwrap_or_default() >= Duration::from_secs(2)
                        {
                            let newer = mt
                                .duration_since(st_mt)
                                .map(|d| d >= Duration::from_secs(2))
                                .unwrap_or(false);
                            if newer && (meta.len() != startup_len || cand != me) {
                                if cand != me {
                                    let bak = me.with_extension("old.bak");
                                    let _ = std::fs::remove_file(&bak);
                                    let _ = std::fs::rename(me, &bak);
                                    if std::fs::copy(cand, me).is_ok() {
                                        fps_bg.set_wanted(false);
                                        tray::relaunch_updated_binary(me);
                                    }
                                } else {
                                    fps_bg.set_wanted(false);
                                    tray::relaunch_updated_binary(me);
                                }
                            }
                        }
                    }

                    let (steam_now, active_game_now) = detect_steam_and_active_game(&sys);

                    let (gm_auto, cur_prof, m_curve, cur_fmode) = bg
                        .lock()
                        .map(|g| {
                            (
                                g.game_mode_auto,
                                g.current_profile.clone(),
                                g.manual_curve,
                                g.hw.fan_mode.clone(),
                            )
                        })
                        .unwrap_or((false, "DEFAULT".into(), [50; 8], String::new()));

                    if gm_auto {
                        if active_game_now.is_some() && !auto_boosted_for_game {
                            let _ = apply_profile_native(&mfg, &model, "PERFORMANCE");
                            auto_boosted_for_game = true;
                            if let Ok(mut g) = bg.lock() {
                                g.current_profile = "PERFORMANCE".into();
                                g.hw.fan_mode = "TURBO (100%)".into();
                                g.status_msg = format!(
                                    "Juego detectado ({}): modo Rendimiento y turbina al 100%.",
                                    active_game_now.as_deref().unwrap_or("Juego")
                                );
                            }
                        } else if active_game_now.is_none() && auto_boosted_for_game {
                            let _ = apply_profile_native(&mfg, &model, "DEFAULT");
                            auto_boosted_for_game = false;
                            if let Ok(mut g) = bg.lock() {
                                g.current_profile = "DEFAULT".into();
                                g.hw.fan_mode = "Automático".into();
                                g.status_msg = "Juego cerrado: restaurado modo Equilibrado.".into();
                            }
                        }
                    }

                    if (cur_prof == "PERFORMANCE" || cur_fmode.contains("TURBO"))
                        && last_fan_keepalive.elapsed() >= Duration::from_secs(38)
                    {
                        let _ = set_hp_fan_mode(&mfg, &model, "max");
                        last_fan_keepalive = Instant::now();
                    }

                    if cur_prof == "MANUAL" {
                        let t_now = cached_cpu_temp.unwrap_or(55.0);
                        let target_pct = interpolate_fan_curve(t_now, &m_curve);
                        if target_pct >= 72 && !manual_turbo_on {
                            if set_hp_fan_mode(&mfg, &model, "max").is_ok() {
                                manual_turbo_on = true;
                            }
                        } else if target_pct <= 62 && manual_turbo_on {
                            let _ = set_hp_fan_mode(&mfg, &model, "auto");
                            manual_turbo_on = false;
                        }
                    } else {
                        manual_turbo_on = false;
                    }

                    let mv_pair = get_master_volume_com();
                    let dev_nm = get_default_audio_output_name();
                    let app_sessions = list_audio_app_sessions(&sys);
                    let out_devs = list_audio_output_devices(&sys);
                    let mons_now = enumerate_monitors();
                    let proj_now = detect_projection_mode(&mons_now);
                    if let Ok(mut g) = bg.lock() {
                        if let Some((mv, mm)) = mv_pair {
                            g.master_vol = mv;
                            g.master_muted = mm;
                        }
                        g.monitors = mons_now;
                        g.projection_mode = proj_now;
                        g.audio_device_name = dev_nm;
                        g.audio_devices = out_devs;
                        g.gamepad.steam_running = steam_now;
                        g.gamepad.active_game = active_game_now;
                        g.audio_apps = app_sessions;
                        let tip = format!(
                            "VortexCore Hub · CPU {} · GPU {} · {}",
                            g.hw.cpu_temp
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| format!("{:.0}%", g.hw.cpu_usage)),
                            g.hw.gpu_temp
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| "--".into()),
                            g.current_profile
                        );
                        tray::update_tray_tooltip_and_icon(&tip, g.tray_temp_icon, g.hw.cpu_temp);
                    }
                    last_slow = Instant::now();
                }

                if let Ok(g) = bg.lock()
                    && !g.hw.fan_mode.is_empty()
                {
                    fan_mode = g.hw.fan_mode.clone();
                }
                let mut snap = collect_snapshot(
                    &mut sys,
                    &mut disks,
                    &mut nets,
                    &mfg,
                    &model,
                    &os_name,
                    cached_cpu_temp,
                    fan1_rpm,
                    fan2_rpm,
                    &fan_mode,
                );
                snap.net_ping_ms = cached_ping;
                snap.usb_peripherals = cached_usb.clone();
                if let Ok(g) = bg.lock()
                    && g.hw.battery_health.present
                {
                    cached_bat_health = g.hw.battery_health.clone();
                }
                snap.battery_health = cached_bat_health.clone();

                let (active_game_opt, prev_sp) = bg
                    .lock()
                    .map(|g| (g.gamepad.active_game.clone(), g.spotify_track.clone()))
                    .unwrap_or_default();
                let fps_now = fps_bg.snapshot(&sys, active_game_opt.as_deref());
                let sp_now = poll_spotify_state(&sys, &prev_sp);

                if let Ok(mut g) = bg.lock() {
                    g.cpu_history.push(snap.cpu_usage);
                    if g.cpu_history.len() > 60 {
                        g.cpu_history.remove(0);
                    }
                    g.gpu_history.push(snap.gpu_usage.unwrap_or(0.0));
                    if g.gpu_history.len() > 60 {
                        g.gpu_history.remove(0);
                    }
                    g.hw = snap;
                    g.fps_snap = fps_now;
                    g.spotify_track = sp_now;
                }
                thread::sleep(Duration::from_millis(1000));
            }
        });

        Self {
            state,
            fps_mon,
            ds_handle,
        }
    }

    pub fn set_msg(&self, msg: impl Into<String>) {
        if let Ok(mut g) = self.state.lock() {
            g.status_msg = msg.into();
        }
    }

    pub fn set_profile(&self, prof: &str) {
        let p = prof.to_string();
        let fan_lbl = match prof {
            "PERFORMANCE" => "TURBO (100%)",
            "ECO" => "Silencioso",
            _ => "Automático",
        };
        if let Ok(mut g) = self.state.lock() {
            g.current_profile = p.clone();
            g.hw.fan_mode = fan_lbl.to_string();
            g.status_msg = format!("Aplicando perfil {p} y ajustando BIOS/energía...");
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let (mfg, model) = st
                .lock()
                .map(|g| (g.hw.manufacturer.clone(), g.hw.model.clone()))
                .unwrap_or_default();
            let exec_prof = if p == "WINDOWS" { "DEFAULT" } else { p.as_str() };
            let res = apply_profile_native(&mfg, &model, exec_prof);
            thread::sleep(Duration::from_millis(900));
            let (ct, f1, f2) = query_hp_bios_sensors(&mfg, &model);
            if let Ok(mut g) = st.lock() {
                if let Some(t) = ct {
                    g.hw.cpu_temp = Some(t);
                }
                if f1.is_some() {
                    g.hw.fan1_rpm = f1;
                }
                if f2.is_some() {
                    g.hw.fan2_rpm = f2;
                }
                g.status_msg = match res {
                    Ok(()) => format!("Perfil {p} activado (turbina y energía sincronizadas)."),
                    Err(e) => format!("Perfil {p} aplicado en Windows ({e})."),
                };
            }
        });
    }

    pub fn set_fan_mode(&self, mode: &str) {
        let m = mode.to_string();
        let label = match mode {
            "max" => "TURBO (100%)",
            "cool" => "Silencioso",
            _ => "Automático",
        };
        if let Ok(mut g) = self.state.lock() {
            g.hw.fan_mode = label.to_string();
            g.status_msg = format!("Cambiando ventiladores a {label}...");
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let (mfg, model) = st
                .lock()
                .map(|g| (g.hw.manufacturer.clone(), g.hw.model.clone()))
                .unwrap_or_default();
            let res = set_hp_fan_mode(&mfg, &model, &m);
            thread::sleep(Duration::from_millis(900));
            let (_, f1, f2) = query_hp_bios_sensors(&mfg, &model);
            if let Ok(mut g) = st.lock() {
                if f1.is_some() {
                    g.hw.fan1_rpm = f1;
                }
                if f2.is_some() {
                    g.hw.fan2_rpm = f2;
                }
                g.status_msg = match res {
                    Ok(()) => format!("Ventiladores en modo {label}."),
                    Err(e) => format!("Error controlando BIOS HP: {e}"),
                };
            }
        });
    }

    pub fn clean_ram(&self) {
        self.set_msg("Liberando working sets de memoria RAM...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let mb = clean_ram_native();
            if let Ok(mut g) = st.lock() {
                g.status_msg = if mb > 1.0 {
                    format!("RAM liberada con éxito: {mb:.0} MB recuperados.")
                } else {
                    "Memoria RAM optimizada.".into()
                };
            }
        });
    }

    pub fn refresh_battery_health(&self) {
        self.set_msg("Consultando telemetría ACPI de batería y periféricos...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let bh = read_acpi_battery_health();
            let periphs = read_connected_usb_peripherals();
            if let Ok(mut g) = st.lock() {
                g.hw.usb_peripherals = periphs;
                if bh.present {
                    let msg = format!(
                        "Salud de batería ACPI actualizada: {:.1}% ({} / {} mWh · Desgaste {:.1}%).",
                        bh.health_pct,
                        bh.full_charged_capacity_fmt(),
                        bh.design_capacity_fmt(),
                        bh.wear_pct
                    );
                    g.hw.battery_health = bh;
                    g.status_msg = msg;
                } else {
                    g.status_msg = "No se detectó batería interna ACPI en el equipo.".into();
                }
            }
        });
    }

    pub fn apply_manual(&self, spl: i32, fppt: i32, tgp: i32, curve: [i32; 8]) {
        if let Ok(mut g) = self.state.lock() {
            g.manual_curve = curve;
            g.current_profile = "MANUAL".into();
            g.status_msg = "Aplicando perfil manual y curva térmica...".into();
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            apply_manual_limits_native(spl, fppt, tgp);
            let (mfg, model, ct) = st
                .lock()
                .map(|g| {
                    (
                        g.hw.manufacturer.clone(),
                        g.hw.model.clone(),
                        g.hw.cpu_temp.unwrap_or(55.0),
                    )
                })
                .unwrap_or_default();
            let target = interpolate_fan_curve(ct, &curve);
            let fmode = if target >= 72 { "max" } else { "auto" };
            let _ = set_hp_fan_mode(&mfg, &model, fmode);
            if let Ok(mut g) = st.lock() {
                g.hw.fan_mode = format!("MANUAL ({target}%)");
                g.status_msg = format!(
                    "Modo Manual activo (SPL {spl}W · FPPT {fppt}W · GPU {tgp}W · Fan {target}%)."
                );
            }
        });
    }

    pub fn apply_dualsense(&self, cfg: DualSenseConfig, rumble_ms: u64) {
        save_ds_config(&cfg);
        let active_game = self
            .state
            .lock()
            .ok()
            .and_then(|mut g| {
                g.ds_cfg = cfg.clone();
                g.gamepad.active_game.clone()
            });
        self.ds_handle.dirty_output.store(true, Ordering::Relaxed);

        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = send_dualsense_output_now(&cfg, active_game.as_deref(), rumble_ms, false);
            if let Ok(mut g) = st.lock() {
                g.status_msg = match res {
                    Ok(()) if rumble_ms > 0 => "Vibración de prueba enviada al DualSense.".into(),
                    Ok(()) => format!(
                        "DualSense sincronizado ({} · {}% · modo {}).",
                        cfg.color_name,
                        cfg.brightness,
                        if cfg.mode == "xbox" { "Xbox 360" } else { "PlayStation" }
                    ),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn reconnect_dualsense(&self) {
        self.set_msg("Re-escaneando bus USB y Bluetooth para DualSense...");
        self.ds_handle.force_reconnect.store(true, Ordering::Relaxed);
        self.ds_handle.dirty_output.store(true, Ordering::Relaxed);
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let (cfg, game) = st
                .lock()
                .map(|g| (g.ds_cfg.clone(), g.gamepad.active_game.clone()))
                .unwrap_or_default();
            let res = send_dualsense_output_now(&cfg, game.as_deref(), 160, true);
            if let Ok(mut g) = st.lock() {
                g.status_msg = match res {
                    Ok(()) => "DualSense reconectado y modo completo (0x31 / USB) activado.".into(),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn pair_bluetooth_dualsense(&self) {
        open_bluetooth_pairing_panel();
        self.set_msg(
            "Bluetooth abierto: mantén PS + Create 3 seg en el mando hasta que parpadee rápido y elígelo en Windows.",
        );
    }

    #[allow(dead_code)]
    pub fn install_vigembus(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.busy = true;
            g.status_msg = "Descargando e instalando driver virtual ViGEmBus (PS4 / Xbox 360)...".into();
        }
        let st = Arc::clone(&self.state);
        let dsh = Arc::clone(&self.ds_handle);
        thread::spawn(move || {
            let res = install_vigembus_driver();
            dsh.force_reconnect.store(true, Ordering::Relaxed);
            if let Ok(mut g) = st.lock() {
                g.busy = false;
                g.gamepad.vigem_installed = dualsense::is_vigembus_installed();
                g.status_msg = match res {
                    Ok(()) => "Driver ViGEmBus instalado: emulación PS4 y Xbox 360 lista.".into(),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn boost_network(&self) {
        self.set_msg("Optimizando pila TCP y vaciando caché DNS...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let ok = apply_network_boost_native();
            let ping = measure_internet_ping_ms();
            if let Ok(mut g) = st.lock() {
                if ping.is_some() {
                    g.hw.net_ping_ms = ping;
                }
                g.status_msg = if ok {
                    "Red optimizada (DNS vaciado + TCP AutoTuning normal).".into()
                } else {
                    "No se pudo completar el ajuste de red.".into()
                };
            }
        });
    }

    pub fn refresh_monitors(&self) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                let act_cnt = mons.iter().filter(|m| m.attached).count();
                let tot_cnt = mons.len();
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = format!(
                    "Pantallas actualizadas: {act_cnt} activas de {tot_cnt} detectadas."
                );
            }
        });
    }

    pub fn identify_monitors(&self) {
        show_identify_overlays_native();
        if let Ok(mut g) = self.state.lock() {
            let names: Vec<String> = g
                .monitors
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    if m.attached {
                        format!("[{}] {} ({} Hz)", i + 1, m.friendly_name, m.current_hz)
                    } else {
                        format!("[{}] {} (Apagada)", i + 1, m.friendly_name)
                    }
                })
                .collect();
            g.status_msg = format!("Identificando pantallas en escritorio: {}", names.join(" · "));
        }
    }

    pub fn change_projection(&self, mode: &'static str, label: &'static str) {
        if let Ok(mut g) = self.state.lock() {
            g.projection_mode = mode.to_string();
            g.status_msg = format!("Cambiando modo de proyección a '{label}'...");
        }
        set_projection_mode(mode);
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1200));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = format!("Modo de proyección '{label}' aplicado.");
            }
        });
    }

    pub fn make_monitor_primary(&self, dev: String, name: String) {
        self.set_msg(format!("Estableciendo {name} como pantalla principal..."));
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = set_primary_monitor(&dev);
            thread::sleep(Duration::from_millis(250));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => format!("{name} ahora es la pantalla principal."),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn connect_monitor_on_side(&self, dev: String, name: String, side: &'static str) {
        let side_es = match side {
            "left" => "a la izquierda",
            "top" => "arriba",
            _ => "a la derecha",
        };
        self.set_msg(format!("Extendiendo escritorio hacia {name} ({side_es})..."));
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = connect_monitor(&dev, &name, side);
            thread::sleep(Duration::from_millis(550));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => format!("Escritorio extendido en {name} ({side_es})."),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn disconnect_single_monitor(&self, dev: String, name: String) {
        self.set_msg(format!("Desconectando {name} del escritorio..."));
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = disconnect_monitor(&dev);
            thread::sleep(Duration::from_millis(350));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => format!("{name} desconectada (las demás siguen activas)."),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn use_only_this_monitor(&self, dev: String, name: String) {
        self.set_msg(format!("Activando únicamente la pantalla {name}..."));
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = solo_monitor(&dev, &name);
            thread::sleep(Duration::from_millis(450));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => format!("Usando únicamente la pantalla {name}."),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn move_monitor_relative(&self, dev: String, name: String, side: &'static str) {
        let side_es = match side {
            "left" => "a la izquierda",
            "top" => "arriba",
            "bottom" => "abajo",
            _ => "a la derecha",
        };
        self.set_msg(format!("Ubicando {name} {side_es}..."));
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = place_monitor_relative(&dev, side);
            thread::sleep(Duration::from_millis(250));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => format!("{name} ubicada {side_es} del escritorio."),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn apply_custom_monitor_layout(&self, positions: Vec<(String, i32, i32)>) {
        self.set_msg("Aplicando nueva disposición espacial de pantallas...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let res = apply_monitor_layout(&positions);
            thread::sleep(Duration::from_millis(300));
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = match res {
                    Ok(()) => "Orden y posición de pantallas aplicados en Windows.".into(),
                    Err(e) => e,
                };
            }
        });
    }

    pub fn change_hz(&self, dev: String, hz: u32) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let ok = set_monitor_hz(&dev, hz);
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = if ok {
                    format!("Frecuencia actualizada a {hz} Hz.")
                } else {
                    "El monitor rechazó el cambio de Hz.".into()
                };
            }
        });
    }

    pub fn change_resolution(&self, dev: String, w: u32, h: u32) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let ok = set_monitor_resolution(&dev, w, h);
            let mons = enumerate_monitors();
            let proj = detect_projection_mode(&mons);
            if let Ok(mut g) = st.lock() {
                g.monitors = mons;
                g.projection_mode = proj;
                g.status_msg = if ok {
                    format!("Resolución cambiada a {w}×{h}.")
                } else {
                    "No se pudo cambiar la resolución.".into()
                };
            }
        });
    }

    #[allow(dead_code)]
    pub fn change_brightness(&self, val: i32) {
        if let Ok(mut g) = self.state.lock() {
            g.brightness = val;
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            set_brightness(val);
            if let Ok(mut g) = st.lock() {
                g.status_msg = format!("Brillo ajustado a {val}%.");
            }
        });
    }

    pub fn refresh_audio_devices_now(&self) {
        let sys = System::new_with_specifics(
            sysinfo::RefreshKind::nothing().with_processes(
                sysinfo::ProcessRefreshKind::nothing()
                    .with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
            ),
        );
        let devs = list_audio_output_devices(&sys);
        let apps = list_audio_app_sessions(&sys);
        if let Ok(mut g) = self.state.lock() {
            if let Some(def) = devs.iter().find(|d| d.is_default) {
                g.audio_device_name = def.name.clone();
                g.master_vol = def.volume_pct;
                g.master_muted = def.muted;
            }
            g.audio_devices = devs;
            g.audio_apps = apps;
        }
    }

    pub fn set_default_audio_output(&self, device_id: String) {
        if device_id.trim().is_empty() {
            return;
        }
        if let Ok(mut guard) = self.state.lock() {
            let g = &mut *guard;
            let mut chosen_name = None;
            for d in &mut g.audio_devices {
                let is_sel = d.id.eq_ignore_ascii_case(&device_id);
                d.is_default = is_sel;
                if is_sel {
                    chosen_name = Some(d.name.clone());
                    g.master_vol = d.volume_pct;
                    g.master_muted = d.muted;
                }
            }
            if let Some(nm) = chosen_name {
                g.audio_device_name = nm.clone();
                g.status_msg = format!("Cambiando salida de audio a {nm}...");
            }
        }

        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let ok = set_default_audio_output_com(&device_id);
            thread::sleep(Duration::from_millis(65));
            let sys = System::new_with_specifics(
                sysinfo::RefreshKind::nothing().with_processes(
                    sysinfo::ProcessRefreshKind::nothing()
                        .with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
                ),
            );
            let devs = list_audio_output_devices(&sys);
            let apps = list_audio_app_sessions(&sys);
            if let Ok(mut g) = st.lock() {
                if let Some(def) = devs.iter().find(|d| d.is_default) {
                    g.audio_device_name = def.name.clone();
                    g.master_vol = def.volume_pct;
                    g.master_muted = def.muted;
                }
                g.audio_devices = devs;
                g.audio_apps = apps;
                g.status_msg = if ok {
                    format!("Salida de audio activa: {}.", g.audio_device_name)
                } else {
                    "Windows no permitió cambiar esa salida de audio.".into()
                };
            }
            tray::invalidate_flyout_if_visible();
        });
    }

    pub fn set_device_vol(&self, device_id: String, pct: i32, mute: Option<bool>) {
        let clamped = pct.clamp(0, 100);
        if let Ok(mut guard) = self.state.lock() {
            let g = &mut *guard;
            for d in &mut g.audio_devices {
                if d.id.eq_ignore_ascii_case(&device_id) {
                    d.volume_pct = clamped;
                    if let Some(m) = mute {
                        d.muted = m;
                    }
                    if d.is_default {
                        g.master_vol = clamped;
                        if let Some(m) = mute {
                            g.master_muted = m;
                        }
                    }
                }
            }
        }
        thread::spawn(move || {
            let _ = set_device_volume_com(&device_id, clamped, mute);
        });
    }

    pub fn set_device_app_vol(
        &self,
        device_id: Option<String>,
        pid: u32,
        pct: i32,
        mute: Option<bool>,
    ) {
        let clamped = pct.clamp(0, 100);
        if let Ok(mut g) = self.state.lock() {
            if let Some(app) = g.audio_apps.iter_mut().find(|a| a.pid == pid) {
                app.volume_pct = clamped;
                if let Some(m) = mute {
                    app.muted = m;
                }
            }
            for d in &mut g.audio_devices {
                if device_id
                    .as_deref()
                    .map(|id| d.id.eq_ignore_ascii_case(id))
                    .unwrap_or(true)
                    && let Some(app) = d.apps.iter_mut().find(|a| a.pid == pid)
                {
                    app.volume_pct = clamped;
                    if let Some(m) = mute {
                        app.muted = m;
                    }
                }
            }
        }
        thread::spawn(move || {
            let _ = set_device_app_volume(device_id.as_deref(), pid, clamped, mute);
        });
    }

    pub fn set_app_vol(&self, pid: u32, pct: i32, mute: Option<bool>) {
        if let Ok(mut g) = self.state.lock() {
            if let Some(app) = g.audio_apps.iter_mut().find(|a| a.pid == pid) {
                app.volume_pct = pct.clamp(0, 100);
                if let Some(m) = mute {
                    app.muted = m;
                }
            }
            for d in &mut g.audio_devices {
                if let Some(app) = d.apps.iter_mut().find(|a| a.pid == pid) {
                    app.volume_pct = pct.clamp(0, 100);
                    if let Some(m) = mute {
                        app.muted = m;
                    }
                }
            }
        }
        thread::spawn(move || {
            let _ = set_audio_app_volume(pid, pct, mute);
        });
    }

    pub fn set_tray_temp_icon(&self, enabled: bool) {
        if let Ok(mut g) = self.state.lock() {
            g.tray_temp_icon = enabled;
            let tip = format!("VortexCore Hub · {}", g.current_profile);
            tray::update_tray_tooltip_and_icon(&tip, enabled, g.hw.cpu_temp);
            g.status_msg = format!(
                "Temperatura de CPU en la bandeja {}.",
                if enabled { "activada" } else { "desactivada" }
            );
        }
    }

    pub fn quit_app(&self) {
        self.fps_mon.set_wanted(false);
        tray::shutdown_system_tray();
        std::process::exit(0);
    }

    pub fn set_master_vol(&self, pct: i32, mute: Option<bool>) {
        if let Ok(mut g) = self.state.lock() {
            let clamped = pct.clamp(0, 100);
            g.master_vol = clamped;
            if let Some(m) = mute {
                g.master_muted = m;
            }
            for d in &mut g.audio_devices {
                if d.is_default {
                    d.volume_pct = clamped;
                    if let Some(m) = mute {
                        d.muted = m;
                    }
                }
            }
        }
        thread::spawn(move || {
            let _ = set_master_volume_com(pct, mute);
        });
    }

    pub fn apply_eq_preset(
        &self,
        preset_name: &str,
        custom_gains: Option<[f32; 10]>,
        preamp: f32,
        enabled: bool,
    ) {
        let name = preset_name.to_string();
        let gains = custom_gains.unwrap_or_else(|| eq_preset_gains(&name));
        if let Ok(mut g) = self.state.lock() {
            g.eq_enabled = enabled;
            g.active_eq_preset = name.clone();
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || match write_apo_eq(&gains, preamp, !enabled) {
            Ok(()) => {
                if let Ok(mut g) = st.lock() {
                    g.status_msg = if enabled {
                        format!("Ecualizador Equalizer APO activo: {name}.")
                    } else {
                        "Ecualizador en modo Bypass (plano).".into()
                    };
                }
            }
            Err(e) => {
                if let Ok(mut g) = st.lock() {
                    g.status_msg = e;
                }
            }
        });
    }

    pub fn toggle_startup(&self, name: String, scope: String, enable: bool) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let ok = toggle_startup_app(&name, &scope, enable);
            let apps = list_startup_apps();
            if let Ok(mut g) = st.lock() {
                g.startup_apps = apps;
                g.status_msg = if ok {
                    format!(
                        "Inicio de '{name}' {}.",
                        if enable { "activado" } else { "desactivado" }
                    )
                } else {
                    "No se pudo modificar la entrada de inicio.".into()
                };
            }
        });
    }

    pub fn toggle_vortex_autostart(&self, enable: bool) {
        let ok = set_vortex_autostart(enable);
        if let Ok(mut g) = self.state.lock() {
            g.autostart_vortex = is_vortex_autostart_enabled();
            g.status_msg = if ok {
                format!(
                    "Autoinicio con Windows {}.",
                    if enable { "activado" } else { "desactivado" }
                )
            } else {
                "No se pudo cambiar el autoinicio.".into()
            };
        }
    }

    pub fn refresh_cleanup_scan(&self) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let cats = scan_disk_categories();
            if let Ok(mut g) = st.lock() {
                g.cleanup_cats = cats;
            }
        });
    }

    pub fn run_cleanup(&self, ids: HashSet<String>) {
        self.set_msg("Limpiando archivos temporales y cachés seleccionadas...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let (mb, count) = run_selected_cleanup(&ids);
            let cats = scan_disk_categories();
            if let Ok(mut g) = st.lock() {
                g.cleanup_cats = cats;
                g.status_msg = format!("Espacio liberado: {mb:.1} MB ({count} archivos eliminados).");
            }
        });
    }

    pub fn run_deep_refresh(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.busy = true;
            g.status_msg =
                "Ejecutando limpieza profunda (temporales, carpetas vacías, DNS, RAM y WinSxS)..."
                    .into();
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let summary = run_deep_refresh_native();
            let cats = scan_disk_categories();
            if let Ok(mut g) = st.lock() {
                g.cleanup_cats = cats;
                g.busy = false;
                g.status_msg = summary;
            }
        });
    }

    pub fn scan_leftovers(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.busy = true;
            g.status_msg =
                "Escaneando tareas/servicios muertos, drivers antiguos, Registro y carpetas...".into();
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let found = scan_deep_leftovers_native();
            if let Ok(mut g) = st.lock() {
                g.status_msg = format!(
                    "Escaneo profundo finalizado: {} restos detectados.",
                    found.len()
                );
                g.leftovers = found;
                g.leftovers_scanned = true;
                g.busy = false;
            }
        });
    }

    pub fn clean_leftovers(&self, ids: HashSet<String>) {
        if let Ok(mut g) = self.state.lock() {
            g.busy = true;
            g.status_msg = "Eliminando restos seleccionados...".into();
        }
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let (ok_n, fail_n) = clean_selected_leftovers(&ids);
            let found = scan_deep_leftovers_native();
            if let Ok(mut g) = st.lock() {
                g.leftovers = found;
                g.busy = false;
                g.status_msg = format!("Restos eliminados: {ok_n} ({fail_n} protegidos).");
            }
        });
    }

    pub fn load_uwp_apps(&self) {
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let apps = scan_uwp_bloat();
            if let Ok(mut g) = st.lock() {
                g.uwp_apps = apps;
            }
        });
    }

    pub fn update_game_hud(&self, cfg: GameHudConfig) {
        self.fps_mon.set_wanted(cfg.enabled);
        if let Ok(mut g) = self.state.lock() {
            save_hud_configs(&cfg, &g.spotify_hud);
            g.status_msg = format!(
                "HUD en juego {}.",
                if cfg.enabled { "activado" } else { "desactivado" }
            );
            g.game_hud = cfg;
        }
    }

    pub fn update_spotify_hud(&self, cfg: SpotifyHudConfig) {
        if let Ok(mut g) = self.state.lock() {
            save_hud_configs(&g.game_hud, &cfg);
            g.status_msg = format!(
                "HUD de Spotify {}.",
                if cfg.enabled { "activado" } else { "desactivado" }
            );
            g.spotify_hud = cfg;
        }
    }

    pub fn spotify_action(&self, act: &str) {
        let a = act.to_string();
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            match a.as_str() {
                "play" | "next" | "prev" => {
                    let _ = spotify_transport_native(&a);
                }
                "voldown" | "volup" | "volmute" => {
                    let mut sys = System::new();
                    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                    let pids: HashSet<u32> = sys
                        .processes()
                        .iter()
                        .filter_map(|(p, pr)| {
                            if pr.name().to_string_lossy().eq_ignore_ascii_case("spotify.exe") {
                                Some(p.as_u32())
                            } else {
                                None
                            }
                        })
                        .collect();
                    let delta = match a.as_str() {
                        "voldown" => Some(-0.05),
                        "volup" => Some(0.05),
                        _ => None,
                    };
                    if let Some((v, m)) = control_spotify_app_volume(&pids, delta, a == "volmute")
                        && let Ok(mut g) = st.lock()
                    {
                        g.spotify_track.volume_pct = v;
                        g.spotify_track.muted = m;
                    }
                }
                _ => {}
            }
            thread::sleep(Duration::from_millis(220));
            let mut sys = System::new();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            let prev = st.lock().map(|g| g.spotify_track.clone()).unwrap_or_default();
            let next_sp = poll_spotify_state(&sys, &prev);
            if let Ok(mut g) = st.lock() {
                g.spotify_track = next_sp;
            }
        });
    }

    pub fn remove_uwp(&self, pkgs: HashSet<String>) {
        self.set_msg("Desinstalando paquetes UWP seleccionados...");
        let st = Arc::clone(&self.state);
        thread::spawn(move || {
            let n = remove_uwp_bloat(&pkgs);
            let apps = scan_uwp_bloat();
            if let Ok(mut g) = st.lock() {
                g.uwp_apps = apps;
                g.status_msg = format!("Se desinstalaron {n} aplicaciones preinstaladas.");
            }
        });
    }
}
