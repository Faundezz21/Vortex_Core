// pestana juego (game control center) + modal de pantalla completa #gamepad-studio-modal (ps5 / xbox console ui fiel a index.html y style.css)
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Margin, Painter, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
use crate::backend::dualsense::{DualSenseConfig, DualSenseLiveInput};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, card, draw_vortex_logo, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET,
    BORDER_HI, BORDER_LINE, OK_GREEN, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, Tone,
};
use crate::ui::huds::hud_theme_palette;
use crate::widgets::{
    device_icon_box, pill_badge, pill_choice_btn, pill_switch, primary_btn, ps5_switch_with_label,
    secondary_btn, slim_bar, vortex_slider_i32, vortex_slider_styled, DeviceGlyph,
};

const SWATCHES: [(&str, [u8; 3]); 9] = [
    ("Azul", [59, 130, 246]),
    ("Cian", [34, 211, 238]),
    ("Morado", [168, 85, 247]),
    ("Rosa", [236, 72, 153]),
    ("Rojo", [239, 68, 68]),
    ("Naranja", [249, 115, 22]),
    ("Amarillo", [234, 179, 8]),
    ("Verde", [34, 197, 94]),
    ("Blanco", [242, 240, 250]),
];

const CORNER_OPTS: [(&str, &str); 6] = [
    ("tl", "↖"),
    ("tc", "↑"),
    ("tr", "↗"),
    ("bl", "↙"),
    ("bc", "↓"),
    ("br", "↘"),
];

const HUD_THEMES: [(&str, &str, Color32); 8] = [
    ("auto", "Según el juego", Color32::from_rgb(56, 189, 248)),
    ("ps5", "PlayStation 5", Color32::from_rgb(96, 165, 250)),
    ("vortex", "Vortex", Color32::from_rgb(0, 229, 255)),
    ("tactico", "Táctico", Color32::from_rgb(242, 169, 0)),
    ("arena", "Arena", Color32::from_rgb(46, 139, 255)),
    ("ops", "Operaciones", Color32::from_rgb(224, 163, 63)),
    ("pixel", "Pixel", Color32::from_rgb(85, 255, 85)),
    ("competitivo", "Competitivo", Color32::from_rgb(255, 70, 85)),
];

#[derive(PartialEq, Clone, Copy)]
pub enum StudioTab {
    Battery,
    Sticks,
    Triggers,
    Lighting,
}

pub struct GamepadView {
    pub modal_open: bool,
    pub studio_tab: StudioTab,
    pub ds_tex: Option<TextureHandle>,
    pub xb_tex: Option<TextureHandle>,
    pub tried_load: bool,
    pub local_cfg: DualSenseConfig,
    pub synced: bool,
}

impl Default for GamepadView {
    fn default() -> Self {
        Self {
            modal_open: false,
            studio_tab: StudioTab::Battery,
            ds_tex: None,
            xb_tex: None,
            tried_load: false,
            local_cfg: DualSenseConfig::default(),
            synced: false,
        }
    }
}

impl GamepadView {
    fn ensure_textures(&mut self, ctx: &egui::Context) {
        if self.tried_load {
            return;
        }
        self.tried_load = true;
        let ds_bytes = include_bytes!("../../assets/dualsense.png");
        if let Ok(img) = image::load_from_memory(ds_bytes) {
            let rgba = img.to_rgba8();
            let sz = [rgba.width() as usize, rgba.height() as usize];
            let ci = ColorImage::from_rgba_unmultiplied(sz, rgba.as_raw());
            self.ds_tex = Some(ctx.load_texture("dualsense_studio", ci, TextureOptions::LINEAR));
        }
        let xb_bytes = include_bytes!("../../assets/xbox.png");
        if let Ok(img) = image::load_from_memory(xb_bytes) {
            let rgba = img.to_rgba8();
            let sz = [rgba.width() as usize, rgba.height() as usize];
            let ci = ColorImage::from_rgba_unmultiplied(sz, rgba.as_raw());
            self.xb_tex = Some(ctx.load_texture("xbox_studio", ci, TextureOptions::LINEAR));
        }
    }

    fn sync_from_state(&mut self, st: &EngineState) {
        if !self.synced {
            self.local_cfg = st.ds_cfg.clone();
            self.synced = true;
        }
    }

    // pestana tab-game: replica 1:1 de GAME CONTROL CENTER en index.html lines 1038-1242
    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        self.ensure_textures(ui.ctx());
        self.sync_from_state(st);
        let ac = accent();
        let gp = &st.gamepad;

