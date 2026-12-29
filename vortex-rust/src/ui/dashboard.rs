// pestana inicio: replica 1:1 de tab-overview en vortex-hub/index.html y style.css
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, accent_bg, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, temp_color, ACCENT_BLUE,
    BG_INSET, BORDER_HI, BORDER_LINE, ERR_RED, OK_GREEN, SURFACE_2, TEXT_DIM, TEXT_FAINT,
    TEXT_MAIN, Tone, WARN_AMBER,
};
use crate::widgets::{
    card_label, chip_pill, device_icon_box, draw_laptop_illustration, kv_row, mini_ring_gauge,
    paint_device_glyph, paint_mode_glyph, pill_badge, pill_choice_btn, secondary_btn, slim_bar,
    slim_bar_marked, sparkline, DeviceGlyph, ModeGlyph,
};

const MODES: [(&str, &str, &str, ModeGlyph); 5] = [
    ("WINDOWS", "Windows", "Por defecto", ModeGlyph::WindowsBars),
    ("ECO", "Silencioso", "Bajo consumo", ModeGlyph::Leaf),
    ("DEFAULT", "Equilibrado", "Uso y juegos", ModeGlyph::Gauge),
    ("PERFORMANCE", "Rendimiento", "Máxima potencia", ModeGlyph::Rocket),
    ("MANUAL", "Manual", "Ajuste a medida", ModeGlyph::Sliders),
];

pub enum DashNav {
    None,
    Performance,
    Audio,
    OpenGamepadModal,
}

fn clean_machine_title(mfg: &str, model: &str) -> String {
    let m = model.trim();
    if m.is_empty() {
        return String::from("VortexCore Gaming PC");
    }
    let mfg_t = mfg.trim();
    if mfg_t.is_empty() || m.to_lowercase().contains(&mfg_t.to_lowercase()) {
        m.to_string()
    } else {
        format!("{mfg_t} {m}")
    }
}

fn format_net_speed(kbs: f32) -> String {
    if kbs >= 1024.0 {
        format!("{:.2} MB/s", kbs / 1024.0)
    } else {
        format!("{kbs:.1} KB/s")
    }
}

