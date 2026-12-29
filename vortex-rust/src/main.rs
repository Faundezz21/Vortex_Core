// vortexcore hub v8.0 - motor 100% rust opengl fiel a vortex-hub/index.html y style.css
#![windows_subsystem = "windows"]

mod backend;
mod theme;
mod ui;
mod widgets;

use backend::hardware::local_hms;
use backend::overlays::poll_hud_hotkey_pressed;
use backend::tray::{start_system_tray, TrayEvents};
use backend::{EngineState, VortexBackend};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2, ViewportCommand,
};
use std::sync::{Arc, Mutex};
use theme::{
    accent, accent_bg, accent_muted, decode_best_vortex_logo_rgba, draw_vortex_logo, f_b, f_r,
    f_sb, paint_app_background, setup_fonts_and_theme, sync_accent_key, temp_color, BG_SIDEBAR,
    BORDER_LINE, SURFACE_2, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, WARN_AMBER,
};
use ui::audio::AudioView;
use ui::cleanup::CleanupView;
use ui::dashboard::{render_dashboard, DashNav};
use ui::diagnostics::render_diagnostics;
use ui::display::DisplayView;
use ui::gamepad::GamepadView;
use ui::huds::{render_floating_huds, HudViewportState};
use ui::performance::PerformanceView;
use ui::settings::render_settings;
use ui::startup::StartupView;
use ui::tray_popups::{handle_tray_and_popups, TrayUiState};
use widgets::{paint_device_glyph, rail_nav_item, DeviceGlyph, NavIcon};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Dashboard,
    Diagnostics,
    Performance,
    Gamepad,
    Display,
    Audio,
    Startup,
    Cleanup,
    Settings,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Dashboard => "Inicio",
            Tab::Diagnostics => "Diagnóstico",
            Tab::Performance => "Modo Manual",
            Tab::Gamepad => "Juego",
            Tab::Display => "Pantalla",
            Tab::Audio => "Audio",
            Tab::Startup => "Arranque",
            Tab::Cleanup => "Limpieza",
            Tab::Settings => "Ajustes",
        }
    }

    fn breadcrumb<'a>(self, short_hw: &'a str) -> String {
        match self {
            Tab::Dashboard => format!("Resumen del equipo · {short_hw}"),
            Tab::Diagnostics => "Hardware Intelligence · Diagnóstico en vivo".into(),
            Tab::Performance => "Laboratorio de tuning manual VortexCore".into(),
            Tab::Gamepad => "Game Control Center · Overlay, Spotify HUD y DualSense".into(),
            Tab::Display => "Frecuencia de refresco (Hz), proyección y brillo".into(),
            Tab::Audio => "Suite de Audio WASAPI y Ecualizador de 10 bandas".into(),
            Tab::Startup => "Aplicaciones de inicio de Windows".into(),
            Tab::Cleanup => "Limpieza profunda de Windows y optimización".into(),
            Tab::Settings => "Actualizaciones, bandeja del sistema y personalización".into(),
        }
    }
}

struct VortexNativeApp {
    backend: VortexBackend,
    tray_events: Arc<Mutex<TrayEvents>>,
    tray_ui: TrayUiState,
    main_hidden: bool,
    tab: Tab,
    perf: PerformanceView,
    gamepad: GamepadView,
    display: DisplayView,
    audio: AudioView,
    startup: StartupView,
    cleanup: CleanupView,
    hud_state: HudViewportState,
    last_log_time: String,
    last_log_text: String,
}

