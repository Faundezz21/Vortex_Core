// pestana arranque: replica 1:1 de tab-startup en index.html (.startup-grid en 2 columnas con icono inicial y pills)
use eframe::egui::{self, RichText, Sense, Vec2};
use crate::backend::audio_startup::StartupApp;
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET, OK_GREEN, SURFACE_3,
    TEXT_DIM, TEXT_FAINT, TEXT_MAIN,
};
use crate::widgets::{pill_badge, pill_switch};

#[derive(Default)]
pub struct StartupView {
    pub filter: String,
}

fn render_startup_item(
    ui: &mut egui::Ui,
    backend: &VortexBackend,
    app: &StartupApp,
    ac: egui::Color32,
) {
    inset_box().show(ui, |ui| {
        ui.horizontal(|ui| {
            let ch = app
                .name
                .chars()
                .next()
                .unwrap_or('A')
                .to_uppercase()
                .to_string();
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            ui.painter().rect_filled(
                ir,
                9.0,
                if app.enabled {
                    blend_dark(BG_INSET, ac, 0.18)
                } else {
                    SURFACE_3
                },
            );
            ui.painter().text(
                ir.center(),
                egui::Align2::CENTER_CENTER,
                ch,
                f_b(14.0),
                if app.enabled { ac } else { TEXT_DIM },
            );

            ui.add_space(6.0);

            // reservar espacio fijo a la derecha para el switch antes del texto para evitar desbordes
            let switch_reserve = 50.0_f32;
            let txt_w = (ui.available_width() - switch_reserve).max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(txt_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_max_width(txt_w);
                    ui.horizontal(|ui| {
                        let name_w = (txt_w - 64.0).max(50.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_w, 0.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&app.name).font(f_b(13.0)).color(
                                            if app.enabled {
                                                TEXT_MAIN
                                            } else {
                                                TEXT_DIM
                                            },
                                        ),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        pill_badge(
                            ui,
                            &app.scope,
                            if app.enabled { OK_GREEN } else { TEXT_DIM },
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(&app.command)
                                .font(f_mb(10.5))
                                .color(TEXT_DIM),
                        )
                        .truncate(),
                    );
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut en = app.enabled;
                if pill_switch(ui, &mut en) {
                    backend.toggle_startup(app.name.clone(), app.scope.clone(), en);
                }
            });
        });
    });
}

impl StartupView {
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        let ac = accent();

        card().show(ui, |ui| {
            let avail_w = ui.available_width();
            ui.horizontal_wrapped(|ui| {
                let head_w = (avail_w - 115.0).max(220.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(head_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.label(
                            RichText::new("Programas que se abren al iniciar")
                                .font(f_b(16.5))
                                .color(TEXT_MAIN),
                        );
                        ui.label(
                            RichText::new(
                                "Desactiva lo que no necesitas al encender Windows para ahorrar RAM (equivale a la pestaña Inicio del Administrador de tareas).",
                            )
                            .font(f_r(12.0))
                            .color(TEXT_DIM),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, &format!("{} entradas", st.startup_apps.len()), ac);
                });
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Filtrar:").font(f_sb(12.0)).color(TEXT_DIM));
                let filter_w = (avail_w - 70.0).clamp(160.0, 340.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Buscar app (Discord, Steam, Spotify...)")
                        .desired_width(filter_w),
                );
            });

            ui.add_space(10.0);
            let q = self.filter.to_lowercase();
            let filtered: Vec<_> = st
                .startup_apps
                .iter()
                .filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q))
                .collect();

            if filtered.is_empty() {
                ui.label(
                    RichText::new("No hay programas que coincidan con el filtro.")
                        .font(f_r(12.5))
                        .color(TEXT_FAINT),
                );
                return;
            }

            // columnas adaptables segun ancho disponible (1, 2 o 3 columnas)
            let cols_count = if avail_w >= 1200.0 {
                3
            } else if avail_w >= 680.0 {
                2
            } else {
                1
            };

            for chunk in filtered.chunks(cols_count) {
                if cols_count == 1 {
                    render_startup_item(ui, backend, chunk[0], ac);
                } else {
                    ui.columns(cols_count, |cols| {
                        for (ci, app) in chunk.iter().enumerate() {
                            render_startup_item(&mut cols[ci], backend, app, ac);
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
    }
}