        // 1. cabecera estilo ps5 control center (.ps5-hub-hero) con logo oficial Vortex
        card().tone(Tone::Hero).pad(18).show(ui, |ui| {
            let hero_avail = ui.available_width();
            ui.horizontal_wrapped(|ui| {
                draw_vortex_logo(ui, 42.0);
                ui.add_space(6.0);
                let head_w = (hero_avail - 255.0).max(210.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(head_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.horizontal(|ui| {
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.6, ac);
                            ui.label(
                                RichText::new("GAME CONTROL CENTER")
                                    .font(f_b(10.5))
                                    .color(ac),
                            );
                        });
                        ui.add_space(2.0);
                        ui.label(RichText::new("Hub de juego").font(f_b(22.0)).color(TEXT_MAIN));
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Telemetría en tiempo real, perfil visual del HUD, estudio DualSense/Xbox y aceleración automática.",
                                )
                                .font(f_r(12.5))
                                .color(TEXT_DIM),
                            )
                            .wrap(),
                        );
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_btn(ui, "Estudio de Mando →") {
                        self.modal_open = true;
                    }
                });
            });

            ui.add_space(10.0);
            // tarjeta rapida del mando ps5 / xbox con conexion bluetooth/usb y apertura del modal
            inset_box().show(ui, |ui| {
                let row_avail = ui.available_width();
                ui.horizontal_wrapped(|ui| {
                    device_icon_box(
                        ui,
                        DeviceGlyph::Gamepad,
                        if gp.dualsense_connected { OK_GREEN } else { ac },
                    );
                    ui.add_space(4.0);
                    let sub_w = (row_avail - 260.0).max(190.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(sub_w, 0.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            let t = if gp.dualsense_connected {
                                format!(
                                    "DualSense conectado vía {} · {}",
                                    gp.connection_type, gp.emulated_as
                                )
                            } else {
                                String::from("Mando inalámbrico DualSense / Xbox")
                            };
                            ui.label(RichText::new(t).font(f_b(13.0)).color(TEXT_MAIN));
                            let sub = if gp.dualsense_connected {
                                let bat = gp
                                    .battery_pct
                                    .map(|b| format!("Batería {b}% · "))
                                    .unwrap_or_default();
                                format!("{bat}Gatillos adaptativos, LEDs y sticks activos")
                            } else {
                                String::from(
                                    "Conecta por cable USB o Bluetooth para iluminación, gatillos DualSenseX y emulación XInput/DS4",
                                )
                            };
                            ui.add(
                                egui::Label::new(RichText::new(sub).font(f_r(11.5)).color(TEXT_DIM))
                                    .wrap(),
                            );
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_btn(ui, "Reconectar") {
                            backend.reconnect_dualsense();
                        }
                        if secondary_btn(ui, "Bluetooth") {
                            backend.pair_bluetooth_dualsense();
                        }
                        if !gp.vigem_installed
                            && !st.busy
                            && primary_btn(ui, "Instalar ViGEmBus")
                        {
                            backend.install_vigembus();
                        }
                    });
                });
            });
        });

        ui.add_space(12.0);

        // 2. overlay en juego (.ov-card .ps5-card, index.html lines 1052-1174)
        let mut gcfg = st.game_hud.clone();
        card().show(ui, |ui| {
            let ov_avail = ui.available_width();
            ui.horizontal(|ui| {
                let hdr_w = (ov_avail - 92.0).max(200.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(hdr_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.label(RichText::new("Overlay en juego").font(f_b(17.5)).color(TEXT_MAIN));
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Tus FPS y la temperatura del equipo en una esquina de la pantalla mientras juegas. Funciona en ventana o pantalla completa sin bordes.",
                                )
                                .font(f_r(12.0))
                                .color(TEXT_DIM),
                            )
                            .wrap(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ps5_switch_with_label(ui, &mut gcfg.enabled) {
                        backend.update_game_hud(gcfg.clone());
                    }
                });
            });

            ui.add_space(12.0);
            let avail = ui.available_width();
            let gap = 14.0;
            let ov_stacked = avail < 860.0;
            let left_w = if ov_stacked {
                avail
            } else {
                ((avail - gap) * 0.42).floor().max(280.0)
            };
            let right_w = if ov_stacked {
                avail
            } else {
                (avail - gap - left_w - 4.0).floor().max(320.0)
            };

            let render_ov_left = |ui: &mut egui::Ui, gcfg: &mut crate::backend::overlays::GameHudConfig| {
                // izquierda: monitor 16:9 interactivo (.ps5-monitor-frame)
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        inset_box().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("VISTA PREVIA EN VIVO")
                                        .font(f_b(10.5))
                                        .color(ac),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("16:9 · BORDERLESS")
                                                .font(f_mb(10.0))
                                                .color(TEXT_FAINT),
                                        );
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            let mw = ui.available_width();
                            let mh = (mw * 9.0 / 16.0).clamp(145.0, 215.0);
                            let (mrect, _) =
                                ui.allocate_exact_size(Vec2::new(mw, mh), Sense::hover());
                            let p = ui.painter_at(mrect);
                            p.rect_filled(mrect, 11.0, Color32::from_rgb(8, 12, 24));
                            p.rect_stroke(
                                mrect,
                                11.0,
                                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
                                egui::StrokeKind::Inside,
                            );

                            let (th_ac, _) =
                                hud_theme_palette(&gcfg.theme, &st.fps_snap.fg_exe, ac);
                            let alpha_u8 =
                                ((gcfg.opacity as f32 / 100.0) * 255.0).round().clamp(75.0, 255.0) as u8;
                            let hud_fill = Color32::from_rgba_unmultiplied(28, 33, 42, alpha_u8);
                            let hud_stroke = Color32::from_rgba_unmultiplied(64, 74, 92, alpha_u8);
                            let spots = [
                                ("tl", Pos2::new(mrect.left() + 8.0, mrect.top() + 8.0), egui::Align2::LEFT_TOP),
                                ("tc", Pos2::new(mrect.center().x, mrect.top() + 8.0), egui::Align2::CENTER_TOP),
                                ("tr", Pos2::new(mrect.right() - 8.0, mrect.top() + 8.0), egui::Align2::RIGHT_TOP),
                                ("bl", Pos2::new(mrect.left() + 8.0, mrect.bottom() - 8.0), egui::Align2::LEFT_BOTTOM),
                                ("bc", Pos2::new(mrect.center().x, mrect.bottom() - 8.0), egui::Align2::CENTER_BOTTOM),
                                ("br", Pos2::new(mrect.right() - 8.0, mrect.bottom() - 8.0), egui::Align2::RIGHT_BOTTOM),
                            ];
                            let rect_for_spot = |anchor: Pos2, align: egui::Align2, sz: Vec2| -> Rect {
                                let x0 = if align == egui::Align2::LEFT_TOP || align == egui::Align2::LEFT_BOTTOM {
                                    anchor.x
                                } else if align == egui::Align2::RIGHT_TOP || align == egui::Align2::RIGHT_BOTTOM {
                                    anchor.x - sz.x
                                } else {
                                    anchor.x - sz.x * 0.5
                                };
                                let y0 = if align == egui::Align2::LEFT_TOP || align == egui::Align2::CENTER_TOP || align == egui::Align2::RIGHT_TOP {
                                    anchor.y
                                } else {
                                    anchor.y - sz.y
                                };
                                Rect::from_min_size(Pos2::new(x0, y0), sz)
                            };
                            for (ckey, anchor_pt, align) in spots {
                                let active = gcfg.corner == ckey;
                                let srect = rect_for_spot(
                                    anchor_pt,
                                    align,
                                    if active { Vec2::new(142.0, 22.0) } else { Vec2::new(40.0, 14.0) },
                                );
                                let resp = ui.interact(
                                    srect,
                                    ui.id().with(("ov_spot", ckey)),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if active {
                                    let rad = if gcfg.style == "compact" { 4.0 } else { 6.0 };
                                    p.rect_filled(srect, rad, hud_fill);
                                    p.rect_stroke(
                                        srect,
                                        rad,
                                        Stroke::new(1.0_f32, hud_stroke),
                                        egui::StrokeKind::Inside,
                                    );
                                    let fps_v = st.fps_snap.fps.unwrap_or(144);
                                    let ct_v = st.hw.cpu_temp.unwrap_or(62.0);
                                    let gt_v = st.hw.gpu_temp.unwrap_or(58.0);
                                    p.text(
                                        srect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        format!("{fps_v} FPS  ·  {ct_v:.0}°  ·  {gt_v:.0}°"),
                                        f_mb(9.5),
                                        Color32::WHITE,
                                    );
                                } else {
                                    p.rect_filled(
                                        srect,
                                        4.0,
                                        if resp.hovered() {
                                            Color32::from_rgba_unmultiplied(th_ac.r(), th_ac.g(), th_ac.b(), 36)
                                        } else {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                                        },
                                    );
                                    p.rect_stroke(
                                        srect,
                                        4.0,
                                        Stroke::new(
                                            1.0_f32,
                                            if resp.hovered() { th_ac } else { BORDER_LINE },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if resp.clicked() && !active {
                                    gcfg.corner = ckey.to_string();
                                    backend.update_game_hud(gcfg.clone());
                                }
                            }
                            if st.spotify_hud.enabled {
                                let sp_alpha = ((st.spotify_hud.opacity as f32 / 100.0) * 255.0)
                                    .round()
                                    .clamp(75.0, 255.0) as u8;
                                if let Some((_, anchor_pt, align)) =
                                    spots.iter().find(|(k, _, _)| *k == st.spotify_hud.corner)
                                {
                                    let mut sp_r = rect_for_spot(*anchor_pt, *align, Vec2::new(112.0, 18.0));
                                    if st.spotify_hud.corner == gcfg.corner {
                                        let dy = if st.spotify_hud.corner.starts_with('t') { 26.0 } else { -26.0 };
                                        sp_r = sp_r.translate(Vec2::new(0.0, dy));
                                    }
                                    p.rect_filled(
                                        sp_r,
                                        5.0,
                                        Color32::from_rgba_unmultiplied(28, 33, 42, sp_alpha),
                                    );
                                    p.rect_stroke(
                                        sp_r,
                                        5.0,
                                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(52, 60, 74, sp_alpha)),
                                        egui::StrokeKind::Inside,
                                    );
                                    p.circle_filled(
                                        Pos2::new(sp_r.left() + 10.0, sp_r.center().y),
                                        3.2,
                                        Color32::from_rgb(29, 185, 84),
                                    );
                                    p.text(
                                        Pos2::new(sp_r.left() + 18.0, sp_r.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        "Spotify HUD",
                                        f_r(8.5),
                                        TEXT_DIM,
                                    );
                                }
                            }

                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Haz clic en cualquier zona de la pantalla para fijar el overlay",
                                )
                                .font(f_r(11.0))
                                .color(TEXT_FAINT),
                            );
                        });

                        ui.add_space(8.0);
                        inset_box().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Mostrar solo mientras juegas")
                                            .font(f_sb(12.5))
                                            .color(TEXT_MAIN),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Se oculta en el escritorio, navegador y otras apps",
                                        )
                                        .font(f_r(11.0))
                                        .color(TEXT_DIM),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if pill_switch(ui, &mut gcfg.only_in_games) {
                                            backend.update_game_hud(gcfg.clone());
                                        }
                                    },
                                );
                            });
                        });
                    },
                );
            };

            let render_ov_right = |ui: &mut egui::Ui, gcfg: &mut crate::backend::overlays::GameHudConfig| {
                // derecha: .ov-options (8 chips de datos, posicion + atajo, 8 temas, estilo + tamano + opacidad)
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        // 1. datos que se muestran (8 chips exactos de index.html line 1089)
                        inset_box().show(ui, |ui| {
                            ui.label(
                                RichText::new("Datos que se muestran")
                                    .font(f_sb(12.0))
                                    .color(TEXT_DIM),
                            );
                            ui.add_space(6.0);
                            let mut changed_items = false;
                            ui.horizontal_wrapped(|ui| {
                                for (lbl, flag) in [
                                    ("FPS", &mut gcfg.show_fps),
                                    ("CPU", &mut gcfg.show_cpu),
                                    ("GPU", &mut gcfg.show_gpu),
                                    ("VRAM", &mut gcfg.show_vram),
                                    ("RAM", &mut gcfg.show_ram),
                                    ("Ventiladores", &mut gcfg.show_fan),
                                    ("Batería periféricos", &mut gcfg.show_bat),
                                    ("Hora y batería", &mut gcfg.show_sys),
                                ] {
                                    if pill_choice_btn(ui, lbl, *flag, 0.0) {
                                        *flag = !*flag;
                                        changed_items = true;
                                    }
                                }
                            });
                            if changed_items {
                                backend.update_game_hud(gcfg.clone());
                            }
                        });

                        ui.add_space(8.0);

                        // 2. posicion en pantalla + atajo
                        inset_box().show(ui, |ui| {
                            ui.columns(2, |pcols| {
                                pcols[0].label(
                                    RichText::new("Posición en pantalla")
                                        .font(f_sb(12.0))
                                        .color(TEXT_DIM),
                                );
                                pcols[0].add_space(4.0);
                                pcols[0].horizontal_wrapped(|ui| {
                                    for (ckey, clbl) in CORNER_OPTS {
                                        let act = gcfg.corner == ckey;
                                        if pill_choice_btn(ui, clbl, act, 34.0) && !act {
                                            gcfg.corner = ckey.to_string();
                                            backend.update_game_hud(gcfg.clone());
                                        }
                                    }
                                });

                                pcols[1].label(
                                    RichText::new("Atajo para mostrar u ocultar")
                                        .font(f_sb(12.0))
                                        .color(TEXT_DIM),
                                );
                                pcols[1].add_space(6.0);
                                pill_badge(&mut pcols[1], "Ctrl + Shift + F10", ac);
                            });
                        });

                        ui.add_space(8.0);

                        // 3. los 8 temas visuales con su punto de color (index.html line 1121)
                        inset_box().show(ui, |ui| {
                            ui.label(
                                RichText::new("Tema")
                                    .font(f_sb(12.0))
                                    .color(TEXT_DIM),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                for (tkey, tlbl, sw_col) in HUD_THEMES {
                                    let active = gcfg.theme == tkey;
                                    let desired = Vec2::new(112.0, 28.0);
                                    let (rect, resp) =
                                        ui.allocate_exact_size(desired, Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let p = ui.painter();
                                    p.rect_filled(
                                        rect,
                                        CornerRadius::same(8),
                                        if active {
                                            Color32::from_rgba_unmultiplied(
                                                sw_col.r(),
                                                sw_col.g(),
                                                sw_col.b(),
                                                30,
                                            )
                                        } else if resp.hovered() {
                                            SURFACE_3
                                        } else {
                                            SURFACE_2
                                        },
                                    );
                                    p.rect_stroke(
                                        rect,
                                        CornerRadius::same(8),
                                        Stroke::new(
                                            if active { 1.4_f32 } else { 1.0_f32 },
                                            if active { sw_col } else { BORDER_LINE },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    p.circle_filled(
                                        Pos2::new(rect.left() + 12.0, rect.center().y),
                                        4.2,
                                        sw_col,
                                    );
                                    p.text(
                                        Pos2::new(rect.left() + 22.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        tlbl,
                                        if active { f_b(11.0) } else { f_sb(11.0) },
                                        TEXT_MAIN,
                                    );
                                    if resp.clicked() && !active {
                                        gcfg.theme = tkey.to_string();
                                        backend.update_game_hud(gcfg.clone());
                                    }
                                }
                            });
                        });

                        ui.add_space(8.0);

                        // 4. trio: estilo | tamano | opacidad del fondo
                        inset_box().show(ui, |ui| {
                            if right_w >= 480.0 {
                                ui.columns(3, |tcols| {
                                    tcols[0].label(
                                        RichText::new("Estilo").font(f_sb(11.5)).color(TEXT_DIM),
                                    );
                                    tcols[0].add_space(4.0);
                                    tcols[0].horizontal_wrapped(|ui| {
                                        for (sk, sl) in [
                                            ("integrated", "Integrado"),
                                            ("compact", "Barra"),
                                            ("detailed", "Tarjetas"),
                                        ] {
                                            let act = gcfg.style == sk;
                                            if pill_choice_btn(ui, sl, act, 0.0) && !act {
                                                gcfg.style = sk.to_string();
                                                backend.update_game_hud(gcfg.clone());
                                            }
                                        }
                                    });

                                    tcols[1].label(
                                        RichText::new("Tamaño").font(f_sb(11.5)).color(TEXT_DIM),
                                    );
                                    tcols[1].add_space(4.0);
                                    tcols[1].horizontal_wrapped(|ui| {
                                        for (zk, zl) in
                                            [("s", "Chico"), ("m", "Mediano"), ("l", "Grande")]
                                        {
                                            let act = gcfg.size == zk;
                                            if pill_choice_btn(ui, zl, act, 0.0) && !act {
                                                gcfg.size = zk.to_string();
                                                backend.update_game_hud(gcfg.clone());
                                            }
                                        }
                                    });

                                    tcols[2].horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Opacidad")
                                                .font(f_sb(11.5))
                                                .color(TEXT_DIM),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("{}%", gcfg.opacity))
                                                        .font(f_b(12.0))
                                                        .color(ac),
                                                );
                                            },
                                        );
                                    });
                                    let (ch, cm) = vortex_slider_i32(
                                        &mut tcols[2],
                                        &mut gcfg.opacity,
                                        30..=100,
                                        ac,
                                    );
                                    if ch || cm {
                                        backend.update_game_hud(gcfg.clone());
                                    }
                                });
                            } else {
                                ui.label(RichText::new("Estilo").font(f_sb(11.5)).color(TEXT_DIM));
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    for (sk, sl) in [
                                        ("integrated", "Integrado"),
                                        ("compact", "Barra"),
                                        ("detailed", "Tarjetas"),
                                    ] {
                                        let act = gcfg.style == sk;
                                        if pill_choice_btn(ui, sl, act, 0.0) && !act {
                                            gcfg.style = sk.to_string();
                                            backend.update_game_hud(gcfg.clone());
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                ui.label(RichText::new("Tamaño").font(f_sb(11.5)).color(TEXT_DIM));
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    for (zk, zl) in
                                        [("s", "Chico"), ("m", "Mediano"), ("l", "Grande")]
                                    {
                                        let act = gcfg.size == zk;
                                        if pill_choice_btn(ui, zl, act, 0.0) && !act {
                                            gcfg.size = zk.to_string();
                                            backend.update_game_hud(gcfg.clone());
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Opacidad").font(f_sb(11.5)).color(TEXT_DIM),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{}%", gcfg.opacity))
                                                    .font(f_b(12.0))
                                                    .color(ac),
                                            );
                                        },
                                    );
                                });
                                let (ch, cm) =
                                    vortex_slider_i32(ui, &mut gcfg.opacity, 30..=100, ac);
                                if ch || cm {
                                    backend.update_game_hud(gcfg.clone());
                                }
                            }
                        });
                    },
                );
            };

            if ov_stacked {
                render_ov_left(ui, &mut gcfg);
                ui.add_space(gap);
                render_ov_right(ui, &mut gcfg);
            } else {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    render_ov_left(ui, &mut gcfg);
                    ui.add_space(gap);
                    render_ov_right(ui, &mut gcfg);
                });
            }
        });

        ui.add_space(12.0);

        // 3. hud flotante de spotify (#spotify-overlay-card de index.html lines 1177-1231)
        let mut scfg = st.spotify_hud.clone();
        card().show(ui, |ui| {
            let sp_avail = ui.available_width();
            ui.horizontal(|ui| {
                let hdr_w = (sp_avail - 92.0).max(200.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(hdr_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.label(RichText::new("HUD de Spotify").font(f_b(17.5)).color(TEXT_MAIN));
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Mini reproductor flotante siempre encima para cambiar canciones y ajustar el volumen de Spotify jugando o en el escritorio.",
                                )
                                .font(f_r(12.0))
                                .color(TEXT_DIM),
                            )
                            .wrap(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ps5_switch_with_label(ui, &mut scfg.enabled) {
                        backend.update_spotify_hud(scfg.clone());
                    }
                });
            });

            ui.add_space(10.0);
            let render_sp_left = |ui: &mut egui::Ui, scfg: &mut crate::backend::overlays::SpotifyHudConfig| {
                inset_box().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Transparencia")
                                .font(f_sb(12.0))
                                .color(TEXT_MAIN),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}%", scfg.opacity))
                                    .font(f_b(12.5))
                                    .color(OK_GREEN),
                            );
                        });
                    });
                    let (sp_ch, sp_cm) =
                        vortex_slider_i32(ui, &mut scfg.opacity, 25..=100, OK_GREEN);
                    if sp_ch || sp_cm {
                        backend.update_spotify_hud(scfg.clone());
                    }
                    ui.add_space(6.0);
                    for (lbl, idx) in [
                        ("Solo dentro de juegos", 0usize),
                        ("Ocultar si Spotify está cerrado", 1),
                        ("No capturar clics en juegos", 2),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(lbl).font(f_r(12.0)).color(TEXT_MAIN));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let ch = match idx {
                                        0 => pill_switch(ui, &mut scfg.only_in_games),
                                        1 => pill_switch(ui, &mut scfg.hide_when_closed),
                                        _ => pill_switch(ui, &mut scfg.click_through_in_games),
                                    };
                                    if ch {
                                        backend.update_spotify_hud(scfg.clone());
                                    }
                                },
                            );
                        });
                        ui.add_space(3.0);
                    }
                });
            };
            let render_sp_right = |ui: &mut egui::Ui, scfg: &mut crate::backend::overlays::SpotifyHudConfig| {
                inset_box().show(ui, |ui| {
                    ui.label(
                        RichText::new("Posición en pantalla")
                            .font(f_sb(12.0))
                            .color(TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (ckey, clbl) in CORNER_OPTS {
                            let act = scfg.corner == ckey && scfg.custom_pos.is_none();
                            if pill_choice_btn(ui, clbl, act, 36.0) {
                                scfg.corner = ckey.to_string();
                                scfg.custom_pos = None;
                                backend.update_spotify_hud(scfg.clone());
                            }
                        }
                    });
                    ui.add_space(10.0);
                    let now_lbl = if !st.spotify_track.spotify_running {
                        String::from("Spotify: cerrado")
                    } else if st.spotify_track.title.is_empty() {
                        String::from("Spotify: en espera")
                    } else {
                        format!("{} — {}", st.spotify_track.title, st.spotify_track.artist)
                    };
                    // mini capsula interactiva acorde al hud real de spotify
                    egui::Frame::new()
                        .fill(Color32::from_rgb(28, 33, 42))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 60, 74)))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter().circle_filled(
                                    dr.center(),
                                    3.4,
                                    if st.spotify_track.playing {
                                        Color32::from_rgb(29, 185, 84)
                                    } else {
                                        TEXT_DIM
                                    },
                                );
                                let lbl_w = (ui.available_width() - 210.0).max(50.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(lbl_w, 22.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(now_lbl)
                                                    .font(f_sb(12.0))
                                                    .color(TEXT_MAIN),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if secondary_btn(ui, "+") {
                                            backend.spotify_action("volup");
                                        }
                                        let vol_lbl = if st.spotify_track.muted {
                                            String::from("MUTE")
                                        } else {
                                            format!("{}%", st.spotify_track.volume_pct)
                                        };
                                        if secondary_btn(ui, &vol_lbl) {
                                            backend.spotify_action("volmute");
                                        }
                                        if secondary_btn(ui, "−") {
                                            backend.spotify_action("voldown");
                                        }
                                        if secondary_btn(ui, "⏭") {
                                            backend.spotify_action("next");
                                        }
                                        if primary_btn(
                                            ui,
                                            if st.spotify_track.playing { "⏸" } else { "▶" },
                                        ) {
                                            backend.spotify_action("play");
                                        }
                                        if secondary_btn(ui, "⏮") {
                                            backend.spotify_action("prev");
                                        }
                                    },
                                );
                            });
                        });
                });
            };
            if sp_avail < 800.0 {
                render_sp_left(ui, &mut scfg);
                ui.add_space(10.0);
                render_sp_right(ui, &mut scfg);
            } else {
                ui.columns(2, |cols| {
                    render_sp_left(&mut cols[0], &mut scfg);
                    render_sp_right(&mut cols[1], &mut scfg);
                });
            }
        });

        ui.add_space(12.0);

        // 4. modo juego automatico (.ps5-gm-card de index.html line 1235)
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Modo juego automático")
                            .font(f_b(17.0))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Al detectar un juego pasa a Rendimiento (CPU al máximo y ventiladores al 100%). Al cerrarlo, vuelve automáticamente al modo anterior.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut gm = st.game_mode_auto;
                    if ps5_switch_with_label(ui, &mut gm)
                        && let Ok(mut g) = backend.state.lock()
                    {
                        g.game_mode_auto = gm;
                    }
                });
            });
        });
    }

    // modal completo #gamepad-studio-modal de pantalla completa (replica 1:1 de index.html lines 1831-2270 y style.css lines 1580-2420)
    pub fn render_fullscreen_modal(
        &mut self,
        ctx: &egui::Context,
        backend: &VortexBackend,
        st: &EngineState,
    ) {
        self.ensure_textures(ctx);
        self.sync_from_state(st);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.modal_open = false;
            return;
        }
        if st.gamepad.dualsense_connected {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("gs_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (bg_rect, bg_resp) =
                    ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    bg_rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(4, 6, 12, 214),
                );

                let modal_w = (screen.width() * 0.94).min(1260.0).max(860.0);
                let modal_h = (screen.height() * 0.90).min(760.0).max(560.0);
                let modal_rect = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));

                // clic fuera del modal lo cierra igual que onclick="if(event.target===this) closeGamepadStudio()"
                if bg_resp.clicked()
                    && let Some(pos) = bg_resp.interact_pointer_pos()
                    && !modal_rect.contains(pos)
                {
                    self.modal_open = false;
                    return;
                }

                // absorbe clics dentro del shell para que no lleguen al backdrop
                let _ = ui.interact(modal_rect, ui.id().with("gs_shell_hit"), Sense::click());

                let is_xbox = self.local_cfg.mode == "xbox";
                let shell_fill = if is_xbox {
                    Color32::from_rgb(10, 17, 12)
                } else {
                    Color32::from_rgb(12, 17, 30)
                };
                let theme_ac = if is_xbox {
                    Color32::from_rgb(16, 124, 16)
                } else {
                    Color32::from_rgb(31, 111, 224)
                };

                let p = ui.painter();
                p.rect_filled(modal_rect, CornerRadius::same(22), shell_fill);
                p.rect_stroke(
                    modal_rect,
                    CornerRadius::same(22),
                    Stroke::new(1.2_f32, Color32::from_rgb(36, 48, 74)),
                    egui::StrokeKind::Inside,
                );

                let nav_w = 248.0;
                let aside_w = 356.0;
                let main_w = (modal_w - nav_w - aside_w).max(320.0);

                let nav_rect = Rect::from_min_size(modal_rect.min, Vec2::new(nav_w, modal_h));
                let main_rect = Rect::from_min_size(
                    Pos2::new(nav_rect.right(), modal_rect.top()),
                    Vec2::new(main_w, modal_h),
                );
                let aside_rect = Rect::from_min_size(
                    Pos2::new(main_rect.right(), modal_rect.top()),
                    Vec2::new(aside_w, modal_h),
                );

                p.line_segment(
                    [nav_rect.right_top(), nav_rect.right_bottom()],
                    Stroke::new(1.0_f32, BORDER_LINE),
                );
                p.line_segment(
                    [main_rect.right_top(), main_rect.right_bottom()],
                    Stroke::new(1.0_f32, BORDER_LINE),
                );

                // 1. columna izquierda: Accesorios (.nav)
                let mut nav_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(nav_rect.shrink2(Vec2::new(20.0, 34.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                nav_ui.label(RichText::new("Accesorios").font(f_r(13.5)).color(TEXT_DIM));
                nav_ui.add_space(14.0);
                for (tab, lbl) in [
                    (StudioTab::Battery, "Batería y energía"),
                    (StudioTab::Sticks, "Sticks"),
                    (StudioTab::Triggers, "Gatillos y extras"),
                    (
                        StudioTab::Lighting,
                        if is_xbox { "Botón Xbox" } else { "Iluminación" },
                    ),
                ] {
                    let active = self.studio_tab == tab;
                    let (r_item, resp) = nav_ui.allocate_exact_size(
                        Vec2::new(nav_ui.available_width(), 52.0),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        nav_ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let ip = nav_ui.painter();
                    if active {
                        ip.rect_filled(r_item, CornerRadius::same(14), Color32::from_rgb(24, 33, 54));
                        ip.rect_stroke(
                            r_item,
                            CornerRadius::same(14),
                            Stroke::new(1.8_f32, Color32::WHITE),
                            egui::StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ip.rect_filled(r_item, CornerRadius::same(14), Color32::from_rgb(18, 25, 42));
                    }
                    let fg = if active { Color32::WHITE } else { TEXT_DIM };
                    paint_studio_tab_icon(
                        ip,
                        Pos2::new(r_item.left() + 22.0, r_item.center().y),
                        tab,
                        fg,
                    );
                    ip.text(
                        Pos2::new(r_item.left() + 46.0, r_item.center().y),
                        egui::Align2::LEFT_CENTER,
                        lbl,
                        if active { f_sb(15.0) } else { f_r(15.0) },
                        fg,
                    );
                    if resp.clicked() {
                        self.studio_tab = tab;
                    }
                    nav_ui.add_space(6.0);
                }

                nav_ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(
                            "Mantén PS + Create 3 s para modo emparejamiento Bluetooth.",
                        )
                        .font(f_r(11.0))
                        .color(TEXT_FAINT),
                    );
                });

                // 2. columna central: Mandos + switch (PlayStation | Xbox) + panel activo + leyenda (.main)
                let mut main_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(main_rect.shrink2(Vec2::new(32.0, 32.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                main_ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Mandos").font(f_r(13.5)).color(TEXT_DIM));
                        ui.label(
                            RichText::new(if is_xbox {
                                "Mando inalámbrico Xbox"
                            } else {
                                "Mando inalámbrico DualSense"
                            })
                            .font(f_r(25.0))
                            .color(TEXT_MAIN),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(24, 32, 52))
                            .corner_radius(CornerRadius::same(99))
                            .inner_margin(Margin::same(4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for (mkey, mlbl) in [("ds4", "PlayStation"), ("xbox", "Xbox")] {
                                        let act = (mkey == "xbox" && is_xbox)
                                            || (mkey == "ds4" && !is_xbox);
                                        let (r_seg, resp) = ui.allocate_exact_size(
                                            Vec2::new(104.0, 36.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if act {
                                            let fill = if mkey == "xbox" {
                                                Color32::from_rgb(16, 124, 16)
                                            } else {
                                                Color32::WHITE
                                            };
                                            ui.painter().rect_filled(
                                                r_seg,
                                                CornerRadius::same(99),
                                                fill,
                                            );
                                        }
                                        let fg = if act {
                                            if mkey == "xbox" {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(11, 13, 20)
                                            }
                                        } else {
                                            TEXT_DIM
                                        };
                                        ui.painter().text(
                                            r_seg.center(),
                                            egui::Align2::CENTER_CENTER,
                                            mlbl,
                                            f_sb(13.5),
                                            fg,
                                        );
                                        if resp.clicked() && self.local_cfg.mode != mkey {
                                            self.local_cfg.mode = mkey.to_string();
                                            backend.apply_dualsense(self.local_cfg.clone(), 0);
                                        }
                                    }
                                });
                            });
                    });
                });

                main_ui.add_space(16.0);
                let scroll_h = (main_ui.available_height() - 44.0).max(240.0);
                egui::ScrollArea::vertical()
                    .id_salt("gs_modal_center_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(&mut main_ui, |ui| {
                        self.render_modal_tab_content(ui, backend, st, is_xbox, theme_ac);
                    });

                // leyenda inferior de botones (.hint)
                main_ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if is_xbox {
                            ps5_legend_chip(ui, "A", "Aceptar", false);
                            ui.add_space(8.0);
                            if ps5_legend_chip(ui, "B", "Atrás", true) {
                                self.modal_open = false;
                            }
                            ui.add_space(8.0);
                            ps5_legend_chip(ui, "LB/RB", "Categorías", false);
                            ui.add_space(8.0);
                            if ps5_legend_chip(ui, "Y", "Vibración", true) {
                                backend.apply_dualsense(self.local_cfg.clone(), 420);
                            }
                        } else {
                            ps5_legend_chip(ui, "✕", "Aceptar", false);
                            ui.add_space(8.0);
                            if ps5_legend_chip(ui, "○", "Atrás", true) {
                                self.modal_open = false;
                            }
                            ui.add_space(8.0);
                            ps5_legend_chip(ui, "L1/R1", "Categorías", false);
                            ui.add_space(8.0);
                            if ps5_legend_chip(ui, "△", "Vibración", true) {
                                backend.apply_dualsense(self.local_cfg.clone(), 420);
                            }
                        }
                    });
                });

                // 3. columna derecha: render mando con overlay svg en vivo + botones grandes (.aside)
                let mut aside_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(aside_rect.shrink2(Vec2::new(28.0, 42.0)))
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );
                aside_ui.add_space(12.0);
                let tex_opt = if is_xbox {
                    self.xb_tex.as_ref().or(self.ds_tex.as_ref())
                } else {
                    self.ds_tex.as_ref()
                };
                if let Some(tex) = tex_opt {
                    let aspect = tex.size_vec2().y / tex.size_vec2().x.max(1.0);
                    let w = aside_ui.available_width().min(300.0);
                    let h = w * aspect;
                    let (img_rect, _) =
                        aside_ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                    egui::Image::new((tex.id(), Vec2::new(w, h))).paint_at(&aside_ui, img_rect);

                    // overlay vectorial en vivo: ranuras led del touchpad + 5 leds jugador + botones presionados
                    if !is_xbox {
                        paint_dualsense_live_overlay(
                            aside_ui.painter(),
                            img_rect,
                            &self.local_cfg,
                            &st.gamepad.live,
                        );
                    }
                }

                aside_ui.add_space(14.0);
                aside_ui.label(
                    RichText::new(if is_xbox {
                        "Xbox Wireless Controller"
                    } else {
                        "DualSense Wireless Controller"
                    })
                    .font(f_r(20.0))
                    .color(TEXT_MAIN),
                );
                aside_ui.add_space(4.0);
                aside_ui.horizontal(|ui| {
                    ui.add_space(46.0);
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(
                        dr.center(),
                        4.0,
                        if st.gamepad.dualsense_connected {
                            OK_GREEN
                        } else {
                            TEXT_FAINT
                        },
                    );
                    let conn_txt = if st.gamepad.dualsense_connected {
                        format!(
                            "{} · Conectado ({})",
                            if is_xbox { "Xbox" } else { "PlayStation" },
                            st.gamepad.connection_type
                        )
                    } else {
                        format!(
                            "{} · Desconectado",
                            if is_xbox { "Xbox" } else { "PlayStation" }
                        )
                    };
                    ui.label(RichText::new(conn_txt).font(f_r(13.5)).color(TEXT_DIM));
                });

                aside_ui.add_space(12.0);
                aside_ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    if secondary_btn(ui, "Bluetooth") {
                        backend.pair_bluetooth_dualsense();
                    }
                    if secondary_btn(ui, "Reconectar USB/BT") {
                        backend.reconnect_dualsense();
                    }
                });

                aside_ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let bw = ui.available_width();
                    let rst_btn = egui::Button::new(
                        RichText::new("Restaurar").font(f_sb(15.0)).color(TEXT_MAIN),
                    )
                    .fill(Color32::from_rgb(26, 34, 54))
                    .stroke(Stroke::new(1.0_f32, BORDER_LINE))
                    .corner_radius(CornerRadius::same(26))
                    .min_size(Vec2::new(bw, 48.0));
                    let rr = ui.add(rst_btn);
                    if rr.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if rr.clicked() {
                        self.local_cfg = DualSenseConfig::default();
                        backend.apply_dualsense(self.local_cfg.clone(), 0);
                    }

                    ui.add_space(10.0);

                    let pri_fill = if is_xbox {
                        Color32::from_rgb(16, 124, 16)
                    } else {
                        Color32::WHITE
                    };
                    let pri_fg = if is_xbox {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(11, 13, 20)
                    };
                    let vib_btn = egui::Button::new(
                        RichText::new("Probar vibración")
                            .font(f_sb(15.0))
                            .color(pri_fg),
                    )
                    .fill(pri_fill)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(26))
                    .min_size(Vec2::new(bw, 48.0));
                    let vr = ui.add(vib_btn);
                    if vr.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if vr.clicked() {
                        backend.apply_dualsense(self.local_cfg.clone(), 420);
                    }
                });

                // boton circular cerrar ✕ arriba a la derecha (.gs-ps5-close)
                let close_rect = Rect::from_center_size(
                    Pos2::new(modal_rect.right() - 28.0, modal_rect.top() + 28.0),
                    Vec2::splat(34.0),
                );
                let close_resp = ui.interact(
                    close_rect,
                    ui.id().with("gs_ps5_close_btn"),
                    Sense::click(),
                );
                if close_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().circle_filled(
                    close_rect.center(),
                    17.0,
                    if close_resp.hovered() {
                        SURFACE_3
                    } else {
                        Color32::from_rgb(22, 30, 49)
                    },
                );
                ui.painter().circle_stroke(
                    close_rect.center(),
                    17.0,
                    Stroke::new(1.0_f32, BORDER_HI),
                );
                ui.painter().text(
                    close_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "✕",
                    f_sb(14.0),
                    Color32::WHITE,
                );
                if close_resp.clicked() {
                    self.modal_open = false;
                }
            });
    }

    fn render_modal_tab_content(
        &mut self,
        ui: &mut egui::Ui,
        backend: &VortexBackend,
        st: &EngineState,
        is_xbox: bool,
        theme_ac: Color32,
    ) {
        let gp = &st.gamepad;
        match self.studio_tab {
            StudioTab::Battery => {
                ui.label(
                    RichText::new("Batería y energía")
                        .font(f_r(22.0))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new("Controla el consumo y el apagado automático.")
                        .font(f_r(14.0))
                        .color(TEXT_DIM),
                );
                ui.add_space(10.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Battery);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Nivel de batería")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            let sub = if !gp.dualsense_connected {
                                String::from("Conecta el mando por Bluetooth o cable USB")
                            } else if gp.battery_charging {
                                format!("Cargando vía {}", gp.connection_type)
                            } else {
                                format!("Conectado vía {}", gp.connection_type)
                            };
                            ui.label(RichText::new(sub).font(f_r(13.0)).color(TEXT_DIM));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let bl = gp
                                .battery_pct
                                .map(|b| format!("{b}%"))
                                .unwrap_or_else(|| "—%".into());
                            ui.label(RichText::new(bl).font(f_sb(16.0)).color(Color32::WHITE));
                        });
                    });
                    ui.add_space(10.0);
                    slim_bar(ui, gp.battery_pct.unwrap_or(0) as f32, OK_GREEN);
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Lighting);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Apagar por inactividad")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Tiempo sin usar antes de apagarse")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ps5_seg_bar(
                        ui,
                        is_xbox,
                        &[(5, "5 min"), (15, "15 min"), (30, "30 min"), (0, "Nunca")],
                        self.local_cfg.idle_timeout_min,
                        |v| {
                            self.local_cfg.idle_timeout_min = v;
                            backend.apply_dualsense(self.local_cfg.clone(), 0);
                        },
                    );
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Battery);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Ahorro de energía")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Reduce vibración y luces con batería baja")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_switch(ui, &mut self.local_cfg.power_save) {
                                backend.apply_dualsense(self.local_cfg.clone(), 0);
                            }
                        });
                    });
                });
            }

            StudioTab::Sticks => {
                ui.label(RichText::new("Sticks").font(f_r(22.0)).color(TEXT_MAIN));
                ui.label(
                    RichText::new("Ajusta la precisión, zona muerta y prueba el movimiento en vivo.")
                        .font(f_r(14.0))
                        .color(TEXT_DIM),
                );
                ui.add_space(10.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Sticks);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Zona muerta")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Anti-drift: ignora movimientos mínimos")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}%", self.local_cfg.deadzone))
                                    .font(f_sb(15.5))
                                    .color(Color32::WHITE),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    let (_, ch) = vortex_slider_styled(
                        ui,
                        &mut self.local_cfg.deadzone,
                        0..=20,
                        Color32::WHITE,
                        theme_ac,
                    );
                    if ch {
                        backend.apply_dualsense(self.local_cfg.clone(), 0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Más sensible").font(f_r(11.5)).color(TEXT_DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("Menos deriva")
                                    .font(f_r(11.5))
                                    .color(TEXT_DIM),
                            );
                        });
                    });
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Sticks);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Curva de respuesta")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Cómo reacciona el stick al empujarlo")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ps5_seg_str_bar(
                        ui,
                        is_xbox,
                        &[
                            ("linear", "Lineal"),
                            ("precision", "Precisión"),
                            ("fast", "Rápida"),
                        ],
                        &self.local_cfg.curve.clone(),
                        |v| {
                            self.local_cfg.curve = v.to_string();
                            backend.apply_dualsense(self.local_cfg.clone(), 0);
                        },
                    );
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    let lv = &gp.live;
                    ui.columns(2, |cols| {
                        draw_stick_radar(&mut cols[0], "Stick Izquierdo (L3)", lv.lx, lv.ly, lv.l3);
                        draw_stick_radar(&mut cols[1], "Stick Derecho (R3)", lv.rx, lv.ry, lv.r3);
                    });
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Sticks);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Invertir eje Y")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Mirar arriba al empujar abajo")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_switch(ui, &mut self.local_cfg.invert_y) {
                                backend.apply_dualsense(self.local_cfg.clone(), 0);
                            }
                        });
                    });
                });
            }

            StudioTab::Triggers => {
                ui.label(
                    RichText::new("Gatillos y extras")
                        .font(f_r(22.0))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new(if is_xbox {
                        "Funciones adicionales y vibración del mando."
                    } else {
                        "Gatillos adaptativos DualSenseX, resistencia mecánica y coexistencia con Steam."
                    })
                    .font(f_r(14.0))
                    .color(TEXT_DIM),
                );
                ui.add_space(10.0);

                if !is_xbox {
                    ps5_modal_blk(ui, |ui| {
                        ui.horizontal(|ui| {
                            ps5_small_icon_box(ui, StudioTab::Triggers);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Gatillos adaptativos L2 / R2 (DualSenseX)")
                                        .font(f_sb(15.5))
                                        .color(TEXT_MAIN),
                                );
                                let sub = if gp.auto_trigger_label.is_empty() {
                                    "Automático según el juego o perfil activo"
                                } else {
                                    &gp.auto_trigger_label
                                };
                                ui.label(RichText::new(sub).font(f_r(13.0)).color(TEXT_DIM));
                            });
                        });
                        ui.add_space(8.0);
                        ps5_seg_str_bar(
                            ui,
                            false,
                            &[
                                ("auto", "Auto"),
                                ("off", "Normal"),
                                ("weapon", "Arma"),
                                ("continuous", "Pedal"),
                                ("machine", "Ráfaga"),
                                ("bow", "Arco"),
                            ],
                            &self.local_cfg.trigger_mode.clone(),
                            |v| {
                                self.local_cfg.trigger_mode = v.to_string();
                                backend.apply_dualsense(self.local_cfg.clone(), 0);
                            },
                        );
                    });

                    ui.add_space(8.0);

                    ps5_modal_blk(ui, |ui| {
                        ui.horizontal(|ui| {
                            ps5_small_icon_box(ui, StudioTab::Triggers);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Fuerza de resistencia")
                                        .font(f_sb(15.5))
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new("Potencia de los motores de L2 y R2")
                                        .font(f_r(13.0))
                                        .color(TEXT_DIM),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}%",
                                            self.local_cfg.trigger_force
                                        ))
                                        .font(f_sb(15.5))
                                        .color(Color32::WHITE),
                                    );
                                },
                            );
                        });
                        ui.add_space(6.0);
                        let (_, ch) = vortex_slider_styled(
                            ui,
                            &mut self.local_cfg.trigger_force,
                            10..=100,
                            Color32::WHITE,
                            theme_ac,
                        );
                        if ch {
                            backend.apply_dualsense(self.local_cfg.clone(), 0);
                        }
                    });

                    ui.add_space(8.0);
                }

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Triggers);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Intensidad de vibración")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new("Fuerza de los motores hápticos del mando")
                                    .font(f_r(13.0))
                                    .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}%", self.local_cfg.rumble_intensity))
                                    .font(f_sb(15.5))
                                    .color(Color32::WHITE),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    let (_, ch) = vortex_slider_styled(
                        ui,
                        &mut self.local_cfg.rumble_intensity,
                        0..=100,
                        Color32::WHITE,
                        theme_ac,
                    );
                    if ch {
                        backend.apply_dualsense(self.local_cfg.clone(), 0);
                    }
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Triggers);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Gatillos rápidos")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new(if is_xbox {
                                    "Hair-trigger en LT y RT"
                                } else {
                                    "Hair-trigger en L2 y R2"
                                })
                                .font(f_r(13.0))
                                .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_switch(ui, &mut self.local_cfg.hair_triggers) {
                                backend.apply_dualsense(self.local_cfg.clone(), 0);
                            }
                        });
                    });
                });

                ui.add_space(8.0);

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Sticks);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Priorizar Steam automáticamente")
                                    .font(f_sb(15.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new(
                                    "Cede controles a Steam si está abierto manteniendo batería y LEDs",
                                )
                                .font(f_r(13.0))
                                .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_switch(ui, &mut self.local_cfg.yield_to_steam) {
                                backend.apply_dualsense(self.local_cfg.clone(), 0);
                            }
                        });
                    });
                });
            }

            StudioTab::Lighting => {
                ui.label(
                    RichText::new(if is_xbox { "Botón Xbox" } else { "Iluminación" })
                        .font(f_r(22.0))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new(if is_xbox {
                        "Ajusta la luz del botón Xbox."
                    } else {
                        "Personaliza la luz del mando."
                    })
                    .font(f_r(14.0))
                    .color(TEXT_DIM),
                );
                ui.add_space(10.0);

                if !is_xbox {
                    ps5_modal_blk(ui, |ui| {
                        ui.horizontal(|ui| {
                            ps5_small_icon_box(ui, StudioTab::Lighting);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Color del touchpad")
                                        .font(f_sb(15.5))
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new("Bordes luminosos del mando")
                                        .font(f_r(13.0))
                                        .color(TEXT_DIM),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(&self.local_cfg.color_name)
                                            .font(f_sb(15.5))
                                            .color(Color32::WHITE),
                                    );
                                },
                            );
                        });
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            for (cname, rgb) in SWATCHES {
                                let selected = self.local_cfg.rgb == rgb;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let p = ui.painter();
                                let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                p.circle_filled(rect.center(), 15.5, col);
                                if selected {
                                    p.circle_stroke(
                                        rect.center(),
                                        17.0,
                                        Stroke::new(2.5_f32, Color32::from_rgb(11, 13, 20)),
                                    );
                                    p.circle_stroke(
                                        rect.center(),
                                        19.0,
                                        Stroke::new(2.0_f32, Color32::WHITE),
                                    );
                                }
                                if resp.clicked() {
                                    self.local_cfg.rgb = rgb;
                                    self.local_cfg.color_name = cname.to_string();
                                    backend.apply_dualsense(self.local_cfg.clone(), 0);
                                }
                            }
                        });
                    });

                    ui.add_space(8.0);
                }

                ps5_modal_blk(ui, |ui| {
                    ui.horizontal(|ui| {
                        ps5_small_icon_box(ui, StudioTab::Battery);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if is_xbox {
                                "Brillo del botón Xbox"
                            } else {
                                "Brillo"
                            })
                            .font(f_sb(15.5))
                            .color(TEXT_MAIN),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}%", self.local_cfg.brightness))
                                    .font(f_sb(15.5))
                                    .color(Color32::WHITE),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    let (_, ch) = vortex_slider_styled(
                        ui,
                        &mut self.local_cfg.brightness,
                        0..=100,
                        Color32::WHITE,
                        theme_ac,
                    );
                    if ch {
                        backend.apply_dualsense(self.local_cfg.clone(), 0);
                    }
                });

                if !is_xbox {
                    ui.add_space(8.0);
                    ps5_modal_blk(ui, |ui| {
                        ui.horizontal(|ui| {
                            ps5_small_icon_box(ui, StudioTab::Sticks);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("LEDs de jugador")
                                        .font(f_sb(15.5))
                                        .color(TEXT_MAIN),
                                );
                                ui.label(
                                    RichText::new("Indicador blanco bajo el touchpad")
                                        .font(f_r(13.0))
                                        .color(TEXT_DIM),
                                );
                            });
                        });
                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(Color32::from_rgb(26, 34, 54))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(4))
                            .show(ui, |ui| {
                                ui.columns(4, |cols| {
                                    for (i, (key, title, mask)) in [
                                        ("center", "Centro", [false, false, true, false, false]),
                                        ("three", "3 LEDs", [false, true, true, true, false]),
                                        ("all", "5 LEDs", [true, true, true, true, true]),
                                        ("off", "Apagado", [false, false, false, false, false]),
                                    ]
                                    .iter()
                                    .enumerate()
                                    {
                                        let act = self.local_cfg.player_leds == *key;
                                        let (rc_b, resp) = cols[i].allocate_exact_size(
                                            Vec2::new(cols[i].available_width(), 48.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            cols[i].ctx().set_cursor_icon(
                                                egui::CursorIcon::PointingHand,
                                            );
                                        }
                                        let p = cols[i].painter();
                                        if act {
                                            p.rect_filled(
                                                rc_b,
                                                CornerRadius::same(11),
                                                Color32::WHITE,
                                            );
                                        }
                                        let fg = if act {
                                            Color32::from_rgb(11, 13, 20)
                                        } else {
                                            TEXT_DIM
                                        };
                                        p.text(
                                            Pos2::new(rc_b.center().x, rc_b.top() + 16.0),
                                            egui::Align2::CENTER_CENTER,
                                            *title,
                                            f_sb(13.0),
                                            fg,
                                        );
                                        for (di, &lit) in mask.iter().enumerate() {
                                            let dx = rc_b.center().x - 14.0 + (di as f32) * 7.0;
                                            let dy = rc_b.bottom() - 12.0;
                                            if lit {
                                                p.circle_filled(Pos2::new(dx, dy), 2.3, fg);
                                            } else {
                                                p.circle_stroke(
                                                    Pos2::new(dx, dy),
                                                    2.1,
                                                    Stroke::new(1.0_f32, fg),
                                                );
                                            }
                                        }
                                        if resp.clicked() {
                                            self.local_cfg.player_leds = (*key).to_string();
                                            backend.apply_dualsense(self.local_cfg.clone(), 0);
                                        }
                                    }
                                });
                            });
                    });
                }
            }
        }
    }
}

