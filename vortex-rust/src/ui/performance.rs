// pestana laboratorio manual: replica 1:1 de tab-cooling en vortex-hub/index.html
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::time::Instant;
use crate::backend::hardware::interpolate_fan_curve;
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, accent_bg, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET, BORDER_HI,
    BORDER_LINE, OK_GREEN, SURFACE_2, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, Tone, WARN_AMBER,
};
use crate::widgets::{
    device_icon_box, pill_badge, pill_choice_btn, primary_btn, secondary_btn, vortex_slider_i32,
    DeviceGlyph,
};

const TEMPS: [i32; 8] = [40, 50, 60, 68, 75, 82, 88, 95];

#[derive(PartialEq, Clone, Copy)]
pub enum ManualSub {
    Cpu,
    Gpu,
    Sys,
}

pub struct PerformanceView {
    pub preset_idx: usize,
    pub sub: ManualSub,
    pub curve: [i32; 8],
    pub undo_stack: Vec<[i32; 8]>,
    pub drag_idx: Option<usize>,
    pub spl: i32,
    pub sppt: i32,
    pub fppt: i32,
    pub gpu_base_offset: i32,
    pub gpu_mem_offset: i32,
    pub gpu_boost_w: i32,
    pub gpu_temp_target: i32,
    pub gpu_tgp: i32,
    pub auto_turbo_safety: bool,
    pub cooldown_end: Option<Instant>,
}

impl Default for PerformanceView {
    fn default() -> Self {
        Self {
            preset_idx: 0,
            sub: ManualSub::Cpu,
            curve: [12, 18, 26, 34, 45, 58, 74, 90],
            undo_stack: Vec::new(),
            drag_idx: None,
            spl: 35,
            sppt: 45,
            fppt: 60,
            gpu_base_offset: 50,
            gpu_mem_offset: 100,
            gpu_boost_w: 25,
            gpu_temp_target: 87,
            gpu_tgp: 115,
            auto_turbo_safety: true,
            cooldown_end: None,
        }
    }
}

