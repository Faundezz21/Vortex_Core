// pestana arranque: replica 1:1 de tab-startup en index.html (.startup-grid en 2 columnas con icono inicial y pills)
use eframe::egui::{self, RichText, Sense, Vec2};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET, OK_GREEN, SURFACE_3,
    TEXT_DIM, TEXT_MAIN,
};
use crate::widgets::{pill_badge, pill_switch};

#[derive(Default)]
pub struct StartupView {
    pub filter: String,
}

impl StartupView {
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        let ac = accent();

        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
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
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(
                        ui,
                        &format!("{} entradas", st.startup_apps.len()),
                        ac,
                    );
                });
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filtrar:").font(f_sb(12.0)).color(TEXT_DIM));
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Buscar app (Discord, Steam, Spotify...)")
                        .desired_width(280.0),
                );
            });

            ui.add_space(10.0);
            let q = self.filter.to_lowercase();
            let filtered: Vec<_> = st
                .startup_apps
                .iter()
                .filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q))
                .collect();

            // cuadricula de 2 columnas igual a .startup-grid de index.html
            for pair in filtered.chunks(2) {
                ui.columns(2, |cols| {
                    for (ci, app) in pair.iter().enumerate() {
                        inset_box().show(&mut cols[ci], |ui| {
                            ui.horizontal(|ui| {
                                // icono circular/redondeado con la inicial (.sic-icon)
                                let ch = app
                                    .name
                                    .chars()
                                    .next()
                                    .unwrap_or('A')
                                    .to_uppercase()
                                    .to_string();
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                ui.painter().rect_filled(
                                    ir,
                                    10.0,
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
                                    f_b(14.5),
                                    if app.enabled { ac } else { TEXT_DIM },
                                );

                                ui.add_space(4.0);
                                let txt_w = (ui.available_width() - 62.0).max(90.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(txt_w, 38.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&app.name)
                                                        .font(f_b(13.0))
                                                        .color(if app.enabled {
                                                            TEXT_MAIN
                                                        } else {
                                                            TEXT_DIM
                                                        }),
                                                )
                                                .truncate(),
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

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let mut en = app.enabled;
                                        if pill_switch(ui, &mut en) {
                                            backend.toggle_startup(
                                                app.name.clone(),
                                                app.scope.clone(),
                                                en,
                                            );
                                        }
                                    },
                                );
                            });
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
    }
}