impl VortexNativeApp {
    fn new(cc: &eframe::CreationContext<'_>, start_hidden: bool) -> Self {
        setup_fonts_and_theme(&cc.egui_ctx);
        let tray_events = start_system_tray(cc.egui_ctx.clone());
        let backend = VortexBackend::start();
        backend::tray::attach_backend_to_tray(backend.clone());
        if start_hidden {
            cc.egui_ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        Self {
            backend,
            tray_events,
            tray_ui: TrayUiState::default(),
            main_hidden: start_hidden,
            tab: Tab::Dashboard,
            perf: PerformanceView::default(),
            gamepad: GamepadView::default(),
            display: DisplayView::default(),
            audio: AudioView::default(),
            startup: StartupView::default(),
            cleanup: CleanupView::default(),
            hud_state: HudViewportState::default(),
            last_log_time: local_hms(),
            last_log_text: "VortexCore Hub listo.".into(),
        }
    }

    fn snapshot_state(&self) -> EngineState {
        self.backend
            .state
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

fn short_machine_line(model: &str, os_name: &str) -> String {
    let clean_os = if os_name.contains("11") {
        "Windows 11"
    } else if os_name.contains("10") {
        "Windows 10"
    } else {
        os_name
    };
    let clean_model = model
        .replace("by HP Gaming Laptop ", "")
        .replace("Gaming Laptop ", "");
    if clean_model.trim().is_empty() {
        clean_os.to_string()
    } else {
        format!("{} · {clean_os}", clean_model.trim())
    }
}

impl eframe::App for VortexNativeApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.05, 0.07, 0.125, 1.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(450));

        // enfriamiento rapido con temporizador desde Modo Manual
        self.perf.tick_cooldown(&self.backend);

        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.main_hidden = true;
        }

        if poll_hud_hotkey_pressed(&mut self.hud_state.hotkey_down)
            && let Ok(g) = self.backend.state.lock()
        {
            let mut next = g.game_hud.clone();
            drop(g);
            next.enabled = !next.enabled;
            self.backend.update_game_hud(next);
        }

        let st = self.snapshot_state();
        sync_accent_key(&st.accent_key);
        render_floating_huds(ctx, &self.backend, &st, &mut self.hud_state);
        handle_tray_and_popups(
            ctx,
            &self.backend,
            &st,
            &self.tray_events,
            &mut self.tray_ui,
            &mut self.main_hidden,
        );
        if st.status_msg != self.last_log_text {
            self.last_log_text = st.status_msg.clone();
            self.last_log_time = local_hms();
        }
        if self.main_hidden {
            return;
        }

        let ac = accent();