impl PerformanceView {
    pub fn tick_cooldown(&mut self, backend: &VortexBackend) {
        if let Some(end) = self.cooldown_end
            && Instant::now() >= end
        {
            self.cooldown_end = None;
            backend.set_fan_mode("auto");
            backend.set_msg("Temporizador Auto-Cooldown finalizado: ventiladores en automático.");
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.last() != Some(&self.curve) {
            self.undo_stack.push(self.curve);
            if self.undo_stack.len() > 16 {
                self.undo_stack.remove(0);
            }
        }
    }

    fn load_preset(&mut self, idx: usize) {
        self.push_undo();
        self.preset_idx = idx;
        match idx {
            0 => {
                self.spl = 35;
                self.sppt = 45;
                self.fppt = 60;
                self.gpu_base_offset = 50;
                self.gpu_mem_offset = 100;
                self.gpu_boost_w = 20;
                self.gpu_temp_target = 85;
                self.gpu_tgp = 105;
                self.curve = [12, 18, 26, 34, 45, 58, 74, 90];
            }
            1 => {
                self.spl = 55;
                self.sppt = 70;
                self.fppt = 95;
                self.gpu_base_offset = 120;
                self.gpu_mem_offset = 200;
                self.gpu_boost_w = 25;
                self.gpu_temp_target = 87;
                self.gpu_tgp = 115;
                self.curve = [30, 42, 55, 68, 78, 88, 96, 100];
            }
            _ => {
                self.spl = 25;
                self.sppt = 32;
                self.fppt = 40;
                self.gpu_base_offset = 0;
                self.gpu_mem_offset = 0;
                self.gpu_boost_w = 10;
                self.gpu_temp_target = 80;
                self.gpu_tgp = 70;
                self.curve = [0, 10, 18, 24, 32, 42, 55, 68];
            }
        }
    }

    // devuelve true si el usuario pulso "‹ Volver a Inicio"
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) -> bool {
        let mut go_back = false;
        let ac = accent();

        // 1. barra superior .ac-me-topbar: ‹ Volver a Inicio + selector de perfil
        ui.horizontal(|ui| {
            if secondary_btn(ui, "‹ Volver a Inicio") {
                go_back = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let names = [
                    "Perfil 1 · Equilibrado",
                    "Perfil 2 · Máximo rendimiento",
                    "Perfil 3 · Silencioso",
                ];
                egui::ComboBox::from_id_salt("manual_profile_select")
                    .selected_text(
                        RichText::new(names[self.preset_idx])
                            .font(f_sb(12.5))
                            .color(TEXT_MAIN),
                    )
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for (i, nm) in names.iter().enumerate() {
                            if ui.selectable_label(self.preset_idx == i, *nm).clicked() {
                                self.load_preset(i);
                            }
                        }
                    });
            });
        });

        ui.add_space(10.0);

        // 2. banner informativo .ac-me-info-banner
        card().pad(13).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(
                        "Elige un perfil rápido o ajusta cada valor con los controles y pulsa Aplicar. Nada cambia en el equipo hasta que lo hagas.",
                    )
                    .font(f_r(12.5))
                    .color(TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pwr_lbl = if st.hw.on_ac.unwrap_or(true) {
                        "Corriente CA"
                    } else {
                        "Batería"
                    };
                    pill_badge(ui, pwr_lbl, ac);
                });
            });
        });

        ui.add_space(10.0);

        // 3. tarjetas de acceso rapido a presets .ac-me-quick-presets
        let presets = [
            (
                "Equilibrado",
                "Recomendado",
                DeviceGlyph::Scale,
                ac,
                "CPU 35 W · ventiladores en curva silenciosa. Para el uso diario.",
            ),
            (
                "Máximo rendimiento",
                "Para juegos",
                DeviceGlyph::Target,
                WARN_AMBER,
                "CPU 55 W · GPU +120 MHz · ventiladores más rápidos. Más FPS y más ruido.",
            ),
            (
                "Silencioso",
                "Menos ruido",
                DeviceGlyph::Waves,
                OK_GREEN,
                "CPU 25 W · frecuencias eficientes. Ideal para estudiar o ver series.",
            ),
        ];
        ui.columns(3, |cols| {
            for (i, (title, badge, glyph, bcol, desc)) in presets.iter().enumerate() {
                let active = self.preset_idx == i;
                let desired = Vec2::new(cols[i].available_width(), 88.0);
                let (rect, resp) = cols[i].allocate_exact_size(desired, Sense::click());
                if resp.hovered() {
                    cols[i].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let p = cols[i].painter();
                p.rect_filled(
                    rect,
                    CornerRadius::same(14),
                    if active {
                        accent_bg()
                    } else if resp.hovered() {
                        SURFACE_2
                    } else {
                        BG_INSET
                    },
                );
                p.rect_stroke(
                    rect,
                    CornerRadius::same(14),
                    Stroke::new(
                        if active { 1.6_f32 } else { 1.0_f32 },
                        if active {
                            ac
                        } else if resp.hovered() {
                            BORDER_HI
                        } else {
                            BORDER_LINE
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                let mut cui = cols[i].new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(Vec2::new(14.0, 11.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                cui.horizontal(|ui| {
                    device_icon_box(ui, *glyph, *bcol);
                    ui.add_space(4.0);
                    ui.label(RichText::new(*title).font(f_b(13.5)).color(TEXT_MAIN));
                    pill_badge(ui, badge, *bcol);
                });
                cui.add_space(4.0);
                cui.label(RichText::new(*desc).font(f_r(11.5)).color(TEXT_DIM));

                if resp.clicked() {
                    self.load_preset(i);
                }
            }
        });

        ui.add_space(10.0);

        // 4. selector de sub pestanas [ CPU ] | [ GPU ] | [ SYS ]
        ui.horizontal(|ui| {
            if pill_choice_btn(ui, "CPU", self.sub == ManualSub::Cpu, 82.0) {
                self.sub = ManualSub::Cpu;
            }
            if pill_choice_btn(ui, "GPU", self.sub == ManualSub::Gpu, 82.0) {
                self.sub = ManualSub::Gpu;
            }
            if pill_choice_btn(ui, "SYS", self.sub == ManualSub::Sys, 82.0) {
                self.sub = ManualSub::Sys;
            }
        });

        ui.add_space(10.0);

        // 5. cuerpo principal dividido: sliders (izquierda) + curva 8 nodos (derecha)
        let avail = ui.available_width();
        let gap = 14.0;
        let left_w = ((avail - gap) * 0.46).max(330.0);
        let right_w = (avail - gap - left_w).max(340.0);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    card().tone(Tone::Navy).min_height(332.0).show(ui, |ui| match self.sub {
                        ManualSub::Cpu => {
                            slider_block(
                                ui,
                                "SPL (Potencia Continua Sostenida)",
                                &format!("{} W", self.spl),
                                &mut self.spl,
                                15..=65,
                                "Controla la temperatura prolongada en juegos pesados (Recomendado: 35W – 45W).",
                                ac,
                            );
                            ui.add_space(8.0);
                            slider_block(
                                ui,
                                "SPPT (Ráfaga Intermedia)",
                                &format!("{} W", self.sppt),
                                &mut self.sppt,
                                20..=80,
                                "Potencia disponible durante transiciones o pantallas de carga rápida (Recomendado: 45W – 60W).",
                                ac,
                            );
                            ui.add_space(8.0);
                            slider_block(
                                ui,
                                "FPPT (Pico Máximo Instantáneo)",
                                &format!("{} W", self.fppt),
                                &mut self.fppt,
                                25..=100,
                                "Impulso ultra-rápido para evitar micro-tirones o caídas de framerate instantáneas.",
                                ac,
                            );
                        }
                        ManualSub::Gpu => {
                            slider_block(
                                ui,
                                "Base Clock Offset (Overclock Núcleo)",
                                &format!("+{} MHz", self.gpu_base_offset),
                                &mut self.gpu_base_offset,
                                0..=200,
                                "Eleva los FPS en juegos 3D. Rango seguro: +50 a +120 MHz.",
                                ac,
                            );
                            ui.add_space(7.0);
                            slider_block(
                                ui,
                                "Memory Clock Offset (Velocidad VRAM)",
                                &format!("+{} MHz", self.gpu_mem_offset),
                                &mut self.gpu_mem_offset,
                                0..=300,
                                "Aumenta el ancho de banda para texturas de alta resolución.",
                                ac,
                            );
                            ui.add_space(7.0);
                            slider_block(
                                ui,
                                "Dynamic Boost (Potencia Inteligente)",
                                &format!("{} W", self.gpu_boost_w),
                                &mut self.gpu_boost_w,
                                5..=25,
                                "Asigna hasta 25W extras a la tarjeta gráfica durante escenas complejas.",
                                ac,
                            );
                            ui.add_space(7.0);
                            slider_block(
                                ui,
                                "Thermal Target (Límite Térmico GPU)",
                                &format!("{} °C", self.gpu_temp_target),
                                &mut self.gpu_temp_target,
                                75..=87,
                                "Temperatura máxima de la GPU (Recomendado estándar: 87 °C).",
                                ac,
                            );
                            ui.add_space(7.0);
                            inset_box().show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("TGP (Total Graphics Power)")
                                            .font(f_sb(12.5))
                                            .color(TEXT_MAIN),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{} W", self.gpu_tgp))
                                                    .font(f_mb(12.5))
                                                    .color(ac),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                ui.columns(5, |tcols| {
                                    for (idx, tw) in [55, 70, 80, 105, 115].into_iter().enumerate() {
                                        let act = (self.gpu_tgp - tw).abs() <= 5;
                                        tcols[idx].vertical_centered(|ui| {
                                            if ui
                                                .selectable_label(
                                                    act,
                                                    RichText::new(format!("{tw}W")).font(f_sb(10.5)),
                                                )
                                                .clicked()
                                            {
                                                self.gpu_tgp = tw;
                                            }
                                        });
                                    }
                                });
                                vortex_slider_i32(ui, &mut self.gpu_tgp, 55..=140, ac);
                                ui.label(
                                    RichText::new(
                                        "Límite de vataje total entregado al módulo gráfico (nvidia-smi / VBIOS).",
                                    )
                                    .font(f_r(11.0))
                                    .color(TEXT_DIM),
                                );
                            });
                        }
                        ManualSub::Sys => {
                            inset_box().show(ui, |ui| {
                                ui.label(
                                    RichText::new("Control de ventiladores")
                                        .font(f_sb(11.0))
                                        .color(ac),
                                );
                                ui.label(
                                    RichText::new("Curva Automática / Manual")
                                        .font(f_b(14.0))
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new(
                                        "Control directo de ventiladores, temporizador de enfriamiento rápido y protección térmica.",
                                    )
                                    .font(f_r(11.5))
                                    .color(TEXT_DIM),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if primary_btn(ui, "Ventiladores al 100%") {
                                        backend.set_fan_mode("max");
                                    }
                                    if secondary_btn(ui, "Volver a automático") {
                                        self.cooldown_end = None;
                                        backend.set_fan_mode("auto");
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            // auto-cooldown timer (5 / 15 / 30 min / cancelar) igual a index.html line 973
                            inset_box().show(ui, |ui| {
                                ui.label(
                                    RichText::new("Temporizador de Enfriamiento Rápido (Auto-Cooldown)")
                                        .font(f_b(13.0))
                                        .color(TEXT_MAIN),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    for mins in [5u64, 15, 30] {
                                        if secondary_btn(ui, &format!("{mins} Min")) {
                                            self.cooldown_end = Some(
                                                Instant::now()
                                                    + std::time::Duration::from_secs(mins * 60),
                                            );
                                            backend.set_fan_mode("max");
                                            backend.set_msg(format!(
                                                "Auto-Cooldown activado por {mins} minutos (ventiladores al 100%)."
                                            ));
                                        }
                                    }
                                    if crate::widgets::danger_btn(ui, "Cancelar") {
                                        self.cooldown_end = None;
                                        backend.set_fan_mode("auto");
                                    }
                                });
                                ui.add_space(4.0);
                                let t_lbl = if let Some(end) = self.cooldown_end {
                                    let rem = end.saturating_duration_since(Instant::now()).as_secs();
                                    format!(
                                        "Enfriamiento activo: {:02}:{:02} restantes.",
                                        rem / 60,
                                        rem % 60
                                    )
                                } else {
                                    String::from("Temporizador inactivo.")
                                };
                                ui.label(RichText::new(t_lbl).font(f_r(11.5)).color(TEXT_DIM));
                            });

                            ui.add_space(8.0);

                            // proteccion termica igual a index.html line 985
                            inset_box().show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new("Protección térmica")
                                                .font(f_b(13.0))
                                                .color(TEXT_MAIN),
                                        );
                                        ui.label(
                                            RichText::new(
                                                "Si la CPU llega a 90 °C o la GPU a 85 °C, sube ventiladores al 100% hasta bajar de 75 °C.",
                                            )
                                            .font(f_r(11.0))
                                            .color(TEXT_DIM),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let lbl = if self.auto_turbo_safety {
                                                "Protección: activa"
                                            } else {
                                                "Desactivada"
                                            };
                                            if pill_choice_btn(
                                                ui,
                                                lbl,
                                                self.auto_turbo_safety,
                                                132.0,
                                            ) {
                                                self.auto_turbo_safety = !self.auto_turbo_safety;
                                            }
                                        },
                                    );
                                });
                            });
                        }
                    });
                },
            );

            ui.add_space(gap);

            // columna derecha: curva interactiva de 8 nodos (.ac-me-right-pane)
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    card().tone(Tone::Navy).min_height(332.0).show(ui, |ui| {
                        let cur_t = st.hw.cpu_temp.unwrap_or(52.0);
                        let target_fan = interpolate_fan_curve(cur_t, &self.curve);

                        ui.horizontal_wrapped(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(if self.sub == ManualSub::Gpu {
                                        "Fan (GPU)"
                                    } else {
                                        "Fan (CPU)"
                                    })
                                    .font(f_b(16.0))
                                    .color(TEXT_MAIN),
                                );
                                ui.horizontal(|ui| {
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.5, OK_GREEN);
                                    ui.label(
                                        RichText::new(format!(
                                            "Temperatura: {cur_t:.0} °C → ventilador al {target_fan}%"
                                        ))
                                        .font(f_r(11.5))
                                        .color(TEXT_DIM),
                                    );
                                });
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if secondary_btn(ui, "Deshacer")
                                    && let Some(prev) = self.undo_stack.pop()
                                {
                                    self.curve = prev;
                                }
                                for (name, preset) in [
                                    ("Máxima", [30, 42, 55, 68, 78, 88, 96, 100]),
                                    ("Equilibrada", [12, 18, 26, 34, 45, 58, 74, 90]),
                                    ("Silenciosa", [0, 10, 18, 24, 32, 42, 55, 68]),
                                ] {
                                    if secondary_btn(ui, name) {
                                        self.push_undo();
                                        self.curve = preset;
                                    }
                                }
                            });
                        });

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Velocidad del Ventilador (%) vs Temperatura (°C) — Arrastra cualquier nodo para ajustar",
                            )
                            .font(f_r(11.0))
                            .color(TEXT_FAINT),
                        );
                        ui.add_space(6.0);
                        self.draw_curve(ui, cur_t);
                    });
                },
            );
        });

        ui.add_space(12.0);

        // 6. barra inferior de acciones (.ac-me-bottom-bar: Restablecer | Guardar | Aplicar)
        card().pad(12).show(ui, |ui| {
            ui.horizontal(|ui| {
                if secondary_btn(ui, "Restablecer valores predeterminados") {
                    self.load_preset(0);
                    backend.set_msg("Valores del Modo Manual restablecidos.");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_btn(ui, "Aplicar") {
                        backend.apply_manual(self.spl, self.fppt, self.gpu_tgp, self.curve);
                    }
                    if secondary_btn(ui, "Guardar") {
                        if let Ok(mut g) = backend.state.lock() {
                            g.manual_curve = self.curve;
                            g.status_msg =
                                "Curva y límites del Modo Manual guardados.".into();
                        }
                    }
                });
            });
        });

        go_back
    }

    fn draw_curve(&mut self, ui: &mut egui::Ui, live_temp: f32) {
        let desired = Vec2::new(ui.available_width(), 248.0);
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        let p = ui.painter_at(rect);
        let ac = accent();

        p.rect_filled(rect, 12.0, BG_INSET);
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0_f32, BORDER_LINE),
            egui::StrokeKind::Inside,
        );

        let pad_l = 44.0;
        let pad_r = 20.0;
        let pad_t = 18.0;
        let pad_b = 28.0;
        let w = (rect.width() - pad_l - pad_r).max(80.0);
        let h = (rect.height() - pad_t - pad_b).max(80.0);
        let x0 = rect.left() + pad_l;
        let y0 = rect.top() + pad_t;

        for pct in [0, 20, 40, 60, 80, 100] {
            let yy = y0 + (1.0 - pct as f32 / 100.0) * h;
            p.line_segment(
                [Pos2::new(x0, yy), Pos2::new(x0 + w, yy)],
                Stroke::new(1.0_f32, BORDER_LINE),
            );
            p.text(
                Pos2::new(rect.left() + 8.0, yy),
                egui::Align2::LEFT_CENTER,
                format!("{pct}%"),
                FontId::monospace(10.5),
                TEXT_FAINT,
            );
        }

        let mut coords = Vec::with_capacity(8);
        for (i, temp) in TEMPS.iter().enumerate() {
            let xx = x0 + (i as f32 / 7.0) * w;
            p.line_segment(
                [Pos2::new(xx, y0), Pos2::new(xx, y0 + h)],
                Stroke::new(1.0_f32, BORDER_LINE),
            );
            p.text(
                Pos2::new(xx, y0 + h + 14.0),
                egui::Align2::CENTER_CENTER,
                format!("{temp}°C"),
                FontId::monospace(10.5),
                TEXT_FAINT,
            );
            let yy = y0 + (1.0 - self.curve[i] as f32 / 100.0) * h;
            coords.push(Pos2::new(xx, yy));
        }

        // linea vertical sutil de temperatura actual en vivo
        let live_frac = ((live_temp - 40.0) / 55.0).clamp(0.0, 1.0);
        let live_x = x0 + live_frac * w;
        p.line_segment(
            [Pos2::new(live_x, y0), Pos2::new(live_x, y0 + h)],
            Stroke::new(
                1.2_f32,
                Color32::from_rgba_unmultiplied(16, 185, 129, 95),
            ),
        );

        if (resp.drag_started() || resp.clicked())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let mut best = None;
            let mut best_d = 24.0;
            for (i, c) in coords.iter().enumerate() {
                let d = pos.distance(*c);
                if d < best_d {
                    best_d = d;
                    best = Some(i);
                }
            }
            if best.is_some() {
                self.push_undo();
            }
            self.drag_idx = best;
        }
        if resp.dragged()
            && let (Some(idx), Some(pos)) = (self.drag_idx, resp.interact_pointer_pos())
        {
            let pct = ((1.0 - (pos.y - y0) / h) * 100.0).round() as i32;
            self.curve[idx] = pct.clamp(0, 100);
            coords[idx].y = y0 + (1.0 - self.curve[idx] as f32 / 100.0) * h;
        }
        if resp.drag_stopped() {
            self.drag_idx = None;
        }

        // relleno suave bajo la curva
        let fill_col = blend_dark(BG_INSET, ac, 0.20);
        for pair in coords.windows(2) {
            p.add(egui::Shape::convex_polygon(
                vec![
                    pair[0],
                    pair[1],
                    Pos2::new(pair[1].x, y0 + h),
                    Pos2::new(pair[0].x, y0 + h),
                ],
                fill_col,
                Stroke::NONE,
            ));
        }

        p.add(egui::Shape::line(coords.clone(), Stroke::new(2.4_f32, ac)));
        for (i, &c) in coords.iter().enumerate() {
            let active = self.drag_idx == Some(i);
            let sz = if active { 12.0 } else { 9.5 };
            let nrect = Rect::from_center_size(c, Vec2::splat(sz));
            p.rect_filled(nrect, 3.0, if active { ac } else { Color32::from_rgb(6, 11, 20) });
            p.rect_stroke(
                nrect,
                3.0,
                Stroke::new(2.0_f32, if active { Color32::WHITE } else { ac }),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn slider_block(
    ui: &mut egui::Ui,
    label: &str,
    val_txt: &str,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    desc: &str,
    ac: Color32,
) {
    inset_box().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).font(f_sb(12.5)).color(TEXT_MAIN));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(val_txt).font(f_mb(12.5)).color(ac));
            });
        });
        vortex_slider_i32(ui, val, range, ac);
        ui.label(RichText::new(desc).font(f_r(11.0)).color(TEXT_DIM));
    });
}