// pinta el overlay interactivo en vivo sobre la imagen del dualsense (viewBox 0 0 370 238 de index.html line 2180)
fn paint_dualsense_live_overlay(
    p: &Painter,
    img_rect: Rect,
    cfg: &DualSenseConfig,
    lv: &DualSenseLiveInput,
) {
    let sx = img_rect.width() / 370.0;
    let sy = img_rect.height() / 238.0;
    let map = |x: f32, y: f32| Pos2::new(img_rect.left() + x * sx, img_rect.top() + y * sy);

    let [r, g, b] = cfg.rgb;
    let alpha = ((cfg.brightness as f32 / 100.0) * 210.0).clamp(0.0, 225.0) as u8;
    if alpha > 4 {
        let glow = Color32::from_rgba_unmultiplied(r, g, b, alpha / 3);
        let core = Color32::from_rgba_unmultiplied(r, g, b, alpha);
        // ranura izquierda y derecha del touchpad
        for (a, b_pt) in [(map(110.0, 15.5), map(119.8, 68.5)), (map(260.0, 15.5), map(250.2, 68.5))]
        {
            p.line_segment([a, b_pt], Stroke::new(6.5 * sx, glow));
            p.line_segment([a, b_pt], Stroke::new(2.8 * sx, core));
        }
    }

    // 5 leds blancos de jugador bajo el touchpad
    let mask = match cfg.player_leds.as_str() {
        "center" => [false, false, true, false, false],
        "three" => [false, true, true, true, false],
        "off" => [false, false, false, false, false],
        _ => [true, true, true, true, true],
    };
    for (i, &lit) in mask.iter().enumerate() {
        if lit {
            let x = 169.0 + (i as f32) * 6.9;
            let lr = Rect::from_min_size(map(x, 82.6), Vec2::new(4.4 * sx, 1.8 * sy));
            p.rect_filled(lr, 1.0, Color32::WHITE);
        }
    }

    // resaltado blanco luminoso en botones fisicos presionados
    let glow_btn = |center: Pos2, rad: f32| {
        p.circle_filled(
            center,
            rad * sx,
            Color32::from_rgba_unmultiplied(255, 255, 255, 86),
        );
        p.circle_stroke(center, rad * sx, Stroke::new(1.6_f32, Color32::WHITE));
    };
    if lv.triangle {
        glow_btn(map(300.0, 41.0), 13.5);
    }
    if lv.square {
        glow_btn(map(275.0, 67.0), 13.5);
    }
    if lv.circle {
        glow_btn(map(325.0, 67.0), 13.5);
    }
    if lv.cross {
        glow_btn(map(300.0, 93.0), 13.5);
    }
    if lv.ps {
        glow_btn(map(185.0, 116.0), 12.0);
    }
    if lv.dpad_up {
        glow_btn(map(68.0, 48.0), 10.0);
    }
    if lv.dpad_down {
        glow_btn(map(68.0, 84.0), 10.0);
    }
    if lv.dpad_left {
        glow_btn(map(50.0, 66.0), 10.0);
    }
    if lv.dpad_right {
        glow_btn(map(86.0, 66.0), 10.0);
    }
    if lv.l1 || lv.l2 > 0.15 {
        glow_btn(map(70.0, 11.0), 14.0);
    }
    if lv.r1 || lv.r2 > 0.15 {
        glow_btn(map(300.0, 11.0), 14.0);
    }

    // movimiento en vivo de sticks L3 y R3
    if lv.l3 || lv.lx.abs() > 0.08 || lv.ly.abs() > 0.08 {
        let c = map(129.0 + lv.lx * 9.0, 118.0 + lv.ly * 9.0);
        glow_btn(c, 20.0);
    }
    if lv.r3 || lv.rx.abs() > 0.08 || lv.ry.abs() > 0.08 {
        let c = map(241.0 + lv.rx * 9.0, 118.0 + lv.ry * 9.0);
        glow_btn(c, 20.0);
    }
}

