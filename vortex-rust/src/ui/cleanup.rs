// pestana limpieza de windows: replica 1:1 de tab-debloat en index.html (4 paneles con cuadriculas 2-col y marcar recomendadas)
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, RichText, Sense, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use std::collections::{HashMap, HashSet};
use crate::backend::cleanup::UwpApp;
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET, BORDER_LINE, ERR_RED,
    OK_GREEN, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, WARN_AMBER,
};
use crate::widgets::{danger_btn, pill_badge, pill_switch, primary_btn, secondary_btn};

#[derive(Default)]
pub struct CleanupView {
    pub disk_sel: HashSet<String>,
    pub disk_synced: bool,
    pub leftover_sel: HashSet<String>,
    pub leftover_synced: bool,
    pub uwp_sel: HashSet<String>,
    pub uwp_requested: bool,
    pub uwp_icons: HashMap<String, Option<TextureHandle>>,
}

fn is_recommended_bloat(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("bing")
        || low.contains("solitaire")
        || low.contains("clipchamp")
        || low.contains("feedback")
        || low.contains("gethelp")
        || low.contains("getstarted")
        || low.contains("yourphone")
        || low.contains("people")
        || low.contains("zune")
}

fn load_uwp_icon_tex(
    ctx: &egui::Context,
    cache: &mut HashMap<String, Option<TextureHandle>>,
    app: &UwpApp,
) -> Option<TextureHandle> {
    if let Some(cached) = cache.get(&app.full_name) {
        return cached.clone();
    }
    let tex = app.icon_path.as_ref().and_then(|path| {
        let bytes = std::fs::read(path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let sz = [img.width() as usize, img.height() as usize];
        let ci = ColorImage::from_rgba_unmultiplied(sz, img.as_raw());
        Some(ctx.load_texture(format!("uwp_ic_{}", app.full_name), ci, TextureOptions::LINEAR))
    });
    cache.insert(app.full_name.clone(), tex.clone());
    tex
}

impl CleanupView {
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        if !self.uwp_requested {
            self.uwp_requested = true;
            backend.load_uwp_apps();
        }
        let ac = accent();

        // 1. restaurar velocidad (limpieza profunda sin formatear) - index.html line 1744
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Restaurar velocidad (Limpieza profunda sin formatear)")
                            .font(f_b(15.5))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Elimina toda la basura acumulada (temporales, Prefetch, cachés de GPU/navegadores, Windows Update/WinSxS, DNS y RAM en espera).",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                    ui.label(
                        RichText::new("Mantiene todas tus apps, archivos y configuraciones.")
                            .font(f_sb(11.5))
                            .color(OK_GREEN),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !st.busy && primary_btn(ui, "Limpieza profunda") {
                        backend.run_deep_refresh();
                    }
                });
            });
        });

        ui.add_space(12.0);

        // 2. escaneo profundo de restos (tareas, drivers, registro y carpetas) - index.html line 1758
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(
                            "Escaneo profundo de restos (Tareas, Drivers, Registro y Carpetas)",
                        )
                        .font(f_b(15.5))
                        .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Detecta servicios con ejecutables borrados, drivers antiguos duplicados, entradas muertas del Registro y carpetas residuales.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.leftover_sel.is_empty()
                        && !st.busy
                        && danger_btn(
                            ui,
                            &format!("Eliminar seleccionados ({})", self.leftover_sel.len()),
                        )
                    {
                        let ids = self.leftover_sel.clone();
                        self.leftover_sel.clear();
                        self.leftover_synced = false;
                        backend.clean_leftovers(ids);
                    }
                    if !st.busy && secondary_btn(ui, "Buscar restos") {
                        self.leftover_synced = false;
                        backend.scan_leftovers();
                    }
                });
            });

            ui.add_space(10.0);

            if st.leftovers_scanned {
                if !self.leftover_synced {
                    self.leftover_sel.clear();
                    for it in &st.leftovers {
                        if it.safe_default {
                            self.leftover_sel.insert(it.id.clone());
                        }
                    }
                    self.leftover_synced = true;
                }

                if st.leftovers.is_empty() {
                    pill_badge(ui, "Sistema limpio · 0 restos huérfanos", OK_GREEN);
                } else {
                    for pair in st.leftovers.chunks(2) {
                        ui.columns(2, |cols| {
                            for (ci, it) in pair.iter().enumerate() {
                                inset_box().show(&mut cols[ci], |ui| {
                                    ui.horizontal(|ui| {
                                        let mut on = self.leftover_sel.contains(&it.id);
                                        if pill_switch(ui, &mut on) {
                                            if on {
                                                self.leftover_sel.insert(it.id.clone());
                                            } else {
                                                self.leftover_sel.remove(&it.id);
                                            }
                                        }
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(&it.title)
                                                        .font(f_b(12.5))
                                                        .color(TEXT_MAIN),
                                                );
                                                pill_badge(
                                                    ui,
                                                    &it.category,
                                                    if it.safe_default { ac } else { WARN_AMBER },
                                                );
                                                if it.mb > 0.01 {
                                                    pill_badge(
                                                        ui,
                                                        &format!("{:.1} MB", it.mb),
                                                        WARN_AMBER,
                                                    );
                                                }
                                            });
                                            ui.label(
                                                RichText::new(&it.detail)
                                                    .font(f_r(11.0))
                                                    .color(TEXT_DIM),
                                            );
                                        });
                                    });
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
            } else {
                ui.label(
                    RichText::new(
                        "Pulsa \"Buscar restos\" para analizar tareas muertas, drivers antiguos, Registro y carpetas residuales.",
                    )
                    .font(f_r(12.0))
                    .color(TEXT_DIM),
                );
            }
        });

        ui.add_space(12.0);

        // 3. limpiador de espacio real (temporales y cache de shaders) - index.html line 1776
        card().show(ui, |ui| {
            if !self.disk_synced && !st.cleanup_cats.is_empty() {
                for c in &st.cleanup_cats {
                    if c.default_checked && c.bytes > 0 {
                        self.disk_sel.insert(c.id.clone());
                    }
                }
                self.disk_synced = true;
            }
            let total_mb: f32 = st
                .cleanup_cats
                .iter()
                .map(|c| c.bytes as f32 / 1_048_576.0)
                .sum();

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Limpiador de espacio real (Temporales y caché de shaders)")
                            .font(f_b(15.5))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Elimina archivos temporales y caché gráfica sin tocar documentos, contraseñas ni datos personales.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.disk_sel.is_empty() && primary_btn(ui, "Limpiar seleccionadas") {
                        backend.run_cleanup(self.disk_sel.clone());
                    }
                    if secondary_btn(ui, "Escanear") {
                        self.disk_synced = false;
                        backend.refresh_cleanup_scan();
                    }
                    pill_badge(ui, &format!("{total_mb:.1} MB"), ac);
                });
            });

            ui.add_space(10.0);
            for pair in st.cleanup_cats.chunks(2) {
                ui.columns(2, |cols| {
                    for (ci, cat) in pair.iter().enumerate() {
                        let mb = (cat.bytes as f32) / 1_048_576.0;
                        inset_box().show(&mut cols[ci], |ui| {
                            ui.horizontal(|ui| {
                                let mut on = self.disk_sel.contains(&cat.id);
                                if pill_switch(ui, &mut on) {
                                    if on {
                                        self.disk_sel.insert(cat.id.clone());
                                    } else {
                                        self.disk_sel.remove(&cat.id);
                                    }
                                }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&cat.name)
                                                .font(f_b(12.5))
                                                .color(TEXT_MAIN),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{mb:.1} MB · {} arch.",
                                                        cat.files
                                                    ))
                                                    .font(f_mb(11.5))
                                                        .color(if mb > 50.0 {
                                                            WARN_AMBER
                                                        } else {
                                                            ac
                                                        }),
                                                );
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&cat.desc)
                                            .font(f_r(11.0))
                                            .color(TEXT_DIM),
                                    );
                                });
                            });
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });

        ui.add_space(12.0);

        // 4. aplicaciones preinstaladas (debloat-card de index.html line 1794)
        card().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Aplicaciones preinstaladas")
                            .font(f_b(15.5))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Quita apps preinstaladas que no usas. Microsoft Edge, WebView2 y la Tienda nunca se tocan.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.uwp_sel.is_empty()
                        && danger_btn(
                            ui,
                            &format!("Quitar seleccionadas ({})", self.uwp_sel.len()),
                        )
                    {
                        let pkgs = self.uwp_sel.clone();
                        self.uwp_sel.clear();
                        backend.remove_uwp(pkgs);
                    }
                    if primary_btn(ui, "Marcar recomendadas") {
                        for app in &st.uwp_apps {
                            if is_recommended_bloat(&app.name) {
                                self.uwp_sel.insert(app.full_name.clone());
                            }
                        }
                    }
                    if secondary_btn(ui, "Volver a buscar") {
                        self.uwp_icons.clear();
                        backend.load_uwp_apps();
                    }
                    pill_badge(ui, &format!("{} paquetes", st.uwp_apps.len()), ac);
                });
            });

            ui.add_space(10.0);
            let apps: Vec<_> = st.uwp_apps.iter().take(36).collect();
            let avail_w = ui.available_width();
            let cols_count = if avail_w >= 1180.0 {
                3
            } else if avail_w >= 680.0 {
                2
            } else {
                1
            };

            for chunk in apps.chunks(cols_count) {
                let mut render_uwp_card = |ui: &mut egui::Ui, app: &UwpApp| {
                    let mut on = self.uwp_sel.contains(&app.full_name);
                    let rec = is_recommended_bloat(&app.name);
                    let fill = if on {
                        blend_dark(BG_INSET, ERR_RED, 0.14)
                    } else {
                        SURFACE_2
                    };
                    let bd = if on { ERR_RED } else { BORDER_LINE };
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, bd))
                        .corner_radius(CornerRadius::same(11))
                        .inner_margin(egui::Margin::symmetric(11, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let icon_tex = load_uwp_icon_tex(ui.ctx(), &mut self.uwp_icons, app);
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                if let Some(tex) = icon_tex {
                                    ui.painter().rect_filled(
                                        ir,
                                        CornerRadius::same(7),
                                        Color32::from_rgb(16, 22, 36),
                                    );
                                    egui::Image::new((tex.id(), Vec2::splat(24.0)))
                                        .corner_radius(CornerRadius::same(5))
                                        .paint_at(ui, ir.shrink(3.0));
                                } else {
                                    let ch = app
                                        .display_name
                                        .chars()
                                        .next()
                                        .unwrap_or('A')
                                        .to_uppercase()
                                        .to_string();
                                    ui.painter().rect_filled(ir, CornerRadius::same(7), SURFACE_3);
                                    ui.painter().text(
                                        ir.center(),
                                        egui::Align2::CENTER_CENTER,
                                        ch,
                                        f_b(13.0),
                                        if rec { WARN_AMBER } else { ac },
                                    );
                                }

                                ui.add_space(6.0);
                                let txt_w = (ui.available_width() - 52.0).max(70.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(txt_w, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.set_max_width(txt_w);
                                        ui.horizontal(|ui| {
                                            let name_w = if rec {
                                                (txt_w - 86.0).max(40.0)
                                            } else {
                                                txt_w
                                            };
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(name_w, 0.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&app.display_name)
                                                                .font(f_b(12.5))
                                                                .color(TEXT_MAIN),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                            if rec {
                                                pill_badge(ui, "Opcional", WARN_AMBER);
                                            }
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&app.name)
                                                    .font(f_r(10.5))
                                                    .color(TEXT_FAINT),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if pill_switch(ui, &mut on) {
                                            if on {
                                                self.uwp_sel.insert(app.full_name.clone());
                                            } else {
                                                self.uwp_sel.remove(&app.full_name);
                                            }
                                        }
                                    },
                                );
                            });
                        });
                };

                if cols_count == 1 {
                    render_uwp_card(ui, chunk[0]);
                } else {
                    ui.columns(cols_count, |cols| {
                        for (ci, app) in chunk.iter().enumerate() {
                            render_uwp_card(&mut cols[ci], app);
                        }
                    });
                }
                ui.add_space(5.0);
            }
        });
    }
}