        // barra lateral oscura obsidian de 92px con el logo oficial 256x256 de Vortex
        egui::SidePanel::left("vortex_rail")
            .exact_width(92.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_LINE))
                    .inner_margin(Margin::symmetric(8, 15)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    draw_vortex_logo(ui, 38.0);
                    ui.add_space(6.0);
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        "Vortex",
                        0.0,
                        egui::TextFormat {
                            font_id: f_b(12.0),
                            color: TEXT_MAIN,
                            ..Default::default()
                        },
                    );
                    job.append(
                        "Core",
                        0.0,
                        egui::TextFormat {
                            font_id: f_b(12.0),
                            color: ac,
                            ..Default::default()
                        },
                    );
                    ui.label(job);
                    ui.label(RichText::new("HUB 8.0").font(f_sb(9.5)).color(TEXT_FAINT));
                    ui.add_space(10.0);
                    let (b_div, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width() - 4.0, 1.0),
                        Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [b_div.left_center(), b_div.right_center()],
                        Stroke::new(1.0_f32, BORDER_LINE),
                    );
                });

                ui.add_space(10.0);
                let scroll_h = (ui.available_height() - 80.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, (tab_id, icon, lbl)) in [
                            (Tab::Dashboard, NavIcon::Home, "Inicio"),
                            (Tab::Diagnostics, NavIcon::Diag, "Diagnóstico"),
                            (Tab::Gamepad, NavIcon::Gamepad, "Juego"),
                            (Tab::Display, NavIcon::Display, "Pantalla"),
                            (Tab::Audio, NavIcon::Audio, "Audio"),
                            (Tab::Startup, NavIcon::Startup, "Arranque"),
                            (Tab::Cleanup, NavIcon::Cleanup, "Limpieza"),
                            (Tab::Settings, NavIcon::Settings, "Ajustes"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if idx == 5 {
                                ui.add_space(4.0);
                                let (div_r, _) =
                                    ui.allocate_exact_size(Vec2::new(34.0, 1.0), Sense::hover());
                                let cx = ui.max_rect().center().x;
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(cx - 17.0, div_r.center().y),
                                        Pos2::new(cx + 17.0, div_r.center().y),
                                    ],
                                    Stroke::new(1.0_f32, BORDER_LINE),
                                );
                                ui.add_space(4.0);
                            }
                            let is_active = self.tab == tab_id
                                || (tab_id == Tab::Dashboard && self.tab == Tab::Performance);
                            if rail_nav_item(ui, icon, lbl, is_active) {
                                self.tab = tab_id;
                            }
                            ui.add_space(3.0);
                        }
                    });

                // pie de barra lateral fiel a a.signature (.signature-gh-box + Desarrollado por Faundezz21)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let (sig_rect, sig_resp) =
                        ui.allocate_exact_size(Vec2::new(76.0, 62.0), Sense::click());
                    if sig_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if sig_resp.clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab("https://github.com/Faundezz21"));
                    }
                    let p = ui.painter();
                    let gh_box = Rect::from_center_size(
                        Pos2::new(sig_rect.center().x, sig_rect.top() + 18.0),
                        Vec2::splat(32.0),
                    );
                    p.rect_filled(
                        gh_box,
                        10.0,
                        if sig_resp.hovered() {
                            Color32::from_rgb(20, 28, 48)
                        } else {
                            SURFACE_2
                        },
                    );
                    p.rect_stroke(
                        gh_box,
                        10.0,
                        Stroke::new(
                            1.0_f32,
                            if sig_resp.hovered() { ac } else { BORDER_LINE },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    paint_device_glyph(
                        p,
                        gh_box.center(),
                        DeviceGlyph::GitHub,
                        if sig_resp.hovered() { Color32::WHITE } else { TEXT_DIM },
                    );
                    p.text(
                        Pos2::new(sig_rect.center().x, sig_rect.top() + 42.0),
                        egui::Align2::CENTER_CENTER,
                        "Desarrollado por",
                        f_r(8.0),
                        TEXT_FAINT,
                    );
                    p.text(
                        Pos2::new(sig_rect.center().x, sig_rect.top() + 53.5),
                        egui::Align2::CENTER_CENTER,
                        "Faundezz21",
                        f_b(9.5),
                        if sig_resp.hovered() { ac } else { TEXT_MAIN },
                    );

                    let (line_r, _) =
                        ui.allocate_exact_size(Vec2::new(68.0, 6.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(line_r.left(), line_r.center().y),
                            Pos2::new(line_r.right(), line_r.center().y),
                        ],
                        Stroke::new(1.0_f32, BORDER_LINE),
                    );
                });
            });

        // area central con fondo ps5 console glass + header + vistas + consola inferior
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                paint_app_background(ui.painter(), full_rect);

                // cabecera superior fiel a .content-header (rgba(10,12,18,0.55) + boton Liberar RAM + .header-status)
                let hdr_h = 64.0;
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), hdr_h), Sense::hover());
                ui.painter().rect_filled(
                    hdr_rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(10, 12, 18, 138),
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
                        Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, BORDER_LINE),
                );

                let mut hdr_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(hdr_rect.shrink2(Vec2::new(24.0, 10.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let short_hw = short_machine_line(&st.hw.model, &st.hw.os_name);
                hdr_ui.vertical(|ui| {
                    ui.label(
                        RichText::new(self.tab.breadcrumb(&short_hw))
                            .font(f_r(11.5))
                            .color(TEXT_DIM),
                    );
                    ui.label(
                        RichText::new(self.tab.title())
                            .font(f_b(21.5))
                            .color(TEXT_MAIN),
                    );
                });

                hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // barra unificada .header-status a la derecha
                    egui::Frame::new()
                        .fill(Color32::from_rgb(11, 16, 29))
                        .stroke(Stroke::new(1.0_f32, BORDER_LINE))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let ct = st
                                    .hw
                                    .cpu_temp
                                    .map(|v| format!("{v:.0}°"))
                                    .unwrap_or_else(|| format!("{:.0}%", st.hw.cpu_usage));
                                let gt = st
                                    .hw
                                    .gpu_temp
                                    .map(|v| format!("{v:.0}°"))
                                    .unwrap_or_else(|| "--".into());
                                ui.label(RichText::new("CPU").font(f_r(11.5)).color(TEXT_FAINT));
                                ui.label(
                                    RichText::new(ct)
                                        .font(f_b(12.0))
                                        .color(temp_color(st.hw.cpu_temp)),
                                );
                                ui.label(RichText::new("·").font(f_r(11.5)).color(TEXT_FAINT));
                                ui.label(RichText::new("GPU").font(f_r(11.5)).color(TEXT_FAINT));
                                ui.label(
                                    RichText::new(gt)
                                        .font(f_b(12.0))
                                        .color(temp_color(st.hw.gpu_temp)),
                                );

                                header_vsep(ui);

                                let prof_es = match st.current_profile.as_str() {
                                    "ECO" => "Silencioso",
                                    "SILENT" => "Equilibrado",
                                    "PERFORMANCE" => "Rendimiento",
                                    "MANUAL" => "Manual",
                                    "WINDOWS" => "Windows",
                                    _ => "Equilibrado",
                                };
                                let m_resp = ui
                                    .horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Modo").font(f_r(11.5)).color(TEXT_FAINT),
                                        );
                                        ui.label(
                                            RichText::new(prof_es).font(f_b(12.0)).color(TEXT_MAIN),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if m_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if m_resp.clicked() {
                                    let next = match st.current_profile.as_str() {
                                        "DEFAULT" | "SILENT" => "PERFORMANCE",
                                        "PERFORMANCE" => "ECO",
                                        _ => "DEFAULT",
                                    };
                                    self.backend.set_profile(next);
                                }

                                header_vsep(ui);

                                let is_turbo = st.hw.fan_mode.contains("TURBO");
                                let fan_short = if is_turbo { "Máx" } else { "Auto" };
                                let fan_txt = st
                                    .hw
                                    .fan1_rpm
                                    .map(|r| format!("{fan_short} · {r}"))
                                    .unwrap_or_else(|| fan_short.to_string());
                                let f_resp = ui
                                    .horizontal(|ui| {
                                        let (ic_r, _) =
                                            ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                        paint_device_glyph(
                                            ui.painter(),
                                            ic_r.center(),
                                            DeviceGlyph::FanSpin,
                                            if is_turbo { WARN_AMBER } else { TEXT_DIM },
                                        );
                                        ui.label(
                                            RichText::new(fan_txt)
                                                .font(f_b(12.0))
                                                .color(if is_turbo { WARN_AMBER } else { TEXT_MAIN }),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if f_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if f_resp.clicked() {
                                    self.tab = Tab::Performance;
                                }

                                header_vsep(ui);

                                let pwr_txt = match (st.hw.on_ac, st.hw.battery_pct) {
                                    (Some(true), Some(b)) => format!("CA · {b}%"),
                                    (Some(false), Some(b)) => format!("Bat · {b}%"),
                                    _ => "AC".into(),
                                };
                                ui.label(RichText::new(pwr_txt).font(f_sb(11.5)).color(TEXT_DIM));
                            });
                        });

                    ui.add_space(8.0);

                    // boton .header-btn (Liberar RAM) a la izquierda de .header-status como en index.html line 180
                    let ram_lbl = format!("RAM {:.0}% · Liberar", st.hw.ram_pct);
                    let (ram_rect, ram_resp) =
                        ui.allocate_exact_size(Vec2::new(152.0, 34.0), Sense::click());
                    if ram_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(ram_rect, 9.0, accent_bg());
                    ui.painter().rect_stroke(
                        ram_rect,
                        9.0,
                        Stroke::new(
                            1.1_f32,
                            if ram_resp.hovered() { ac } else { accent_muted() },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    paint_device_glyph(
                        ui.painter(),
                        Pos2::new(ram_rect.left() + 17.0, ram_rect.center().y),
                        DeviceGlyph::RamChip,
                        ac,
                    );
                    ui.painter().text(
                        Pos2::new(ram_rect.left() + 30.0, ram_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        ram_lbl,
                        f_b(12.0),
                        TEXT_MAIN,
                    );
                    if ram_resp.clicked() {
                        self.backend.clean_ram();
                    }
                });

                // area principal de pestanas
                let body_h = (ui.available_height() - 42.0).max(200.0);
                let (body_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), body_h), Sense::hover());
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect.shrink2(Vec2::new(22.0, 12.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                egui::ScrollArea::vertical()
                    .id_salt("vortex_main_scroll")
                    .auto_shrink([false, false])
                    .show(&mut body_ui, |ui| {
                        match self.tab {
                            Tab::Dashboard => match render_dashboard(ui, &self.backend, &st) {
                                DashNav::None => {}
                                DashNav::Performance => self.tab = Tab::Performance,
                                DashNav::Audio => self.tab = Tab::Audio,
                                DashNav::OpenGamepadModal => {
                                    self.gamepad.modal_open = true;
                                }
                            },
                            Tab::Diagnostics => render_diagnostics(ui, &self.backend, &st),
                            Tab::Performance => {
                                if self.perf.render(ui, &self.backend, &st) {
                                    self.tab = Tab::Dashboard;
                                }
                            }
                            Tab::Gamepad => self.gamepad.render(ui, &self.backend, &st),
                            Tab::Display => self.display.render(ui, &self.backend, &st),
                            Tab::Audio => self.audio.render(ui, &self.backend, &st),
                            Tab::Startup => self.startup.render(ui, &self.backend, &st),
                            Tab::Cleanup => self.cleanup.render(ui, &self.backend, &st),
                            Tab::Settings => render_settings(ui, &self.backend, &st),
                        }
                    });

                // barra inferior .app-console-bar
                let log_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 22.0, full_rect.bottom() - 34.0),
                    Pos2::new(full_rect.right() - 22.0, full_rect.bottom() - 7.0),
                );
                ui.painter()
                    .rect_filled(log_rect, 8.0, Color32::from_rgb(9, 13, 24));
                ui.painter().rect_stroke(
                    log_rect,
                    8.0,
                    Stroke::new(1.0_f32, BORDER_LINE),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(log_rect.left() + 14.0, log_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Registro",
                    f_sb(11.0),
                    TEXT_FAINT,
                );
                ui.painter().text(
                    Pos2::new(log_rect.left() + 74.0, log_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("[{}]: {}", self.last_log_time, self.last_log_text),
                    f_r(11.5),
                    TEXT_DIM,
                );
            });

        // modal de pantalla completa #gamepad-studio-modal (ps5 / xbox console ui igual a index.html)
        if self.gamepad.modal_open {
            self.gamepad.render_fullscreen_modal(ctx, &self.backend, &st);
        }
    }
}