fn ps5_modal_blk(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(Color32::from_rgb(19, 25, 42))
        .stroke(Stroke::new(1.0_f32, BORDER_LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(18, 15))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn ps5_seg_bar(
    ui: &mut egui::Ui,
    is_xbox: bool,
    opts: &[(i32, &str)],
    current: i32,
    mut on_pick: impl FnMut(i32),
) {
    egui::Frame::new()
        .fill(Color32::from_rgb(26, 34, 54))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.columns(opts.len(), |cols| {
                for (i, (val, lbl)) in opts.iter().enumerate() {
                    let act = current == *val;
                    let (rc, resp) = cols[i].allocate_exact_size(
                        Vec2::new(cols[i].available_width(), 42.0),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        cols[i].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if act {
                        let fill = if is_xbox {
                            Color32::from_rgb(16, 124, 16)
                        } else {
                            Color32::WHITE
                        };
                        cols[i].painter().rect_filled(rc, CornerRadius::same(11), fill);
                    }
                    let fg = if act {
                        if is_xbox {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(11, 13, 20)
                        }
                    } else {
                        TEXT_DIM
                    };
                    cols[i].painter().text(
                        rc.center(),
                        egui::Align2::CENTER_CENTER,
                        *lbl,
                        f_sb(13.5),
                        fg,
                    );
                    if resp.clicked() && !act {
                        on_pick(*val);
                    }
                }
            });
        });
}

fn ps5_seg_str_bar(
    ui: &mut egui::Ui,
    is_xbox: bool,
    opts: &[(&str, &str)],
    current: &str,
    mut on_pick: impl FnMut(&str),
) {
    egui::Frame::new()
        .fill(Color32::from_rgb(26, 34, 54))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.columns(opts.len(), |cols| {
                for (i, (val, lbl)) in opts.iter().enumerate() {
                    let act = current == *val;
                    let (rc, resp) = cols[i].allocate_exact_size(
                        Vec2::new(cols[i].available_width(), 42.0),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        cols[i].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if act {
                        let fill = if is_xbox {
                            Color32::from_rgb(16, 124, 16)
                        } else {
                            Color32::WHITE
                        };
                        cols[i].painter().rect_filled(rc, CornerRadius::same(11), fill);
                    }
                    let fg = if act {
                        if is_xbox {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(11, 13, 20)
                        }
                    } else {
                        TEXT_DIM
                    };
                    cols[i].painter().text(
                        rc.center(),
                        egui::Align2::CENTER_CENTER,
                        *lbl,
                        f_sb(13.0),
                        fg,
                    );
                    if resp.clicked() && !act {
                        on_pick(val);
                    }
                }
            });
        });
}

