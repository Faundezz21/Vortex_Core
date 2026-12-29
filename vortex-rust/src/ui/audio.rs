// pestana audio y eq: fiel a tab-audio de index.html (nombre real del dispositivo, mezclador por app, 5 presets con iconos y 10 faders con sub-etiquetas acusticas)
use eframe::egui::{self, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use crate::backend::audio_startup::{
    eq_preset_gains, open_windows_sound_settings, send_media_action,
};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, accent_bg, card, f_b, f_r, f_sb, inset_box, BG_INSET, BORDER_LINE, OK_GREEN, TEXT_DIM,
    TEXT_FAINT, TEXT_MAIN, Tone, WARN_AMBER,
};
use crate::widgets::{
    card_label, icon_box, paint_device_glyph, pill_badge, pill_switch, primary_btn, secondary_btn,
    vortex_eq_fader, vortex_slider_i32, DeviceGlyph, NavIcon,
};

const BAND_LABELS: [(&str, &str); 10] = [
    ("31 Hz", "Sub-Bass"),
    ("63 Hz", "Bajos"),
    ("125 Hz", "Graves"),
    ("250 Hz", "Cuerpo"),
    ("500 Hz", "Voz Baja"),
    ("1 kHz", "Presencia"),
    ("2 kHz", "Pasos"),
    ("4 kHz", "Detalle"),
    ("8 kHz", "Claridad"),
    ("16 kHz", "Aire"),
];

const EQ_PRESETS: [(&str, &str, DeviceGlyph); 5] = [
    ("FPS (Pasos)", "Realce 2–8 kHz", DeviceGlyph::Target),
    ("Bass Boost", "Graves +7.5 dB", DeviceGlyph::Waves),
    ("Música Hi-Fi", "Curva Harman", DeviceGlyph::Music),
    ("Cine", "Voces claras", DeviceGlyph::Film),
    ("Plano (0 dB)", "Sin alterar", DeviceGlyph::Scale),
];

pub struct AudioView {
    pub bands: [f32; 10],
    pub preamp_db: i32,
    pub bass_boost: bool,
    pub voice_clarity: bool,
    pub loudness_eq: bool,
}

impl Default for AudioView {
    fn default() -> Self {
        Self {
            bands: [0.0; 10],
            preamp_db: 0,
            bass_boost: true,
            voice_clarity: true,
            loudness_eq: false,
        }
    }
}

impl AudioView {
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        let ac = accent();

