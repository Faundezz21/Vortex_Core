// pestana arranque: replica 1:1 de tab-startup en index.html (.startup-grid en 2 columnas con icono inicial y pills)
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Pos2, RichText, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use std::collections::HashMap;
use crate::backend::audio_startup::{extract_startup_icon_rgba, StartupApp};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, blend_dark, card, f_b, f_mb, f_r, inset_box, BG_INSET, BORDER_LINE, OK_GREEN,
    SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_FAINT, TEXT_MAIN,
};
use crate::widgets::{pill_badge, pill_switch};

#[derive(Default)]
pub struct StartupView {
    pub filter: String,
    pub icons: HashMap<String, Option<TextureHandle>>,
}

fn load_startup_icon(
    ctx: &egui::Context,
    cache: &mut HashMap<String, Option<TextureHandle>>,
    app: &StartupApp,
) -> Option<TextureHandle> {
    let key = format!("{}|{}", app.name, app.command);
    if let Some(cached) = cache.get(&key) {
        return cached.clone();
    }
    let tex = extract_startup_icon_rgba(&app.command).map(|(w, h, rgba)| {
        let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        ctx.load_texture(format!("st_ic_{key}"), ci, TextureOptions::LINEAR)
    });
    cache.insert(key, tex.clone());
    tex
}

fn render_startup_item(
    ui: &mut egui::Ui,
    backend: &VortexBackend,
    app: &StartupApp,
    icons: &mut HashMap<String, Option<TextureHandle>>,
    ac: Color32,
) {
    inset_box().show(ui, |ui| {
        ui.horizontal(|ui| {
            let icon_tex = load_startup_icon(ui.ctx(), icons, app);
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            if let Some(tex) = icon_tex {
                ui.painter()
                    .rect_filled(ir, CornerRadius::same(8), Color32::from_rgb(16, 22, 36));
                egui::Image::new((tex.id(), Vec2::splat(24.0)))
                    .corner_radius(CornerRadius::same(5))
                    .paint_at(ui, ir.shrink(5.0));
            } else {
                let ch = app
                    .name
                    .chars()
                    .next()
                    .unwrap_or('A')
                    .to_uppercase()
                    .to_string();
                ui.painter().rect_filled(
                    ir,
                    8.0,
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
            }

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
            let filter_w = (avail_w - 4.0).clamp(200.0, 360.0);
            egui::Frame::new()
                .fill(SURFACE_2)
                .stroke(Stroke::new(1.0_f32, BORDER_LINE))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_max_width(filter_w);
                    ui.horizontal(|ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        let p = ui.painter();
                        let st_ic = Stroke::new(1.5_f32, TEXT_DIM);
                        p.circle_stroke(Pos2::new(sr.center().x - 1.5, sr.center().y - 1.5), 4.8, st_ic);
                        p.line_segment(
                            [
                                Pos2::new(sr.center().x + 2.0, sr.center().y + 2.0),
                                Pos2::new(sr.center().x + 5.8, sr.center().y + 5.8),
                            ],
                            st_ic,
                        );
                        ui.add_space(4.0);
                        let edit_w = (filter_w - if self.filter.is_empty() { 40.0 } else { 62.0 }).max(120.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter)
                                .frame(false)
                                .hint_text("Buscar app (Discord, Steam, Spotify...)")
                                .desired_width(edit_w),
                        );
                        if !self.filter.is_empty() {
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                            if cresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let ccol = if cresp.hovered() { TEXT_MAIN } else { TEXT_DIM };
                            ui.painter().text(
                                cr.center(),
                                egui::Align2::CENTER_CENTER,
                                "×",
                                f_b(14.0),
                                ccol,
                            );
                            if cresp.clicked() {
                                self.filter.clear();
                            }
                        }
                    });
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
                    render_startup_item(ui, backend, chunk[0], &mut self.icons, ac);
                } else {
                    ui.columns(cols_count, |cols| {
                        for (ci, app) in chunk.iter().enumerate() {
                            render_startup_item(&mut cols[ci], backend, app, &mut self.icons, ac);
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
    }
}