fn ps5_small_icon_box(ui: &mut egui::Ui, tab: StudioTab) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 12.0, Color32::from_rgb(27, 36, 57));
    paint_studio_tab_icon(ui.painter(), rect.center(), tab, TEXT_MAIN);
}

fn paint_studio_tab_icon(p: &Painter, c: Pos2, tab: StudioTab, col: Color32) {
    let st = Stroke::new(1.65_f32, col);
    match tab {
        StudioTab::Battery => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - 1.0, c.y), Vec2::new(15.0, 9.0)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x + 8.0, c.y - 2.2), Pos2::new(c.x + 8.0, c.y + 2.2)],
                st,
            );
        }
        StudioTab::Sticks => {
            p.circle_stroke(c, 7.5, st);
            p.circle_stroke(c, 2.6, st);
        }
        StudioTab::Triggers => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(10.5, 12.5)),
                3.5,
                st,
                egui::StrokeKind::Middle,
            );
        }
        StudioTab::Lighting => {
            p.circle_stroke(c, 3.4, st);
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                p.line_segment(
                    [
                        Pos2::new(c.x + 5.4 * a.cos(), c.y + 5.4 * a.sin()),
                        Pos2::new(c.x + 8.0 * a.cos(), c.y + 8.0 * a.sin()),
                    ],
                    st,
                );
            }
        }
    }
}