fn header_vsep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 15.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(r.center().x, r.top() + 1.0),
            Pos2::new(r.center().x, r.bottom() - 1.0),
        ],
        Stroke::new(1.0_f32, BORDER_LINE),
    );
}

fn load_window_icon() -> Option<egui::IconData> {
    let (w, h, rgba) = decode_best_vortex_logo_rgba()?;
    Some(egui::IconData {
        rgba,
        width: w,
        height: h,
    })
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();

    // banderas silenciosas usadas por el instalador inno setup (installer.iss)
    if let Some(pos) = args.iter().position(|a| a == "--set-autostart") {
        let val = args.get(pos + 1).map(|s| s.to_lowercase()).unwrap_or_else(|| "on".into());
        let enable = matches!(val.as_str(), "on" | "1" | "true" | "yes");
        let _ = backend::audio_startup::set_vortex_autostart(enable);
        return Ok(());
    }
    if args.iter().any(|a| a == "--setup-apo") {
        return Ok(());
    }
    if args.iter().any(|a| a == "--setup-vigem") {
        let _ = backend::dualsense::install_vigembus_driver();
        return Ok(());
    }

    // 1. si ya hay una instancia activa en bandeja, restaurar su ventana al instante sin pedir uac
    if backend::tray::wake_existing_instance_if_running() {
        return Ok(());
    }

    // 2. elevar a administrador para control wmi bios hp (hpqBIntM); si el usuario cancela uac, abrir igual sin cerrarse
    let skip_elev = args.iter().any(|a| a == "--no-elevate");
    if !skip_elev && !backend::tray::is_running_as_admin() && backend::tray::try_elevate_self() {
        return Ok(());
    }

    // 3. actualizar C:\Program Files\VortexCore Hub\VortexCoreHub.exe si todavia tenia el binario viejo de python
    backend::tray::sync_installed_program_files_binary();

    if !backend::tray::ensure_single_instance_or_wake() {
        return Ok(());
    }
    let start_hidden = args.iter().any(|a| a == "--minimized" || a == "--tray" || a == "-m");
    let mut vp = egui::ViewportBuilder::default()
        .with_title("VortexCore Hub")
        .with_inner_size([1340.0, 860.0])
        .with_min_inner_size([1020.0, 660.0])
        .with_visible(!start_hidden);
    if let Some(icon) = load_window_icon() {
        vp = vp.with_icon(std::sync::Arc::new(icon));
    }
    let opts = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };
    eframe::run_native(
        "VortexCore Hub",
        opts,
        Box::new(move |cc| Ok(Box::new(VortexNativeApp::new(cc, start_hidden)))),
    )
}