pub fn render_dashboard(ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) -> DashNav {
    let mut nav = DashNav::None;
    let hw = &st.hw;
    let ac = accent();
    let avail = ui.available_width();
    let gap = 12.0;
    let stacked = avail < 920.0;
    let left_w = if stacked {
        avail
    } else {
        ((avail - gap) * 0.64).floor().max(480.0)
    };
    let right_w = if stacked {
        avail
    } else {
        (avail - gap - left_w - 4.0).floor().max(260.0)
    };

    let render_hero = |ui: &mut egui::Ui, nav: &mut DashNav| {
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card().tone(Tone::Hero).min_height(282.0).show(ui, |ui| {
                    // banda superior de 3 columnas sin solapamiento: info | laptop 152px con logo Vortex | temperatura derecha
                    let avail_hero = ui.available_width();
                    let laptop_w = 152.0;
                    let temp_w = 118.0;
                    let col_gap = 14.0;
                    let info_w = (avail_hero - laptop_w - temp_w - col_gap * 2.0).max(175.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        ui.allocate_ui_with_layout(
                            Vec2::new(info_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.set_min_width(info_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let mfg_tag = if hw.manufacturer.is_empty() {
                                        "SISTEMA"
                                    } else {
                                        &hw.manufacturer
                                    };
                                    ui.label(RichText::new(mfg_tag).font(f_b(11.5)).color(ac));
                                    let (dot_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter()
                                        .circle_filled(dot_r.center(), 3.3, OK_GREEN);
                                    ui.label(
                                        RichText::new("En vivo").font(f_r(11.5)).color(TEXT_DIM),
                                    );
                                });
                                ui.add_space(4.0);
                                let title = clean_machine_title(&hw.manufacturer, &hw.model);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(title).font(f_b(20.5)).color(TEXT_MAIN),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(&hw.cpu_brand).font(f_r(12.0)).color(TEXT_DIM),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {:.0} GB RAM",
                                        hw.gpu_name, hw.ram_total_gb
                                    ))
                                    .font(f_r(12.0))
                                    .color(TEXT_DIM),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let pwr_txt = match (hw.on_ac, hw.battery_pct) {
                                        (Some(true), Some(b)) => format!("Enchufado · {b}%"),
                                        (Some(false), Some(b)) => format!("Batería · {b}%"),
                                        _ => "Enchufado".into(),
                                    };
                                    chip_pill(ui, &pwr_txt);
                                    let est_cpu_w = 12.0 + (hw.cpu_usage / 100.0) * 38.0;
                                    let watts_txt = match hw.gpu_power_w {
                                        Some(gw) => format!("CPU {est_cpu_w:.0} W · GPU {gw:.0} W"),
                                        None => format!("CPU {est_cpu_w:.0} W"),
                                    };
                                    chip_pill(ui, &watts_txt);
                                });
                            },
                        );

                        ui.add_space(col_gap);

                        ui.allocate_ui_with_layout(
                            Vec2::new(laptop_w, 96.0),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.add_space(4.0);
                                draw_laptop_illustration(ui);
                            },
                        );

                        ui.add_space(col_gap);

                        ui.allocate_ui_with_layout(
                            Vec2::new(temp_w, 96.0),
                            egui::Layout::top_down(egui::Align::RIGHT),
                            |ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::TOP),
                                    |ui| {
                                        ui.label(
                                            RichText::new("TEMPERATURA CPU")
                                                .font(f_b(10.0))
                                                .color(TEXT_FAINT),
                                        );
                                    },
                                );
                                let tcol = temp_color(hw.cpu_temp);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::BOTTOM),
                                    |ui| {
                                        let num_s = hw
                                            .cpu_temp
                                            .map(|v| format!("{v:.0}"))
                                            .unwrap_or_else(|| format!("{:.0}", hw.cpu_usage));
                                        let unit_s = if hw.cpu_temp.is_some() { "°C" } else { "%" };
                                        ui.label(
                                            RichText::new(unit_s).font(f_sb(16.0)).color(TEXT_DIM),
                                        );
                                        ui.add_space(1.0);
                                        ui.label(RichText::new(num_s).font(f_b(46.0)).color(tcol));
                                    },
                                );
                            },
                        );
                    });

                    ui.add_space(10.0);
                    let (sep_r, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [sep_r.left_center(), sep_r.right_center()],
                        Stroke::new(1.0_f32, BORDER_LINE),
                    );
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(160.0, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                card_label(ui, "MODO DE ENERGÍA");
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_btn(ui, "Modo manual →") {
                                *nav = DashNav::Performance;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // 5 tarjetas oscuras de modo fieles a docs/captura-inicio.png (cero gris plomo)
                    ui.columns(5, |cols| {
                        for (i, (pid, name, desc, glyph)) in MODES.iter().enumerate() {
                            let active = st.current_profile == *pid
                                || (*pid == "DEFAULT" && st.current_profile == "SILENT");
                            let desired = Vec2::new(cols[i].available_width(), 72.0);
                            let (rect, resp) = cols[i].allocate_exact_size(desired, Sense::click());
                            if resp.hovered() {
                                cols[i].ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let p = cols[i].painter();
                            let fill = if active {
                                accent_bg()
                            } else if resp.hovered() {
                                SURFACE_2
                            } else {
                                Color32::from_rgb(10, 15, 27)
                            };
                            p.rect_filled(rect, CornerRadius::same(13), fill);
                            p.rect_stroke(
                                rect,
                                CornerRadius::same(13),
                                Stroke::new(
                                    if active { 1.5_f32 } else { 1.0_f32 },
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
                            let ic_col = if active { ac } else { TEXT_DIM };
                            paint_mode_glyph(
                                p,
                                Pos2::new(rect.center().x, rect.top() + 18.0),
                                *glyph,
                                ic_col,
                            );
                            p.text(
                                Pos2::new(rect.center().x, rect.top() + 39.5),
                                egui::Align2::CENTER_CENTER,
                                *name,
                                f_b(12.5),
                                Color32::WHITE,
                            );
                            p.text(
                                Pos2::new(rect.center().x, rect.top() + 55.5),
                                egui::Align2::CENTER_CENTER,
                                *desc,
                                f_r(10.5),
                                if active { ac } else { TEXT_DIM },
                            );
                            if resp.clicked() {
                                if *pid == "MANUAL" {
                                    *nav = DashNav::Performance;
                                } else {
                                    backend.set_profile(pid);
                                }
                            }
                        }
                    });
                });
            },
        );
    };

    let render_periph = |ui: &mut egui::Ui, nav: &mut DashNav| {
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card().tone(Tone::Violet).min_height(282.0).show(ui, |ui| {
                    let dev_count = 1
                        + usize::from(st.gamepad.dualsense_connected)
                        + hw.usb_peripherals.len();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Periféricos").font(f_b(14.0)).color(TEXT_DIM));
                        ui.add_space(6.0);
                        pill_badge(ui, &dev_count.to_string(), TEXT_DIM);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_btn(ui, "Audio →") {
                                *nav = DashNav::Audio;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .id_salt("periph_scroll")
                        .max_height(240.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            // 1. bateria del equipo
                            dev_card_row(
                                ui,
                                DeviceGlyph::Plug,
                                ac,
                                &{
                                    let short_m = hw
                                        .model
                                        .replace("by HP Gaming Laptop ", "")
                                        .replace("Gaming Laptop ", "");
                                    if short_m.trim().is_empty() {
                                        String::from("Batería del equipo")
                                    } else {
                                        format!("Batería {} ({})", hw.manufacturer, short_m.trim())
                                    }
                                },
                                &match (hw.on_ac, hw.battery_pct) {
                                    (Some(true), Some(b)) => format!("{b}% · Cargando (AC)"),
                                    (Some(false), Some(b)) => format!("{b}% · Usando batería"),
                                    _ => String::from("Alimentación AC directa"),
                                },
                                hw.battery_pct,
                                false,
                            );
                            ui.add_space(5.0);

                            // 2. mando sony dualsense (clic abre #gamepad-studio-modal igual que index.html)
                            let ds_sub = if st.gamepad.dualsense_connected {
                                format!(
                                    "{} · {}",
                                    st.gamepad.connection_type, st.gamepad.emulated_as
                                )
                            } else {
                                String::from("Bluetooth / USB · clic para configurar")
                            };
                            if dev_card_row(
                                ui,
                                DeviceGlyph::Gamepad,
                                if st.gamepad.dualsense_connected { ac } else { TEXT_DIM },
                                "Mando Sony DualSense",
                                &ds_sub,
                                st.gamepad.battery_pct,
                                true,
                            ) {
                                *nav = DashNav::OpenGamepadModal;
                            }
                            ui.add_space(5.0);

                            // 3. auriculares bluetooth / mouse / teclado usb detectados en vivo
                            if hw.usb_peripherals.is_empty() {
                                let nm = if st.audio_device_name.is_empty() {
                                    "Salida de Audio Principal"
                                } else {
                                    &st.audio_device_name
                                };
                                if dev_card_row(
                                    ui,
                                    DeviceGlyph::Headphones,
                                    ac,
                                    nm,
                                    &format!(
                                        "Volumen {}% · EQ {}",
                                        st.master_vol, st.active_eq_preset
                                    ),
                                    None,
                                    true,
                                ) {
                                    *nav = DashNav::Audio;
                                }
                            } else {
                                for pdev in &hw.usb_peripherals {
                                    let glyph = match pdev.kind.as_str() {
                                        "headphone" => DeviceGlyph::Headphones,
                                        "mouse" => DeviceGlyph::Mouse,
                                        "gamepad" => DeviceGlyph::Gamepad,
                                        _ => DeviceGlyph::Keyboard,
                                    };
                                    let clicked = dev_card_row(
                                        ui,
                                        glyph,
                                        ac,
                                        &pdev.name,
                                        &pdev.subtitle,
                                        pdev.battery_pct,
                                        pdev.kind == "headphone" || pdev.kind == "gamepad",
                                    );
                                    if clicked {
                                        if pdev.kind == "gamepad" {
                                            *nav = DashNav::OpenGamepadModal;
                                        } else if pdev.kind == "headphone" {
                                            *nav = DashNav::Audio;
                                        }
                                    }
                                    ui.add_space(5.0);
                                }
                            }
                        });
                });
            },
        );
    };

    if stacked {
        render_hero(ui, &mut nav);
        ui.add_space(gap);
        render_periph(ui, &mut nav);
    } else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            render_hero(ui, &mut nav);
            ui.add_space(gap);
            render_periph(ui, &mut nav);
        });
    }

    ui.add_space(12.0);

    // fila 2: 4 tarjetas bento-metric (gpu, cpu, memoria & disco, ventilador) con anillos 74x74
    ui.columns(4, |cols| {
        // 1. graficos (bento-gpu)
        card().tone(Tone::Navy).min_height(242.0).show(&mut cols[0], |ui| {
            let gu = hw.gpu_usage.unwrap_or(0.0);
            let tcol = temp_color(hw.gpu_temp);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    card_label(ui, "GRÁFICOS");
                    ui.label(RichText::new("GPU").font(f_sb(14.0)).color(TEXT_DIM));
                    ui.horizontal(|ui| {
                        let gt_num = hw
                            .gpu_temp
                            .map(|v| format!("{v:.0}"))
                            .unwrap_or_else(|| "--".into());
                        ui.label(RichText::new(gt_num).font(f_b(28.0)).color(Color32::WHITE));
                        if hw.gpu_temp.is_some() {
                            ui.add_space(-3.0);
                            ui.label(RichText::new("°C").font(f_sb(13.5)).color(TEXT_DIM));
                        }
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    mini_ring_gauge(ui, gu, tcol);
                });
            });
            ui.add_space(3.0);
            sparkline(ui, &st.gpu_history, tcol, 26.0);
            ui.add_space(5.0);
            let clk = hw
                .gpu_clock_mhz
                .map(|c| format!("{c:.0} MHz"))
                .unwrap_or_else(|| "--".into());
            kv_row(ui, "Frecuencia", &clk, TEXT_MAIN);
            slim_bar_marked(
                ui,
                (hw.gpu_clock_mhz.unwrap_or(0.0) / 2600.0) * 100.0,
                ac,
                Some((0.62, "Base")),
            );
            metric_kv_divider(ui);
            let mclk = hw
                .gpu_mem_clock_mhz
                .map(|c| format!("{c:.0} MHz"))
                .unwrap_or_else(|| "--".into());
            kv_row(ui, "VRAM Clock", &mclk, TEXT_MAIN);
            let gp = hw
                .gpu_power_w
                .map(|w| format!("{w:.1} W"))
                .unwrap_or_else(|| "--".into());
            kv_row(ui, "Potencia GPU", &gp, TEXT_MAIN);
        });

        // 2. procesador (bento-cpu)
        card().tone(Tone::Navy).min_height(242.0).show(&mut cols[1], |ui| {
            let tcol = temp_color(hw.cpu_temp);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    card_label(ui, "PROCESADOR");
                    ui.label(RichText::new("CPU").font(f_sb(14.0)).color(TEXT_DIM));
                    ui.label(
                        RichText::new(format!("{} MHz", hw.cpu_freq_mhz))
                            .font(f_b(25.0))
                            .color(Color32::WHITE),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    mini_ring_gauge(ui, hw.cpu_usage, tcol);
                });
            });
            ui.add_space(3.0);
            sparkline(ui, &st.cpu_history, tcol, 26.0);
            ui.add_space(5.0);
            kv_row(
                ui,
                "Reloj Boost",
                &format!("{:.2} GHz", hw.cpu_freq_mhz as f32 / 1000.0),
                TEXT_MAIN,
            );
            slim_bar(ui, (hw.cpu_freq_mhz as f32 / 5200.0) * 100.0, ac);
            ui.add_space(10.0);
            metric_kv_divider(ui);
            kv_row(
                ui,
                "Núcleos / Hilos",
                &format!(
                    "{} / {}",
                    hw.physical_cores.unwrap_or(hw.core_count),
                    hw.core_count
                ),
                TEXT_MAIN,
            );
            let st_txt = if hw.cpu_temp.unwrap_or(55.0) >= 85.0 {
                "Caliente"
            } else {
                "Normal"
            };
            let st_col = if st_txt == "Normal" {
                OK_GREEN
            } else {
                WARN_AMBER
            };
            kv_row(ui, "Estado", st_txt, st_col);
        });

        // 3. sistema (bento-ram)
        card().tone(Tone::Navy).min_height(242.0).show(&mut cols[2], |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    card_label(ui, "SISTEMA");
                    ui.label(
                        RichText::new("Memoria & Disco")
                            .font(f_sb(14.0))
                            .color(TEXT_DIM),
                    );
                    ui.label(
                        RichText::new(format!("{:.1} / {:.1} GB", hw.ram_used_gb, hw.ram_total_gb))
                            .font(f_b(23.5))
                            .color(Color32::WHITE),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    mini_ring_gauge(ui, hw.ram_pct, OK_GREEN);
                });
            });
            ui.add_space(8.0);
            let free_ram = (hw.ram_total_gb - hw.ram_used_gb).max(0.0);
            kv_row(
                ui,
                "RAM en uso / libre",
                &format!("{:.1} / {free_ram:.1} GB", hw.ram_used_gb),
                TEXT_MAIN,
            );
            slim_bar(ui, hw.ram_pct, OK_GREEN);
            ui.add_space(7.0);
            if let Some(d) = hw.disks.first() {
                let dpct = if d.total_gb > 0.0 {
                    (d.used_gb / d.total_gb) * 100.0
                } else {
                    0.0
                };
                kv_row(
                    ui,
                    "Almacenamiento",
                    &format!("{:.0} / {:.0} GB", d.used_gb, d.total_gb),
                    TEXT_MAIN,
                );
                slim_bar(ui, dpct, ac);
            }
            ui.add_space(6.0);
            metric_kv_divider(ui);
            kv_row(ui, "Procesos activos", &hw.process_count.to_string(), TEXT_MAIN);
            kv_row(ui, "RAM libre real", &format!("{free_ram:.1} GB"), TEXT_MAIN);
        });

        // 4. refrigeracion (bento-fan)
        card().tone(Tone::Navy).min_height(242.0).show(&mut cols[3], |ui| {
            let f1 = hw.fan1_rpm;
            let f2 = hw.fan2_rpm;
            let is_turbo = hw.fan_mode.contains("TURBO");
            let fan_pct = if let Some(rpm) = f1 {
                ((rpm as f32 / 5600.0) * 100.0).clamp(0.0, 100.0)
            } else if is_turbo {
                100.0
            } else {
                hw.gpu_fan_pct.unwrap_or(42) as f32
            };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    card_label(ui, "REFRIGERACIÓN");
                    ui.label(RichText::new("Ventilador").font(f_sb(14.0)).color(TEXT_DIM));
                    if let Some(rpm) = f1 {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(rpm.to_string())
                                    .font(f_b(25.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(-2.0);
                            ui.label(RichText::new("RPM").font(f_sb(12.0)).color(TEXT_DIM));
                        });
                    } else {
                        ui.label(
                            RichText::new(if is_turbo { "Máximo" } else { "Automático" })
                                .font(f_b(22.5))
                                .color(Color32::WHITE),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    mini_ring_gauge(ui, fan_pct, ac);
                });
            });
            ui.add_space(8.0);
            let f1_lbl = f1
                .map(|r| format!("{r} RPM"))
                .unwrap_or_else(|| hw.fan_mode.clone());
            kv_row(ui, "Ventilador CPU", &f1_lbl, TEXT_MAIN);
            slim_bar(ui, fan_pct, ac);
            ui.add_space(7.0);
            let f2_pct = f2
                .map(|r| ((r as f32 / 5600.0) * 100.0).clamp(0.0, 100.0))
                .unwrap_or(fan_pct * 0.85);
            let f2_lbl = f2
                .map(|r| format!("{r} RPM"))
                .unwrap_or_else(|| if is_turbo { "100%".into() } else { "Auto".into() });
            kv_row(ui, "Ventilador GPU", &f2_lbl, TEXT_MAIN);
            slim_bar(ui, f2_pct, ACCENT_BLUE);
            metric_kv_divider(ui);
            kv_row(
                ui,
                "Curva",
                if is_turbo { "Turbina 100%" } else { "Automática" },
                TEXT_MAIN,
            );
            ui.add_space(3.0);
            ui.columns(2, |fcols| {
                let w0 = fcols[0].available_width();
                if pill_choice_btn(&mut fcols[0], "Máximo", is_turbo, w0) {
                    backend.set_fan_mode("max");
                }
                let w1 = fcols[1].available_width();
                if pill_choice_btn(&mut fcols[1], "Automático", !is_turbo, w1) {
                    backend.set_fan_mode("auto");
                }
            });
        });
    });

    ui.add_space(12.0);

    // fila 3: vc-deep-monitor-grid (1.45fr nucleos del procesador + 1fr red completa)
    let left3_w = ((avail - gap) * 0.592).max(420.0);
    let right3_w = (avail - gap - left3_w).max(260.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(left3_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card().tone(Tone::Navy).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                        paint_device_glyph(ui.painter(), ic_r.center(), DeviceGlyph::CpuChip, ac);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Núcleos del procesador")
                                    .font(f_b(14.5))
                                    .color(TEXT_MAIN),
                            );
                            ui.label(
                                RichText::new(
                                    "Uso lógico en tiempo real por hilo y sensores térmicos disponibles",
                                )
                                .font(f_r(11.5))
                                .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let phys = hw.physical_cores.unwrap_or(hw.core_count);
                            pill_badge(
                                ui,
                                &format!("{phys} núcleos · {} hilos", hw.core_count),
                                ac,
                            );
                        });
                    });
                    metric_kv_divider(ui);
                    ui.add_space(4.0);

                    let cols_n = 5usize;
                    let tile_gap = 8.0;
                    let tile_w = ((ui.available_width() - tile_gap * (cols_n as f32 - 1.0))
                        / cols_n as f32)
                        .max(82.0);
                    let show_cores = hw.per_core.len().min(20);
                    let base_temp = hw.cpu_temp;
                    for row_start in (0..show_cores).step_by(cols_n) {
                        ui.horizontal(|ui| {
                            for idx in row_start..(row_start + cols_n).min(show_cores) {
                                let usage = hw.per_core[idx];
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(tile_w, 48.0),
                                    Sense::hover(),
                                );
                                let p = ui.painter_at(rect);
                                let bcol = if usage >= 85.0 {
                                    ERR_RED
                                } else if usage >= 65.0 {
                                    WARN_AMBER
                                } else {
                                    ac
                                };
                                let border_col = if usage >= 85.0 {
                                    blend_dark(BORDER_LINE, ERR_RED, 0.45)
                                } else if usage >= 65.0 {
                                    blend_dark(BORDER_LINE, WARN_AMBER, 0.40)
                                } else {
                                    Color32::from_rgb(22, 32, 52)
                                };
                                p.rect_filled(rect, 8.0, BG_INSET);
                                p.rect_stroke(
                                    rect,
                                    8.0,
                                    Stroke::new(1.0_f32, border_col),
                                    egui::StrokeKind::Inside,
                                );
                                p.text(
                                    Pos2::new(rect.left() + 9.0, rect.top() + 14.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("CPU {idx}"),
                                    f_mb(10.5),
                                    TEXT_DIM,
                                );
                                if let Some(bt) = base_temp {
                                    let est_t = (bt - 2.0 + (usage * 0.05)).round() as i32;
                                    p.text(
                                        Pos2::new(rect.right() - 9.0, rect.top() + 14.0),
                                        egui::Align2::RIGHT_CENTER,
                                        format!("{est_t} °C"),
                                        f_mb(10.5),
                                        TEXT_MAIN,
                                    );
                                }
                                let bar_w = (rect.width() - 50.0).max(22.0);
                                let bar_bg = Rect::from_min_size(
                                    Pos2::new(rect.left() + 9.0, rect.bottom() - 14.0),
                                    Vec2::new(bar_w, 4.8),
                                );
                                p.rect_filled(bar_bg, 2.4, Color32::from_rgb(20, 29, 46));
                                let fw = (bar_w * (usage / 100.0).clamp(0.0, 1.0)).max(2.5);
                                p.rect_filled(
                                    Rect::from_min_size(bar_bg.min, Vec2::new(fw, 4.8)),
                                    2.4,
                                    bcol,
                                );
                                p.text(
                                    Pos2::new(rect.right() - 9.0, rect.bottom() - 12.0),
                                    egui::Align2::RIGHT_CENTER,
                                    format!("{usage:.0}%"),
                                    f_mb(11.0),
                                    TEXT_MAIN,
                                );
                            }
                        });
                        ui.add_space(6.0);
                    }

                    // desplegable .cpu-tz-details identico a index.html line 463
                    ui.add_space(2.0);
                    egui::CollapsingHeader::new(
                        RichText::new("Ver detalle de sensores por núcleo")
                            .font(f_sb(11.5))
                            .color(TEXT_DIM),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Zonas térmicas:")
                                    .font(f_sb(11.0))
                                    .color(TEXT_DIM),
                            );
                            let pkg = hw
                                .cpu_temp
                                .map(|t| format!("CPU Package: {t:.0} °C"))
                                .unwrap_or_else(|| "CPU Package: ACPI".into());
                            chip_pill(ui, &pkg);
                            if let Some(gt) = hw.gpu_temp {
                                chip_pill(ui, &format!("GPU Core: {gt:.0} °C"));
                            }
                            chip_pill(ui, &format!("Modo ventilación: {}", hw.fan_mode));
                        });
                    });
                });
            },
        );

        ui.add_space(gap);

        // tarjeta de red completa identica a index.html lines 473-513
        ui.allocate_ui_with_layout(
            Vec2::new(right3_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card().tone(Tone::Navy).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                        paint_device_glyph(ui.painter(), ic_r.center(), DeviceGlyph::Globe, ac);
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Red").font(f_b(14.5)).color(TEXT_MAIN));
                            ui.label(
                                RichText::new(
                                    "Qué está usando tu conexión y cómo llega el ping a tu juego",
                                )
                                .font(f_r(11.5))
                                .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    let short_iface = hw
                        .net_iface
                        .split('-')
                        .next()
                        .unwrap_or(&hw.net_iface)
                        .trim();
                    pill_badge(
                        ui,
                        if short_iface.is_empty() {
                            "Adaptador activo"
                        } else {
                            short_iface
                        },
                        ac,
                    );
                    metric_kv_divider(ui);
                    ui.add_space(4.0);

                    // 3 mosaicos .net-summary
                    ui.columns(3, |ncols| {
                        inset_box().show(&mut ncols[0], |ui| {
                            ui.label(RichText::new("↓ Descarga").font(f_r(10.5)).color(TEXT_DIM));
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format_net_speed(hw.net_rx_kbs))
                                    .font(f_b(14.0))
                                    .color(TEXT_MAIN),
                            );
                        });
                        inset_box().show(&mut ncols[1], |ui| {
                            ui.label(RichText::new("↑ Subida").font(f_r(10.5)).color(TEXT_DIM));
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format_net_speed(hw.net_tx_kbs))
                                    .font(f_b(14.0))
                                    .color(TEXT_MAIN),
                            );
                        });
                        inset_box().show(&mut ncols[2], |ui| {
                            ui.label(
                                RichText::new("Ping a internet")
                                    .font(f_r(10.5))
                                    .color(TEXT_DIM),
                            );
                            ui.add_space(2.0);
                            let (ping_lbl, pcol) = match hw.net_ping_ms {
                                Some(ms) if ms <= 45 => (format!("{ms} ms"), OK_GREEN),
                                Some(ms) if ms <= 95 => (format!("{ms} ms"), WARN_AMBER),
                                Some(ms) => (format!("{ms} ms"), ERR_RED),
                                None => ("N/D".into(), TEXT_DIM),
                            };
                            ui.label(RichText::new(ping_lbl).font(f_b(14.0)).color(pcol));
                        });
                    });

                    ui.add_space(10.0);

                    // seccion 1: Ping a tu juego
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Ping a tu juego").font(f_sb(12.0)).color(TEXT_MAIN));
                    });
                    ui.add_space(3.0);
                    inset_box().show(ui, |ui| {
                        if st.fps_snap.fg_is_game && !st.fps_snap.fg_exe.is_empty() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&st.fps_snap.fg_exe)
                                        .font(f_b(12.0))
                                        .color(TEXT_MAIN),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let pl = hw
                                            .net_ping_ms
                                            .map(|m| format!("~{m} ms"))
                                            .unwrap_or_else(|| "Activo".into());
                                        pill_badge(ui, &pl, OK_GREEN);
                                    },
                                );
                            });
                        } else {
                            ui.label(
                                RichText::new(
                                    "Abre un juego en línea y aquí verás el ping real a su servidor.",
                                )
                                .font(f_r(11.0))
                                .color(TEXT_DIM),
                            );
                        }
                    });

                    ui.add_space(8.0);

                    // seccion 2: Apps activas + optimizacion dns/tcp
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Apps principales activas")
                                .font(f_sb(12.0))
                                .color(TEXT_MAIN),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_btn(ui, "Optimizar DNS y TCP") {
                                backend.boost_network();
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for pr in hw.top_procs.iter().take(3) {
                            chip_pill(ui, &format!("{} ({:.0} MB)", pr.name, pr.mb));
                        }
                    });
                });
            },
        );
    });

    nav
}

