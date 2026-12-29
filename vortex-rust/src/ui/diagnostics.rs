// pestana diagnostico: replica 1:1 de tab-intelligence en vortex-hub/index.html (hero salud + grid 2x2 + salud bateria + ssd/ventiladores + top procesos con barra proporcional)
use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, ACCENT_BLUE, BG_INSET, BORDER_LINE,
    ERR_RED, OK_GREEN, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, Tone, WARN_AMBER,
};
use crate::widgets::{
    big_health_ring, icon_box, pill_badge, primary_btn, secondary_btn, slim_bar, NavIcon,
};

pub fn render_diagnostics(ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
    let hw = &st.hw;
    let ac = accent();
    let ring_col = if hw.health_score >= 85 {
        OK_GREEN
    } else if hw.health_score >= 70 {
        WARN_AMBER
    } else {
        ERR_RED
    };

    // 1. diag-hero (.diag-ring 120px + acciones ps5)
    card().tone(Tone::Hero).pad(22).show(ui, |ui| {
        ui.horizontal(|ui| {
            big_health_ring(ui, hw.health_score, ring_col);
            ui.add_space(18.0);
            ui.vertical(|ui| {
                pill_badge(ui, &format!("Condición: {}", hw.health_status), ring_col);
                ui.add_space(5.0);
                ui.label(
                    RichText::new("Estado del equipo")
                        .font(f_b(20.5))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new(
                        "Revisa temperaturas, memoria, batería, discos y ventiladores en vivo y aplica ajustes seguros en un clic.",
                    )
                    .font(f_r(12.5))
                    .color(TEXT_DIM),
                );
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_btn(ui, "Analizar y optimizar ahora") {
                        backend.clean_ram();
                        backend.boost_network();
                    }
                    if secondary_btn(ui, "Liberar memoria en espera") {
                        backend.clean_ram();
                    }
                    if secondary_btn(ui, "Optimizar DNS y TCP") {
                        backend.boost_network();
                    }
                });
            });
        });
    });

    ui.add_space(12.0);

    // 2. cuadricula 2x2 .intel-grid (cpu, gpu, ram, ventiladores)
    ui.columns(2, |cols| {
        card().show(&mut cols[0], |ui| {
            let ct = hw.cpu_temp.unwrap_or(52.0);
            let (lbl, col) = if ct >= 86.0 {
                ("Alta", ERR_RED)
            } else if ct >= 75.0 {
                ("Templada", WARN_AMBER)
            } else {
                ("Normal", OK_GREEN)
            };
            ui.horizontal(|ui| {
                icon_box(ui, NavIcon::Diag, col);
                ui.label(
                    RichText::new("Temperatura de la CPU")
                        .font(f_sb(14.0))
                        .color(TEXT_MAIN),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, lbl, col);
                });
            });
            ui.add_space(6.0);
            let desc = match hw.cpu_temp {
                Some(t) => format!(
                    "El procesador trabaja a {t:.0} °C con {:.0}% de carga a {} MHz.",
                    hw.cpu_usage, hw.cpu_freq_mhz
                ),
                None => format!(
                    "Carga actual de {:.0}% a {} MHz.",
                    hw.cpu_usage, hw.cpu_freq_mhz
                ),
            };
            ui.label(RichText::new(desc).font(f_r(12.5)).color(TEXT_DIM));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Normal por debajo de 85 °C · crítica desde 95 °C")
                    .font(f_r(11.0))
                    .color(TEXT_FAINT),
            );
        });

        card().show(&mut cols[1], |ui| {
            let gt = hw.gpu_temp.unwrap_or(46.0);
            let (lbl, col) = if gt >= 83.0 {
                ("Caliente", ERR_RED)
            } else if gt >= 72.0 {
                ("Activa", WARN_AMBER)
            } else {
                ("Óptima", OK_GREEN)
            };
            ui.horizontal(|ui| {
                icon_box(ui, NavIcon::Display, ac);
                ui.label(
                    RichText::new("Tarjeta gráfica")
                        .font(f_sb(14.0))
                        .color(TEXT_MAIN),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, lbl, col);
                });
            });
            ui.add_space(6.0);
            let desc = format!(
                "{} · {} · Uso {:.0}%",
                hw.gpu_name,
                hw.gpu_temp
                    .map(|t| format!("{t:.0} °C"))
                    .unwrap_or_else(|| "En reposo".into()),
                hw.gpu_usage.unwrap_or(0.0)
            );
            ui.label(RichText::new(desc).font(f_r(12.5)).color(TEXT_DIM));
            ui.add_space(4.0);
            let meta = match (hw.gpu_vram_used_mb, hw.gpu_vram_total_mb, hw.gpu_power_w) {
                (Some(u), Some(t), Some(w)) => format!(
                    "VRAM {:.1} / {:.0} GB · Consumo {w:.1} W",
                    u / 1024.0,
                    t / 1024.0
                ),
                _ => String::from("Telemetría gráfica activa"),
            };
            ui.label(RichText::new(meta).font(f_r(11.0)).color(TEXT_FAINT));
        });
    });

    ui.add_space(12.0);

    ui.columns(2, |cols| {
        card().show(&mut cols[0], |ui| {
            let (lbl, col) = if hw.ram_pct >= 85.0 {
                ("Saturada", WARN_AMBER)
            } else {
                ("Fluida", OK_GREEN)
            };
            ui.horizontal(|ui| {
                icon_box(ui, NavIcon::Cleanup, ACCENT_BLUE);
                ui.label(RichText::new("Memoria RAM").font(f_sb(14.0)).color(TEXT_MAIN));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, lbl, col);
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "{:.1} GB en uso de {:.1} GB totales ({:.0}% ocupado).",
                    hw.ram_used_gb, hw.ram_total_gb, hw.ram_pct
                ))
                .font(f_r(12.5))
                .color(TEXT_DIM),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("{} procesos activos en Windows", hw.process_count))
                    .font(f_r(11.0))
                    .color(TEXT_FAINT),
            );
        });

        card().show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                icon_box(ui, NavIcon::Perf, ac);
                ui.label(
                    RichText::new("Ventiladores")
                        .font(f_sb(14.0))
                        .color(TEXT_MAIN),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, &hw.fan_mode, ac);
                });
            });
            ui.add_space(6.0);
            let rpm_desc = match (hw.fan1_rpm, hw.fan2_rpm) {
                (Some(f1), Some(f2)) => format!("CPU Fan: {f1} RPM · GPU Fan: {f2} RPM"),
                (Some(f1), None) => format!("Ventilador principal: {f1} RPM"),
                _ => format!("Control gobernado por firmware BIOS ({})", hw.fan_mode),
            };
            ui.label(RichText::new(rpm_desc).font(f_r(12.5)).color(TEXT_DIM));
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Perfil térmico actual: {}", st.current_profile))
                    .font(f_r(11.0))
                    .color(TEXT_FAINT),
            );
        });
    });

    ui.add_space(12.0);

    // 3. salud real de la bateria (.battery-health-card de index.html line 601: wear level, mWh reales vs fabrica, ciclos, voltaje y tasa)
    card().show(ui, |ui| {
        let bh = &hw.battery_health;
        let on_ac = hw.on_ac.unwrap_or(true);
        let cond_col = if !bh.present {
            TEXT_DIM
        } else if bh.health_pct >= 80.0 {
            OK_GREEN
        } else if bh.health_pct >= 60.0 {
            WARN_AMBER
        } else {
            ERR_RED
        };
        ui.horizontal(|ui| {
            icon_box(ui, NavIcon::Startup, cond_col);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Salud real de la batería")
                        .font(f_b(14.5))
                        .color(TEXT_MAIN),
                );
                let sub = if bh.present {
                    let mut parts = Vec::new();
                    if !bh.manufacturer.is_empty() {
                        parts.push(format!("OEM {}", bh.manufacturer));
                    }
                    if !bh.chemistry.is_empty() {
                        parts.push(format!("Química {}", bh.chemistry));
                    }
                    if let Some(v) = bh.voltage_mv {
                        parts.push(format!("Voltaje {:.2} V", v as f32 / 1000.0));
                    }
                    if let Some(r) = bh.rate_mw
                        && r != 0
                    {
                        parts.push(format!("Tasa {:+.1} W", r as f32 / 1000.0));
                    }
                    if parts.is_empty() {
                        String::from("Desgaste y capacidad real informados por el firmware ACPI de Windows")
                    } else {
                        format!(
                            "Firmware ACPI de Windows · {}",
                            parts.join(" · ")
                        )
                    }
                } else {
                    String::from("Desgaste y capacidad real informados por el firmware ACPI de Windows")
                };
                ui.label(RichText::new(sub).font(f_r(11.5)).color(TEXT_DIM));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_btn(ui, "⟳ Actualizar") {
                    backend.refresh_battery_health();
                }
                let pill_txt = if bh.present {
                    bh.condition.as_str()
                } else if on_ac {
                    "Conectado a CA"
                } else {
                    "Consultando ACPI..."
                };
                pill_badge(ui, pill_txt, cond_col);
            });
        });
        ui.add_space(10.0);

        if bh.present {
            ui.columns(4, |cols| {
                let cyc_txt = bh
                    .cycle_count
                    .map(|c| format!("{c} ciclos"))
                    .unwrap_or_else(|| "N/D".into());
                let cap_txt = format!(
                    "{} / {} mWh",
                    bh.full_charged_capacity_fmt(),
                    bh.design_capacity_fmt()
                );
                for (i, (lbl, val, vcol)) in [
                    ("Salud actual", format!("{:.1}%", bh.health_pct), cond_col),
                    (
                        "Desgaste (Wear Level)",
                        format!("{:.1}%", bh.wear_pct),
                        if bh.wear_pct >= 40.0 {
                            ERR_RED
                        } else if bh.wear_pct >= 20.0 {
                            WARN_AMBER
                        } else {
                            TEXT_MAIN
                        },
                    ),
                    ("Ciclos de carga", cyc_txt, TEXT_MAIN),
                    ("Capacidad real / fábrica", cap_txt, TEXT_MAIN),
                ]
                .into_iter()
                .enumerate()
                {
                    inset_box().show(&mut cols[i], |ui| {
                        ui.label(RichText::new(lbl).font(f_r(11.0)).color(TEXT_FAINT));
                        ui.add_space(2.0);
                        ui.label(RichText::new(val).font(f_b(14.0)).color(vcol));
                    });
                }
            });
            ui.add_space(10.0);
            slim_bar(ui, bh.health_pct, cond_col);
        } else {
            let bat_pct = hw.battery_pct.unwrap_or(100);
            ui.label(
                RichText::new(format!(
                    "Carga actual del sistema: {bat_pct}% ({})",
                    if on_ac { "Corriente CA" } else { "Batería" }
                ))
                .font(f_r(12.0))
                .color(TEXT_DIM),
            );
        }
    });

    ui.add_space(12.0);

    // 4. unidades ssd / nvme + diagnostico de ventiladores bios
    ui.columns(2, |cols| {
        card().show(&mut cols[0], |ui| {
            ui.label(
                RichText::new("Salud y espacio en unidades SSD / NVMe")
                    .font(f_b(14.5))
                    .color(TEXT_MAIN),
            );
            ui.label(
                RichText::new("Capacidad activa y margen libre recomendado para swap y shaders")
                    .font(f_r(11.5))
                    .color(TEXT_DIM),
            );
            ui.add_space(10.0);
            for d in &hw.disks {
                let pct = if d.total_gb > 0.0 {
                    (d.used_gb / d.total_gb) * 100.0
                } else {
                    0.0
                };
                inset_box().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let title = if d.name.is_empty() {
                            format!("Unidad local ({})", d.mount)
                        } else {
                            format!("{} ({})", d.name, d.mount)
                        };
                        ui.label(RichText::new(title).font(f_sb(12.5)).color(TEXT_MAIN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{:.0} / {:.0} GB ({pct:.0}%)",
                                    d.used_gb, d.total_gb
                                ))
                                .font(f_mb(11.5))
                                .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    slim_bar(ui, pct, if pct > 88.0 { WARN_AMBER } else { OK_GREEN });
                });
                ui.add_space(6.0);
            }
        });

        card().show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Diagnóstico de refrigeración BIOS")
                            .font(f_b(14.5))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new("Canal WMI hpqBIntM y control directo de turbinas")
                            .font(f_r(11.5))
                            .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_btn(ui, "Probar Máximo") {
                        backend.set_fan_mode("max");
                    }
                });
            });
            ui.add_space(10.0);
            ui.columns(2, |fcols| {
                inset_box().show(&mut fcols[0], |ui| {
                    ui.label(RichText::new("Modo BIOS").font(f_r(11.0)).color(TEXT_FAINT));
                    ui.label(RichText::new(&hw.fan_mode).font(f_b(13.5)).color(OK_GREEN));
                });
                inset_box().show(&mut fcols[1], |ui| {
                    ui.label(RichText::new("Fabricante").font(f_r(11.0)).color(TEXT_FAINT));
                    let m = if hw.manufacturer.is_empty() {
                        "ACPI PC"
                    } else {
                        &hw.manufacturer
                    };
                    ui.label(RichText::new(m).font(f_b(13.5)).color(TEXT_MAIN));
                });
            });
            ui.add_space(6.0);
            ui.columns(2, |fcols| {
                inset_box().show(&mut fcols[0], |ui| {
                    ui.label(RichText::new("Ventilador CPU").font(f_r(11.0)).color(TEXT_FAINT));
                    let v = hw
                        .fan1_rpm
                        .map(|r| format!("{r} RPM"))
                        .unwrap_or_else(|| "Auto BIOS".into());
                    ui.label(RichText::new(v).font(f_b(13.5)).color(TEXT_MAIN));
                });
                inset_box().show(&mut fcols[1], |ui| {
                    ui.label(RichText::new("Ventilador GPU").font(f_r(11.0)).color(TEXT_FAINT));
                    let v = hw
                        .fan2_rpm
                        .map(|r| format!("{r} RPM"))
                        .unwrap_or_else(|| "Auto BIOS".into());
                    ui.label(RichText::new(v).font(f_b(13.5)).color(TEXT_MAIN));
                });
            });
        });
    });

    ui.add_space(12.0);

    // 5. procesos principales con mayor consumo de ram (.top-procs-panel + .proc-row de index.html line 801)
    card().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Procesos Principales con Mayor Consumo de RAM")
                        .font(f_b(14.5))
                        .color(TEXT_MAIN),
                );
                ui.label(
                    RichText::new("Monitorización en vivo de consumo de memoria de aplicaciones activas")
                        .font(f_r(11.5))
                        .color(TEXT_DIM),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_btn(ui, "Liberar RAM") {
                    backend.clean_ram();
                }
            });
        });
        ui.add_space(10.0);

        let max_mb = hw
            .top_procs
            .first()
            .map(|p| p.mb.max(100.0))
            .unwrap_or(1000.0);

        for pr in &hw.top_procs {
            let desired = Vec2::new(ui.available_width(), 36.0);
            let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(9), BG_INSET);
            let frac = (pr.mb / max_mb).clamp(0.03, 1.0);
            let fill_r = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height()));
            p.rect_filled(
                fill_r,
                CornerRadius::same(9),
                blend_dark(BG_INSET, ac, 0.18),
            );
            p.rect_stroke(
                rect,
                CornerRadius::same(9),
                Stroke::new(1.0_f32, BORDER_LINE),
                egui::StrokeKind::Inside,
            );
            p.text(
                Pos2::new(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &pr.name,
                f_sb(12.5),
                TEXT_MAIN,
            );
            p.text(
                Pos2::new(rect.right() - 102.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("PID {}", pr.pid),
                f_mb(11.0),
                TEXT_FAINT,
            );
            let mcol = if pr.mb > 750.0 { WARN_AMBER } else { ac };
            p.text(
                Pos2::new(rect.right() - 14.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("{:.0} MB", pr.mb),
                f_mb(12.0),
                mcol,
            );
            ui.add_space(5.0);
        }
    });
}
