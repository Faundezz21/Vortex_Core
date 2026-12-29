// pestana ajustes: configuracion general, bandeja, color de acento y acerca de
use eframe::egui::{self, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, card, draw_vortex_logo, f_b, f_r, f_sb, inset_box, sync_accent_key, BORDER_LINE,
    OK_GREEN, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, Tone,
};
use crate::widgets::{
    card_label, icon_box, page_header, pill_badge, pill_switch, secondary_btn, NavIcon,
};

const ACCENT_THEMES: [(&str, &str, Color32); 5] = [
    ("cyan", "Cyan Vortex", Color32::from_rgb(34, 211, 238)),
    ("omen", "Rojo Omen", Color32::from_rgb(244, 63, 94)),
    ("violet", "Violeta", Color32::from_rgb(168, 85, 247)),
    ("emerald", "Esmeralda", Color32::from_rgb(16, 185, 129)),
    ("minimal", "Minimal", Color32::from_rgb(241, 245, 249)),
];

fn setting_row(
    ui: &mut egui::Ui,
    icon: NavIcon,
    ic_col: Color32,
    title: &str,
    desc: &str,
    right_ui: impl FnOnce(&mut egui::Ui),
) {
    inset_box().show(ui, |ui| {
        let avail = ui.available_width();
        let ctrl_reserve = if avail < 560.0 { 130.0 } else { 190.0 };
        let txt_w = (avail - 52.0 - ctrl_reserve).max(150.0);
        ui.horizontal(|ui| {
            icon_box(ui, icon, ic_col);
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                Vec2::new(txt_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.label(RichText::new(title).font(f_sb(14.0)).color(TEXT_MAIN));
                    ui.add(
                        egui::Label::new(RichText::new(desc).font(f_r(12.0)).color(TEXT_DIM)).wrap(),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right_ui);
        });
    });
}

pub fn render_settings(ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
    let ac = accent();
    page_header(
        ui,
        "Ajustes del sistema",
        "Comportamiento de Windows, bandeja del sistema y apariencia de VortexCore.",
    );
    ui.add_space(12.0);

    // 1. grupo unificado: comportamiento y bandeja
    card().show(ui, |ui| {
        card_label(ui, "COMPORTAMIENTO Y BANDEJA");
        ui.add_space(8.0);

        setting_row(
            ui,
            NavIcon::Startup,
            ac,
            "Auto-Inicio con Windows",
            "Inicia VortexCore Hub elevado al encender Windows minimizado en la bandeja.",
            |ui| {
                let mut auto = st.autostart_vortex;
                if pill_switch(ui, &mut auto) {
                    backend.toggle_vortex_autostart(auto);
                }
                ui.label(
                    RichText::new(if st.autostart_vortex { "Activado" } else { "Apagado" })
                        .font(f_sb(11.5))
                        .color(if st.autostart_vortex { OK_GREEN } else { TEXT_DIM }),
                );
            },
        );

        ui.add_space(8.0);

        setting_row(
            ui,
            NavIcon::Perf,
            ac,
            "Temperatura de CPU en la bandeja",
            "Muestra los grados en el reloj. Clic derecho abre menú rápido y clic izquierdo el mezclador.",
            |ui| {
                let mut ti = st.tray_temp_icon;
                if pill_switch(ui, &mut ti) {
                    backend.set_tray_temp_icon(ti);
                }
                if secondary_btn(ui, "Minimizar") {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
        );

        ui.add_space(8.0);

        setting_row(
            ui,
            NavIcon::Gamepad,
            OK_GREEN,
            "Modo Juego y restauración automática",
            "Activa Rendimiento + Turbina al 100% al iniciar un juego y vuelve al modo anterior al salir.",
            |ui| {
                let mut gm = st.game_mode_auto;
                if pill_switch(ui, &mut gm)
                    && let Ok(mut g) = backend.state.lock()
                {
                    g.game_mode_auto = gm;
                }
                ui.label(
                    RichText::new(if st.game_mode_auto { "Activado" } else { "Apagado" })
                        .font(f_sb(11.5))
                        .color(if st.game_mode_auto { OK_GREEN } else { TEXT_DIM }),
                );
            },
        );
    });

    ui.add_space(12.0);

    // 2. selector de color de acento
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Settings, ac);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Color de acento").font(f_b(14.5)).color(TEXT_MAIN));
                ui.label(
                    RichText::new(
                        "Personaliza el acento de botones activos, switches, gráficos y bandeja en toda la aplicación.",
                    )
                    .font(f_r(12.0))
                    .color(TEXT_DIM),
                );
            });
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            for (key, lbl, col) in ACCENT_THEMES {
                let active = st.accent_key == key;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(126.0, 34.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    CornerRadius::same(9),
                    if active {
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26)
                    } else if resp.hovered() {
                        SURFACE_3
                    } else {
                        SURFACE_2
                    },
                );
                p.rect_stroke(
                    rect,
                    CornerRadius::same(9),
                    Stroke::new(
                        if active { 1.5_f32 } else { 1.0_f32 },
                        if active { col } else { BORDER_LINE },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.circle_filled(Pos2::new(rect.left() + 14.0, rect.center().y), 4.5, col);
                p.text(
                    Pos2::new(rect.left() + 26.0, rect.center().y),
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

    // 3. ficha tecnica del motor y credito
    card().tone(Tone::Navy).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            draw_vortex_logo(ui, 40.0);
            ui.add_space(6.0);
            let info_w = (ui.available_width() - 180.0).max(220.0);
            ui.allocate_ui_with_layout(
                Vec2::new(info_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("VortexCore Hub v8.0")
                                .font(f_b(14.5))
                                .color(TEXT_MAIN),
                        );
                        pill_badge(ui, "RUST NATIVO", ac);
                        pill_badge(ui, "ADMIN UAC", OK_GREEN);
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Motor OpenGL puro sin WebView2 ni Python: control térmico WMI BIOS HP, Core Audio WASAPI, CCD multi-monitor, PresentMon ETW y HID DualSense.",
                            )
                            .font(f_r(12.0))
                            .color(TEXT_DIM),
                        )
                        .wrap(),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.vertical(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if secondary_btn(ui, "Cerrar VortexCore") {
                            backend.quit_app();
                        }
                    });
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.hyperlink_to(
                            RichText::new("Desarrollado por Faundezz21")
                                .font(f_r(11.0))
                                .color(TEXT_FAINT),
                            "https://github.com/Faundezz21",
                        );
                    });
                });
            });
        });
    });
}