fn metric_kv_divider(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, BORDER_LINE));
    ui.add_space(4.0);
}

fn dev_card_row(
    ui: &mut egui::Ui,
    glyph: DeviceGlyph,
    ic_col: Color32,
    name: &str,
    status: &str,
    bat_pct: Option<u8>,
    clickable: bool,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 50.0);
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    if clickable && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let p = ui.painter();
    let hovered = resp.hovered();
    p.rect_filled(
        rect,
        CornerRadius::same(13),
        if hovered { SURFACE_2 } else { BG_INSET },
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(
            1.0_f32,
            if hovered {
                BORDER_HI
            } else {
                Color32::from_rgb(23, 33, 52)
            },
        ),
        egui::StrokeKind::Inside,
    );

    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(10.0, 5.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    device_icon_box(&mut row_ui, glyph, ic_col);
    row_ui.add_space(4.0);
    let max_txt_w = (row_ui.available_width() - if bat_pct.is_some() { 52.0 } else { 8.0 }).max(80.0);
    row_ui.allocate_ui_with_layout(
        Vec2::new(max_txt_w, 38.0),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(
                egui::Label::new(RichText::new(name).font(f_b(12.5)).color(TEXT_MAIN)).truncate(),
            );
            ui.add(
                egui::Label::new(RichText::new(status).font(f_r(11.0)).color(TEXT_DIM)).truncate(),
            );
        },
    );

    if let Some(bp) = bat_pct {
        let p = ui.painter();
        let bcol = if bp <= 15 {
            ERR_RED
        } else if bp <= 30 {
            WARN_AMBER
        } else {
            OK_GREEN
        };
        let rx = rect.right() - 12.0;
        let cy = rect.center().y;
        p.text(
            Pos2::new(rx, cy - 6.0),
            egui::Align2::RIGHT_CENTER,
            format!("{bp}%"),
            f_b(11.5),
            bcol,
        );
        let bar_r = Rect::from_min_size(Pos2::new(rx - 36.0, cy + 4.0), Vec2::new(36.0, 4.0));
        p.rect_filled(bar_r, 2.0, Color32::from_rgb(20, 29, 46));
        let fw = (36.0 * (bp as f32 / 100.0).clamp(0.0, 1.0)).max(2.0);
        p.rect_filled(
            Rect::from_min_size(bar_r.min, Vec2::new(fw, 4.0)),
            2.0,
            bcol,
        );
    }

    clickable && resp.clicked()
}
