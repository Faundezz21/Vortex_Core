// pestana ajustes: fiel a tab-settings del webview (filas con iconos, autoinicio, colores de acento y arquitectura)
use eframe::egui::{self, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, card, draw_vortex_logo, f_b, f_r, f_sb, sync_accent_key, BG_INSET, BORDER_LINE,
    OK_GREEN, SURFACE_2, TEXT_DIM, TEXT_MAIN,
};
use crate::widgets::{icon_box, page_header, pill_badge, pill_switch, secondary_btn, NavIcon};

const ACCENT_THEMES: [(&str, &str, Color32); 5] = [
    ("cyan", "Cyan Vortex", Color32::from_rgb(34, 211, 238)),
    ("omen", "Rojo Omen", Color32::from_rgb(244, 63, 94)),
    ("violet", "Violeta", Color32::from_rgb(168, 85, 247)),
    ("emerald", "Esmeralda", Color32::from_rgb(16, 185, 129)),
    ("minimal", "Minimal", Color32::from_rgb(241, 245, 249)),
];

pub fn render_settings(ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
    let ac = accent();
    page_header(
        ui,
        "Ajustes del sistema",
        "Auto-inicio con Windows en bandeja, icono térmico en vivo y personalización de color de acento.",
    );
    ui.add_space(14.0);

    // 1. autoinicio con windows
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Startup, ac);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Auto-Inicio con Windows").font(f_sb(14.5)).color(TEXT_MAIN));
                ui.label(
                    RichText::new("Inicia VortexCore Hub automáticamente en segundo plano minimizado en la bandeja.")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut auto = st.autostart_vortex;
                if pill_switch(ui, &mut auto) {
                    backend.toggle_vortex_autostart(auto);
                }
                ui.label(
                    RichText::new(if st.autostart_vortex { "Activado" } else { "Apagado" })
                        .font(f_sb(12.0))
                        .color(if st.autostart_vortex { OK_GREEN } else { TEXT_DIM }),
                );
            });
        });
    });

    ui.add_space(12.0);

    // 1b. bandeja del sistema (iconos ocultos) y grados de cpu en vivo
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Perf, ac);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Temperatura de CPU en vivo en la bandeja")
                        .font(f_sb(14.5))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new("Muestra los grados en el icono del reloj. Clic derecho abre el menú rápido y clic izquierdo el mezclador de audio.")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut ti = st.tray_temp_icon;
                if pill_switch(ui, &mut ti) {
                    backend.set_tray_temp_icon(ti);
                }
                if secondary_btn(ui, "Ocultar en bandeja") {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    });

    ui.add_space(12.0);

    // 2. modo juego automatico
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Gamepad, OK_GREEN);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Modo Juego y restauración automática").font(f_sb(14.5)).color(TEXT_MAIN));
                ui.label(
                    RichText::new("Sube automáticamente a Rendimiento + Turbina 100% al abrir un juego y vuelve a Equilibrado al cerrarlo.")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut gm = st.game_mode_auto;
                if pill_switch(ui, &mut gm)
                    && let Ok(mut g) = backend.state.lock()
                {
                    g.game_mode_auto = gm;
                }
                ui.label(
                    RichText::new(if st.game_mode_auto { "Activado" } else { "Apagado" })
                        .font(f_sb(12.0))
                        .color(if st.game_mode_auto { OK_GREEN } else { TEXT_DIM }),
                );
            });
        });
    });

    ui.add_space(12.0);

    // 3. selector de color de acento (cambia toda la interfaz en vivo)
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Settings, ac);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Color de acento").font(f_b(14.5)).color(TEXT_MAIN));
                ui.label(
                    RichText::new("Personaliza el color principal de botones activos, switches, gráficos y bandeja en todo VortexCore.")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
            });
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            for (key, lbl, col) in ACCENT_THEMES {
                let active = st.accent_key == key;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(124.0, 36.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(99), if active { SURFACE_2 } else { BG_INSET });
                p.rect_stroke(
                    rect,
                    CornerRadius::same(99),
                    Stroke::new(
                        if active { 1.6_f32 } else { 1.0_f32 },
                        if active { col } else { BORDER_LINE },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.circle_filled(Pos2::new(rect.left() + 16.0, rect.center().y), 5.5, col);
                p.text(
                    Pos2::new(rect.left() + 28.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    lbl,
                    f_b(11.5),
                    if active { TEXT_MAIN } else { TEXT_DIM },
                );
                if resp.clicked()
                    && let Ok(mut g) = backend.state.lock()
                {
                    g.accent_key = key.to_string();
                    sync_accent_key(key);
                    g.status_msg = format!("Color de acento actualizado a {lbl}.");
                }
            }
        });
    });

    ui.add_space(12.0);

    // 4. informacion del motor rust con logo oficial Vortex 256x256
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            draw_vortex_logo(ui, 40.0);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("VortexCore Hub v8.0 · Motor Rust").font(f_b(14.5)).color(TEXT_MAIN));
                    pill_badge(ui, "UAC ADMIN INTEGRADO", OK_GREEN);
                    pill_badge(ui, "0 WEBVIEW2 · 0 PYTHON", ac);
                });
                ui.label(
                    RichText::new("Manifiesto UAC integrado para acceso directo a BIOS HP (hpqBIntM), Modern Standby Power Overlays, Core Audio WASAPI y HID DualSense.")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
            });
        });
    });
}