fn ps5_legend_chip(ui: &mut egui::Ui, key_lbl: &str, desc: &str, clickable: bool) -> bool {
    let mut clicked = false;
    let resp = ui
        .horizontal(|ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(26, 34, 54))
                .corner_radius(CornerRadius::same(99))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new(key_lbl).font(f_b(11.0)).color(Color32::WHITE));
                });
            ui.label(RichText::new(desc).font(f_r(13.0)).color(TEXT_DIM));
        })
        .response;
    if clickable {
        let hit = resp.interact(Sense::click());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        clicked = hit.clicked();
    }
    clicked
}

fn draw_stick_radar(ui: &mut egui::Ui, title: &str, x: f32, y: f32, pressed: bool) {
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).font(f_sb(12.0)).color(TEXT_DIM));
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(78.0), Sense::hover());
        let p = ui.painter_at(rect);
        let c = rect.center();
        let r = 33.0;
        p.circle_filled(c, r, BG_INSET);
        p.circle_stroke(c, r, Stroke::new(1.2_f32, BORDER_HI));
        p.line_segment(
            [Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)],
            Stroke::new(1.0_f32, BORDER_LINE),
        );
        p.line_segment(
            [Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)],
            Stroke::new(1.0_f32, BORDER_LINE),
        );
        let dot = Pos2::new(
            c.x + x.clamp(-1.0, 1.0) * (r - 6.0),
            c.y + y.clamp(-1.0, 1.0) * (r - 6.0),
        );
        let col = if pressed { OK_GREEN } else { accent() };
        p.circle_filled(dot, 6.0, col);
        p.circle_stroke(dot, 6.0, Stroke::new(1.5_f32, Color32::WHITE));
    });
}