        // 1. salida activa + volumen general + mezclador por aplicacion
        card().tone(Tone::Hero).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    card_label(ui, "SALIDA DE AUDIO ACTIVA");
                    let dev_title = if st.audio_device_name.is_empty() {
                        "Altavoces / Auriculares predeterminados"
                    } else {
                        &st.audio_device_name
                    };
                    ui.label(RichText::new(dev_title).font(f_b(20.0)).color(TEXT_MAIN));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_btn(ui, "Sonido de Windows") {
                        open_windows_sound_settings();
                    }
                    if st.apo_ready {
                        pill_badge(ui, "EQUALIZER APO ACTIVO", OK_GREEN);
                    } else {
                        pill_badge(ui, "APO NO INSTALADO", WARN_AMBER);
                    }
                });
            });

            if st.audio_devices.len() > 1 {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Cambiar salida:")
                            .font(f_sb(11.5))
                            .color(TEXT_DIM),
                    );
                    for dev in &st.audio_devices {
                        let fill = if dev.is_default { accent_bg() } else { BG_INSET };
                        let stroke = Stroke::new(
                            if dev.is_default { 1.4_f32 } else { 1.0_f32 },
                            if dev.is_default { ac } else { BORDER_LINE },
                        );
                        let lbl = if dev.is_default {
                            format!("● {}", dev.name)
                        } else {
                            dev.name.clone()
                        };
                        let btn = egui::Button::new(
                            RichText::new(lbl)
                                .font(f_sb(11.5))
                                .color(if dev.is_default { TEXT_MAIN } else { TEXT_DIM }),
                        )
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(9));
                        let resp = ui.add(btn);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() && !dev.is_default {
                            backend.set_default_audio_output(dev.id.clone());
                        }
                    }
                });
            }

            ui.add_space(12.0);
            inset_box().show(ui, |ui| {
                ui.horizontal(|ui| {
                    icon_box(ui, NavIcon::Audio, ac);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Volumen General").font(f_b(13.5)).color(TEXT_MAIN));
                        ui.label(
                            RichText::new("Control directo Core Audio WASAPI")
                                .font(f_r(11.0))
                                .color(TEXT_DIM),
                        );
                    });
                    ui.add_space(14.0);

                    let slider_w = (ui.available_width() - 150.0).max(120.0);
                    let mut mv = st.master_vol;
                    ui.allocate_ui_with_layout(
                        Vec2::new(slider_w, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let (changed, _) = vortex_slider_i32(ui, &mut mv, 0..=100, ac);
                            if changed {
                                backend.set_master_vol(mv, None);
                            }
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut muted = st.master_muted;
                        if pill_switch(ui, &mut muted) {
                            backend.set_master_vol(st.master_vol, Some(muted));
                        }
                        let vol_lbl = if st.master_muted {
                            String::from("MUTE")
                        } else {
                            format!("{}%", st.master_vol)
                        };
                        ui.label(
                            RichText::new(vol_lbl)
                                .monospace()
                                .size(13.0)
                                .color(if st.master_muted { WARN_AMBER } else { ac }),
                        );
                    });
                });
            });

            if !st.audio_apps.is_empty() {
                ui.add_space(10.0);
                card_label(ui, "MEZCLADOR POR APLICACIÓN EN VIVO");
                ui.add_space(4.0);
                for app in &st.audio_apps {
                    inset_box().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(180.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(&app.name).font(f_b(12.5)).color(TEXT_MAIN),
                                    );
                                },
                            );
                            let sw = (ui.available_width() - 140.0).max(110.0);
                            let mut av = app.volume_pct;
                            ui.allocate_ui_with_layout(
                                Vec2::new(sw, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let (ch, _) = vortex_slider_i32(ui, &mut av, 0..=100, ac);
                                    if ch {
                                        backend.set_app_vol(app.pid, av, None);
                                    }
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let mut m = app.muted;
                                    if pill_switch(ui, &mut m) {
                                        backend.set_app_vol(app.pid, app.volume_pct, Some(m));
                                    }
                                    ui.label(
                                        RichText::new(if app.muted {
                                            String::from("MUTE")
                                        } else {
                                            format!("{}%", app.volume_pct)
                                        })
                                        .monospace()
                                        .size(12.0)
                                        .color(if app.muted { WARN_AMBER } else { TEXT_DIM }),
                                    );
                                },
                            );
                        });
                    });
                    ui.add_space(5.0);
                }
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Transporte multimedia:")
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                );
                if secondary_btn(ui, "⏮ Anterior") {
                    send_media_action("prev");
                }
                if primary_btn(ui, "⏯ Play / Pausa") {
                    send_media_action("play");
                }
                if secondary_btn(ui, "⏭ Siguiente") {
                    send_media_action("next");
                }
            });
        });

        ui.add_space(14.0);

        // 2. consola de ecualizador de 10 bandas con iconos en los 5 presets y sub-etiquetas acusticas
        card().tone(Tone::Navy).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Ecualizador de 10 Bandas")
                            .font(f_b(17.0))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Perfiles rápidos y ajuste de 31 Hz a 16 kHz (-12 dB a +12 dB · doble clic resetea banda)",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut eq_on = st.eq_enabled;
                    if pill_switch(ui, &mut eq_on) {
                        backend.apply_eq_preset(
                            &st.active_eq_preset,
                            Some(self.bands),
                            self.preamp_db as f32,
                            eq_on,
                        );
                    }
                    pill_badge(
                        ui,
                        &format!("Preset Activo: {}", st.active_eq_preset),
                        if st.eq_enabled { ac } else { TEXT_DIM },
                    );
                });
            });

            ui.add_space(12.0);

            // 5 tarjetas de presets con sus iconos vectoriales
            ui.columns(5, |cols| {
                for (i, (pname, psub, glyph)) in EQ_PRESETS.iter().enumerate() {
                    let active = st.active_eq_preset == *pname;
                    let desired = Vec2::new(cols[i].available_width(), 64.0);
                    let (rect, resp) = cols[i].allocate_exact_size(desired, Sense::click());
                    if resp.hovered() {
                        cols[i].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let p = cols[i].painter();
                    p.rect_filled(
                        rect,
                        CornerRadius::same(11),
                        if active { accent_bg() } else { BG_INSET },
                    );
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(11),
                        Stroke::new(
                            if active { 1.5_f32 } else { 1.0_f32 },
                            if active { ac } else { BORDER_LINE },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    paint_device_glyph(
                        p,
                        Pos2::new(rect.center().x, rect.top() + 16.0),
                        *glyph,
                        if active { ac } else { TEXT_DIM },
                    );
                    p.text(
                        Pos2::new(rect.center().x, rect.top() + 36.0),
                        egui::Align2::CENTER_CENTER,
                        *pname,
                        f_b(12.0),
                        TEXT_MAIN,
                    );
                    p.text(
                        Pos2::new(rect.center().x, rect.top() + 52.0),
                        egui::Align2::CENTER_CENTER,
                        *psub,
                        f_r(10.0),
                        if active { ac } else { TEXT_DIM },
                    );
                    if resp.clicked() {
                        self.bands = eq_preset_gains(pname);
                        backend.apply_eq_preset(pname, Some(self.bands), self.preamp_db as f32, true);
                    }
                }
            });

            ui.add_space(14.0);

            // 10 faders verticales con frecuencia + rol acustico (Sub-Bass..Aire)
            inset_box().show(ui, |ui| {
                ui.columns(10, |cols| {
                    for (i, (freq_lbl, role_lbl)) in BAND_LABELS.iter().enumerate() {
                        let is_fps_band = matches!(i, 6..=8);
                        cols[i].vertical_centered(|ui| {
                            ui.label(
                                RichText::new(format!("{:+.1} dB", self.bands[i]))
                                    .monospace()
                                    .size(10.5)
                                    .color(ac),
                            );
                            ui.add_space(4.0);
                            vortex_eq_fader(ui, &mut self.bands[i], 152.0, ac);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(*freq_lbl)
                                    .font(f_b(11.0))
                                    .color(if is_fps_band { TEXT_MAIN } else { TEXT_DIM }),
                            );
                            ui.label(
                                RichText::new(*role_lbl)
                                    .font(f_r(9.5))
                                    .color(if is_fps_band { ac } else { TEXT_FAINT }),
                            );
                        });
                    }
                });
            });

            ui.add_space(10.0);
            // controles adicionales de mejora acustica (.audio-enhancements-row de index.html line 1664)
            ui.columns(3, |ecols| {
                inset_box().show(&mut ecols[0], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Refuerzo de graves").font(f_sb(12.0)).color(TEXT_MAIN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let lbl = if self.bass_boost { "Activo (+4 dB)" } else { "Desactivado" };
                            if crate::widgets::pill_choice_btn(ui, lbl, self.bass_boost, 0.0) {
                                self.bass_boost = !self.bass_boost;
                                let delta = if self.bass_boost { 4.0 } else { -4.0 };
                                self.bands[0] = (self.bands[0] + delta).clamp(-12.0, 12.0);
                                self.bands[1] = (self.bands[1] + delta * 0.75).clamp(-12.0, 12.0);
                                backend.apply_eq_preset("Personalizado", Some(self.bands), self.preamp_db as f32, true);
                            }
                        });
                    });
                });
                inset_box().show(&mut ecols[1], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Claridad de voces").font(f_sb(12.0)).color(TEXT_MAIN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let lbl = if self.voice_clarity { "Activo" } else { "Desactivado" };
                            if crate::widgets::pill_choice_btn(ui, lbl, self.voice_clarity, 0.0) {
                                self.voice_clarity = !self.voice_clarity;
                                let delta = if self.voice_clarity { 3.0 } else { -3.0 };
                                self.bands[5] = (self.bands[5] + delta).clamp(-12.0, 12.0);
                                self.bands[6] = (self.bands[6] + delta).clamp(-12.0, 12.0);
                                backend.apply_eq_preset("Personalizado", Some(self.bands), self.preamp_db as f32, true);
                            }
                        });
                    });
                });
                inset_box().show(&mut ecols[2], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Volumen uniforme").font(f_sb(12.0)).color(TEXT_MAIN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let lbl = if self.loudness_eq { "Activo" } else { "Desactivado" };
                            if crate::widgets::pill_choice_btn(ui, lbl, self.loudness_eq, 0.0) {
                                self.loudness_eq = !self.loudness_eq;
                                self.preamp_db = if self.loudness_eq { 2 } else { 0 };
                                backend.apply_eq_preset("Personalizado", Some(self.bands), self.preamp_db as f32, true);
                            }
                        });
                    });
                });
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Preamplificador:")
                        .font(f_b(12.5))
                        .color(TEXT_MAIN),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(210.0, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        vortex_slider_i32(ui, &mut self.preamp_db, -10..=6, ac);
                    },
                );
                ui.label(
                    RichText::new(format!("{:+} dB", self.preamp_db))
                        .monospace()
                        .color(ac),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_btn(ui, "Aplicar curva EQ") {
                        backend.apply_eq_preset(
                            "Personalizado",
                            Some(self.bands),
                            self.preamp_db as f32,
                            true,
                        );
                    }
                    if secondary_btn(ui, "Resetear 0 dB") {
                        self.bands = [0.0; 10];
                        self.preamp_db = 0;
                        backend.apply_eq_preset("Plano (0 dB)", Some(self.bands), 0.0, true);
                    }
                });
            });
        });
    }
}
