// pestana pantalla: lienzo 2D interactivo drag-and-drop con estado real (principal / extendida / duplicada / apagada), expansion y posicion por monitor, modo de proyeccion activo, resolucion, hz y brillo
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::backend::display::{open_windows_display_settings, MonitorEntry};
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, accent_bg, blend_dark, card, f_b, f_mb, f_r, f_sb, inset_box, BG_INSET, BORDER_HI,
    BORDER_LINE, ERR_RED, OK_GREEN, SURFACE_2, TEXT_DIM, TEXT_FAINT, TEXT_MAIN, Tone, WARN_AMBER,
};
use crate::widgets::{pill_badge, pill_choice_btn, primary_btn, secondary_btn, vortex_slider_i32};

#[derive(Clone, Debug)]
struct LayoutNode {
    id: String,
    num: usize,
    name: String,
    attached: bool,
    is_cloned: bool,
    w: f32,
    h: f32,
    x: f32,
    y: f32,
    hz: u32,
}

#[derive(Default)]
pub struct DisplayView {
    pub selected_idx: usize,
    pub pending_br: i32,
    pub br_init: bool,
    nodes: Vec<LayoutNode>,
    topo_sig: String,
    layout_dirty: bool,
    drag_idx: Option<usize>,
    drag_moved: bool,
}

fn build_topo_signature(mons: &[MonitorEntry]) -> String {
    mons.iter()
        .map(|m| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}x{}@{}",
                m.device_name,
                m.friendly_name,
                u8::from(m.attached),
                u8::from(m.is_primary),
                m.pos_x,
                m.pos_y,
                m.width,
                m.height,
                m.current_hz
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn relative_side_badge(mon: &MonitorEntry, prim_opt: Option<&MonitorEntry>) -> (&'static str, Color32) {
    if !mon.attached {
        return ("○ APAGADA", TEXT_FAINT);
    }
    if mon.is_primary {
        return ("★ PRINCIPAL", OK_GREEN);
    }
    if mon.is_cloned {
        return ("◈ DUPLICADA", WARN_AMBER);
    }
    if let Some(p) = prim_opt {
        let dx = mon.pos_x - p.pos_x;
        let dy = mon.pos_y - p.pos_y;
        if dx.abs() >= dy.abs() {
            if dx >= 0 {
                return ("● EXTENDIDA · DER", OK_GREEN);
            } else {
                return ("● EXTENDIDA · IZQ", OK_GREEN);
            }
        } else if dy < 0 {
            return ("● EXTENDIDA · ARRIBA", OK_GREEN);
        } else {
            return ("● EXTENDIDA · ABAJO", OK_GREEN);
        }
    }
    ("● ACTIVA", OK_GREEN)
}

fn rects_overlap(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    ax < bx + bw - 8.0 && ax + aw > bx + 8.0 && ay < by + bh - 8.0 && ay + ah > by + 8.0
}

impl DisplayView {
    fn sync_nodes_from_state(&mut self, mons: &[MonitorEntry]) {
        let sig = build_topo_signature(mons);
        if sig == self.topo_sig && !self.nodes.is_empty() {
            return;
        }
        if self.drag_idx.is_some() {
            return;
        }
        self.topo_sig = sig;
        self.layout_dirty = false;

        let max_active_right = mons
            .iter()
            .filter(|m| m.attached)
            .map(|m| m.pos_x as f32 + m.width.max(1280) as f32)
            .fold(0.0_f32, f32::max);
        let mut next_disc_x = if max_active_right > 0.0 {
            max_active_right + 220.0
        } else {
            0.0
        };

        let mut clone_offset = 0.0_f32;
        self.nodes = mons
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let w = m.width.max(1280) as f32;
                let h = m.height.max(720) as f32;
                let (x, y) = if m.attached {
                    if m.is_cloned && !m.is_primary {
                        clone_offset += 180.0;
                        (m.pos_x as f32 + clone_offset, m.pos_y as f32 + clone_offset * 0.55)
                    } else {
                        (m.pos_x as f32, m.pos_y as f32)
                    }
                } else {
                    let cx = next_disc_x;
                    next_disc_x += w + 180.0;
                    (cx, 0.0)
                };
                LayoutNode {
                    id: m.device_name.clone(),
                    num: i + 1,
                    name: m.friendly_name.clone(),
                    attached: m.attached,
                    is_cloned: m.is_cloned,
                    w,
                    h,
                    x,
                    y,
                    hz: m.current_hz,
                }
            })
            .collect();
    }

    pub fn render(&mut self, ui: &mut egui::Ui, backend: &VortexBackend, st: &EngineState) {
        if !self.br_init {
            self.pending_br = st.brightness;
            self.br_init = true;
        }
        if self.selected_idx >= st.monitors.len() {
            self.selected_idx = 0;
        }
        self.sync_nodes_from_state(&st.monitors);

        let ac = accent();
        let active_count = st.monitors.iter().filter(|m| m.attached).count();
        let total_count = st.monitors.len();
        let prim_mon = st
            .monitors
            .iter()
            .find(|m| m.attached && m.is_primary)
            .or_else(|| st.monitors.iter().find(|m| m.attached));

        // 1. disposicion espacial 2D de pantallas (arrastrar para ordenar expansion + clic para seleccionar/activar)
        card().tone(Tone::Navy).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Disposición de pantallas")
                                .font(f_b(15.5))
                                .color(TEXT_MAIN),
                        );
                        pill_badge(
                            ui,
                            &format!("{active_count} activas de {total_count}"),
                            if active_count >= 2 { OK_GREEN } else { ac },
                        );
                    });
                    ui.label(
                        RichText::new(
                            "Arrastra las pantallas activas para elegir por qué lado pasa el mouse al extender, o selecciona una pantalla apagada para activarla.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_btn(ui, "Actualizar") {
                        self.topo_sig.clear();
                        backend.refresh_monitors();
                    }
                    if self.layout_dirty {
                        if primary_btn(ui, "Aplicar orden") {
                            let positions: Vec<(String, i32, i32)> = self
                                .nodes
                                .iter()
                                .filter(|n| n.attached)
                                .map(|n| (n.id.clone(), n.x.round() as i32, n.y.round() as i32))
                                .collect();
                            self.layout_dirty = false;
                            self.topo_sig.clear();
                            backend.apply_custom_monitor_layout(positions);
                        }
                        if secondary_btn(ui, "Cancelar") {
                            self.topo_sig.clear();
                            self.sync_nodes_from_state(&st.monitors);
                        }
                    }
                    if secondary_btn(ui, "Identificar") {
                        backend.identify_monitors();
                    }
                });
            });

            // pestanas rapidas superiores por cada pantalla detectada (activa o desconectada)
            if total_count > 1 {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, m) in st.monitors.iter().enumerate() {
                        let sel = idx == self.selected_idx;
                        let (st_lbl, st_col) = relative_side_badge(m, prim_mon);
                        let chip_fill = if sel {
                            accent_bg()
                        } else if m.attached {
                            SURFACE_2
                        } else {
                            BG_INSET
                        };
                        let chip_bd = if sel {
                            ac
                        } else if m.attached {
                            blend_dark(BG_INSET, st_col, 0.38)
                        } else {
                            BORDER_LINE
                        };
                        let txt = format!("{} · {}  {}", idx + 1, m.friendly_name, st_lbl);
                        let btn = egui::Button::new(
                            RichText::new(txt)
                                .font(f_sb(11.5))
                                .color(if m.attached || sel { TEXT_MAIN } else { TEXT_FAINT }),
                        )
                        .fill(chip_fill)
                        .stroke(Stroke::new(if sel { 1.5_f32 } else { 1.0_f32 }, chip_bd))
                        .corner_radius(CornerRadius::same(9));
                        let resp = ui.add(btn);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.selected_idx = idx;
                        }
                    }
                });
            }

            ui.add_space(10.0);

            // lienzo 2D proporcional a las coordenadas reales (pos_x, pos_y) de Windows
            inset_box().show(ui, |ui| {
                let canvas_w = ui.available_width().max(320.0);
                let canvas_h = 186.0_f32;
                let (canvas_rect, _) =
                    ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h), Sense::hover());

                // cuadricula sutil de referencia en el lienzo
                let p = ui.painter();
                let step = 28.0_f32;
                let grid_col = Color32::from_rgb(16, 23, 40);
                let mut gx = canvas_rect.left() + step;
                while gx < canvas_rect.right() {
                    p.line_segment(
                        [Pos2::new(gx, canvas_rect.top()), Pos2::new(gx, canvas_rect.bottom())],
                        Stroke::new(1.0_f32, grid_col),
                    );
                    gx += step;
                }
                let mut gy = canvas_rect.top() + step;
                while gy < canvas_rect.bottom() {
                    p.line_segment(
                        [Pos2::new(canvas_rect.left(), gy), Pos2::new(canvas_rect.right(), gy)],
                        Stroke::new(1.0_f32, grid_col),
                    );
                    gy += step;
                }

                if !self.nodes.is_empty() {
                    let min_x = self.nodes.iter().map(|n| n.x).fold(f32::INFINITY, f32::min);
                    let max_x = self
                        .nodes
                        .iter()
                        .map(|n| n.x + n.w)
                        .fold(f32::NEG_INFINITY, f32::max);
                    let min_y = self.nodes.iter().map(|n| n.y).fold(f32::INFINITY, f32::min);
                    let max_y = self
                        .nodes
                        .iter()
                        .map(|n| n.y + n.h)
                        .fold(f32::NEG_INFINITY, f32::max);

                    let span_w = (max_x - min_x).max(2200.0);
                    let span_h = (max_y - min_y).max(1250.0);
                    let scale = ((canvas_w - 64.0) / span_w)
                        .min((canvas_h - 32.0) / span_h)
                        .clamp(0.032, 0.098);
                    let off_x =
                        canvas_rect.left() + (canvas_w - (max_x - min_x) * scale) * 0.5 - min_x * scale;
                    let off_y =
                        canvas_rect.top() + (canvas_h - (max_y - min_y) * scale) * 0.5 - min_y * scale;

                    let node_len = self.nodes.len();
                    let mut snap_release: Option<usize> = None;

                    for idx in 0..node_len {
                        let bw = (self.nodes[idx].w * scale).max(128.0);
                        let bh = (self.nodes[idx].h * scale).max(82.0);
                        let bx = self.nodes[idx].x * scale + off_x;
                        let by = self.nodes[idx].y * scale + off_y;
                        let box_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(bw, bh));

                        let can_drag = self.nodes[idx].attached && active_count >= 2 && !self.nodes[idx].is_cloned;
                        let sense = if can_drag {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        };
                        let resp = ui.interact(
                            box_rect,
                            ui.id().with(("disp_stage_node", idx)),
                            sense,
                        );

                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(if can_drag && resp.dragged() {
                                egui::CursorIcon::Grabbing
                            } else if can_drag {
                                egui::CursorIcon::Grab
                            } else {
                                egui::CursorIcon::PointingHand
                            });
                        }

                        if resp.clicked() {
                            self.selected_idx = idx;
                        }
                        if can_drag && resp.drag_started() {
                            self.selected_idx = idx;
                            self.drag_idx = Some(idx);
                            self.drag_moved = false;
                        }
                        if can_drag && resp.dragged() {
                            let delta = resp.drag_delta();
                            if delta.length_sq() > 0.25 {
                                self.drag_moved = true;
                                self.nodes[idx].x += delta.x / scale;
                                self.nodes[idx].y += delta.y / scale;

                                // magnetismo suave a bordes contiguos de los otros monitores activos
                                let snap_desk = 150.0_f32;
                                let my_w = self.nodes[idx].w;
                                let my_h = self.nodes[idx].h;
                                let mut nx = self.nodes[idx].x;
                                let mut ny = self.nodes[idx].y;
                                for j in 0..node_len {
                                    if j == idx || !self.nodes[j].attached {
                                        continue;
                                    }
                                    let ox = self.nodes[j].x;
                                    let oy = self.nodes[j].y;
                                    let ow = self.nodes[j].w;
                                    let oh = self.nodes[j].h;
                                    if (nx - (ox + ow)).abs() < snap_desk {
                                        nx = ox + ow;
                                    } else if ((nx + my_w) - ox).abs() < snap_desk {
                                        nx = ox - my_w;
                                    } else if (nx - ox).abs() < snap_desk {
                                        nx = ox;
                                    }
                                    if (ny - oy).abs() < snap_desk {
                                        ny = oy;
                                    } else if ((ny + my_h) - (oy + oh)).abs() < snap_desk {
                                        ny = oy + oh - my_h;
                                    } else if (ny - (oy + oh)).abs() < snap_desk {
                                        ny = oy + oh;
                                    } else if ((ny + my_h) - oy).abs() < snap_desk {
                                        ny = oy - my_h;
                                    }
                                }
                                self.nodes[idx].x = nx;
                                self.nodes[idx].y = ny;
                                self.layout_dirty = true;
                            }
                        }
                        if can_drag && resp.drag_stopped() {
                            self.drag_idx = None;
                            if self.drag_moved {
                                snap_release = Some(idx);
                            }
                        }

                        // pintar caja de monitor con estado visual claro
                        let selected = idx == self.selected_idx;
                        let mon_ref = st.monitors.get(idx);
                        let (badge_txt, badge_col) = mon_ref
                            .map(|m| relative_side_badge(m, prim_mon))
                            .unwrap_or(("● ACTIVA", OK_GREEN));

                        let fill = if !self.nodes[idx].attached {
                            Color32::from_rgb(9, 13, 22)
                        } else if selected {
                            accent_bg()
                        } else {
                            Color32::from_rgb(15, 22, 38)
                        };
                        let border_col = if selected {
                            ac
                        } else if self.nodes[idx].attached {
                            if resp.hovered() {
                                BORDER_HI
                            } else {
                                blend_dark(BG_INSET, badge_col, 0.45)
                            }
                        } else {
                            BORDER_LINE
                        };

                        let p = ui.painter();
                        p.rect_filled(box_rect, CornerRadius::same(11), fill);
                        if selected {
                            p.rect_stroke(
                                box_rect.expand(1.5),
                                CornerRadius::same(12),
                                Stroke::new(
                                    2.2_f32,
                                    Color32::from_rgba_unmultiplied(ac.r(), ac.g(), ac.b(), 44),
                                ),
                                egui::StrokeKind::Outside,
                            );
                        }
                        p.rect_stroke(
                            box_rect,
                            CornerRadius::same(11),
                            Stroke::new(if selected { 1.7_f32 } else { 1.1_f32 }, border_col),
                            egui::StrokeKind::Inside,
                        );

                        // insignia superior de estado dentro del monitor
                        let pill_w = (bw - 14.0).min(122.0);
                        let pill_r = Rect::from_center_size(
                            Pos2::new(box_rect.center().x, box_rect.top() + 13.0),
                            Vec2::new(pill_w, 16.0),
                        );
                        p.rect_filled(
                            pill_r,
                            CornerRadius::same(6),
                            blend_dark(BG_INSET, badge_col, 0.16),
                        );
                        p.text(
                            pill_r.center(),
                            egui::Align2::CENTER_CENTER,
                            badge_txt,
                            f_b(9.0),
                            badge_col,
                        );

                        // numero grande 1 / 2 / 3
                        p.text(
                            Pos2::new(box_rect.center().x, box_rect.center().y - 4.0),
                            egui::Align2::CENTER_CENTER,
                            self.nodes[idx].num.to_string(),
                            f_b(22.0),
                            if !self.nodes[idx].attached {
                                TEXT_FAINT
                            } else if selected {
                                ac
                            } else {
                                TEXT_MAIN
                            },
                        );

                        // modelo edid + resolucion/hz
                        p.text(
                            Pos2::new(box_rect.center().x, box_rect.bottom() - 22.0),
                            egui::Align2::CENTER_CENTER,
                            &self.nodes[idx].name,
                            f_sb(11.0),
                            if self.nodes[idx].attached {
                                TEXT_MAIN
                            } else {
                                TEXT_DIM
                            },
                        );
                        let sub_info = if self.nodes[idx].attached {
                            format!(
                                "{}×{} · {}Hz",
                                self.nodes[idx].w as u32, self.nodes[idx].h as u32, self.nodes[idx].hz
                            )
                        } else {
                            String::from("Clic para activar")
                        };
                        p.text(
                            Pos2::new(box_rect.center().x, box_rect.bottom() - 9.0),
                            egui::Align2::CENTER_CENTER,
                            sub_info,
                            f_mb(9.5),
                            if self.nodes[idx].attached {
                                TEXT_DIM
                            } else {
                                WARN_AMBER
                            },
                        );
                    }

                    // ajustar al borde mas cercano sin superposicion ni huecos (igual que Configuracion de Windows)
                    if let Some(d_idx) = snap_release {
                        let mw = self.nodes[d_idx].w;
                        let mh = self.nodes[d_idx].h;
                        let mut fx = self.nodes[d_idx].x;
                        let mut fy = self.nodes[d_idx].y;
                        let mut best_dist = f32::INFINITY;
                        let mut best_pos = (fx, fy);
                        for j in 0..node_len {
                            if j == d_idx || !self.nodes[j].attached {
                                continue;
                            }
                            let ox = self.nodes[j].x;
                            let oy = self.nodes[j].y;
                            let ow = self.nodes[j].w;
                            let oh = self.nodes[j].h;
                            let cands = [
                                (ox + ow, fy.clamp(oy - mh + 120.0, oy + oh - 120.0)),
                                (ox - mw, fy.clamp(oy - mh + 120.0, oy + oh - 120.0)),
                                (fx.clamp(ox - mw + 120.0, ox + ow - 120.0), oy + oh),
                                (fx.clamp(ox - mw + 120.0, ox + ow - 120.0), oy - mh),
                            ];
                            for &(cx, cy) in &cands {
                                let overlaps = (0..node_len).any(|k| {
                                    k != d_idx
                                        && self.nodes[k].attached
                                        && rects_overlap(
                                            cx,
                                            cy,
                                            mw,
                                            mh,
                                            self.nodes[k].x,
                                            self.nodes[k].y,
                                            self.nodes[k].w,
                                            self.nodes[k].h,
                                        )
                                });
                                if !overlaps {
                                    let dist = (cx - fx).hypot(cy - fy);
                                    if dist < best_dist {
                                        best_dist = dist;
                                        best_pos = (cx, cy);
                                    }
                                }
                            }
                        }
                        if best_dist.is_finite() {
                            fx = best_pos.0;
                            fy = best_pos.1;
                        }
                        self.nodes[d_idx].x = fx;
                        self.nodes[d_idx].y = fy;
                    }
                }
            });
        });

        ui.add_space(12.0);

        // 2. hero del monitor seleccionado + acciones directas para extender, ubicar lado, hacer principal o desconectar
        if let Some(mon) = st.monitors.get(self.selected_idx).cloned() {
            let (side_lbl, side_col) = relative_side_badge(&mon, prim_mon);
            card().tone(Tone::Hero).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Pantalla {} · {}",
                                    self.selected_idx + 1,
                                    mon.friendly_name
                                ))
                                .font(f_b(14.5))
                                .color(ac),
                            );
                            pill_badge(ui, side_lbl, side_col);
                            if mon.is_internal {
                                pill_badge(ui, "Panel integrado", TEXT_DIM);
                            }
                        });
                        ui.add_space(3.0);
                        let res_txt = if mon.attached {
                            format!("{} × {}", mon.width, mon.height)
                        } else {
                            format!("{} × {} (Desconectada)", mon.width, mon.height)
                        };
                        ui.label(RichText::new(res_txt).font(f_b(26.0)).color(TEXT_MAIN));
                        ui.add_space(5.0);
                        ui.horizontal_wrapped(|ui| {
                            if mon.attached {
                                pill_badge(ui, &format!("{} Hz", mon.current_hz), OK_GREEN);
                            } else {
                                pill_badge(ui, "Escritorio no extendido a esta pantalla", WARN_AMBER);
                            }
                            ui.label(
                                RichText::new(&mon.adapter_name)
                                    .font(f_sb(12.0))
                                    .color(TEXT_DIM),
                            );
                            if mon.attached {
                                let pos_desc = format!("Posición ({}, {})", mon.pos_x, mon.pos_y);
                                ui.label(RichText::new(pos_desc).font(f_mb(11.0)).color(TEXT_FAINT));
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_btn(ui, "Pantalla de Windows") {
                            open_windows_display_settings();
                        }
                        if secondary_btn(ui, "⟳ Actualizar") {
                            self.topo_sig.clear();
                            backend.refresh_monitors();
                        }
                    });
                });

                // barra de acciones individuales sobre ESTA pantalla (extender en que lado, hacer principal, solo esta o desconectar)
                if total_count > 1 {
                    ui.add_space(12.0);
                    inset_box().show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if !mon.attached {
                                ui.label(
                                    RichText::new("Activar y extender en:")
                                        .font(f_sb(12.0))
                                        .color(TEXT_DIM),
                                );
                                if primary_btn(ui, "➕ Extender a la derecha") {
                                    self.topo_sig.clear();
                                    backend.connect_monitor_on_side(
                                        mon.device_name.clone(),
                                        mon.friendly_name.clone(),
                                        "right",
                                    );
                                }
                                if secondary_btn(ui, "⬅ Extender a la izquierda") {
                                    self.topo_sig.clear();
                                    backend.connect_monitor_on_side(
                                        mon.device_name.clone(),
                                        mon.friendly_name.clone(),
                                        "left",
                                    );
                                }
                                if secondary_btn(ui, "⬆ Extender arriba") {
                                    self.topo_sig.clear();
                                    backend.connect_monitor_on_side(
                                        mon.device_name.clone(),
                                        mon.friendly_name.clone(),
                                        "top",
                                    );
                                }
                                if secondary_btn(ui, "Solo usar esta pantalla") {
                                    self.topo_sig.clear();
                                    backend.use_only_this_monitor(
                                        mon.device_name.clone(),
                                        mon.friendly_name.clone(),
                                    );
                                }
                            } else {
                                ui.label(
                                    RichText::new("Acciones en esta pantalla:")
                                        .font(f_sb(12.0))
                                        .color(TEXT_DIM),
                                );
                                if !mon.is_primary && primary_btn(ui, "★ Hacer principal") {
                                    self.topo_sig.clear();
                                    backend.make_monitor_primary(
                                        mon.device_name.clone(),
                                        mon.friendly_name.clone(),
                                    );
                                }
                                if active_count >= 2 {
                                    if secondary_btn(ui, "⬅ Ubicar a la izquierda") {
                                        self.topo_sig.clear();
                                        backend.move_monitor_relative(
                                            mon.device_name.clone(),
                                            mon.friendly_name.clone(),
                                            "left",
                                        );
                                    }
                                    if secondary_btn(ui, "➡ Ubicar a la derecha") {
                                        self.topo_sig.clear();
                                        backend.move_monitor_relative(
                                            mon.device_name.clone(),
                                            mon.friendly_name.clone(),
                                            "right",
                                        );
                                    }
                                    if secondary_btn(ui, "⬆ Ubicar arriba") {
                                        self.topo_sig.clear();
                                        backend.move_monitor_relative(
                                            mon.device_name.clone(),
                                            mon.friendly_name.clone(),
                                            "top",
                                        );
                                    }
                                    if secondary_btn(ui, "Solo usar esta pantalla") {
                                        self.topo_sig.clear();
                                        backend.use_only_this_monitor(
                                            mon.device_name.clone(),
                                            mon.friendly_name.clone(),
                                        );
                                    }
                                    let disc_btn = egui::Button::new(
                                        RichText::new("Desconectar esta pantalla")
                                            .font(f_sb(11.5))
                                            .color(ERR_RED),
                                    )
                                    .fill(blend_dark(BG_INSET, ERR_RED, 0.14))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        blend_dark(BG_INSET, ERR_RED, 0.45),
                                    ))
                                    .corner_radius(CornerRadius::same(9));
                                    let d_resp = ui.add(disc_btn);
                                    if d_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if d_resp.clicked() {
                                        self.topo_sig.clear();
                                        backend.disconnect_single_monitor(
                                            mon.device_name.clone(),
                                            mon.friendly_name.clone(),
                                        );
                                    }
                                }
                            }
                        });
                    });
                }
            });

            ui.add_space(12.0);

            // 3. modo de proyeccion global de Windows (resalta el modo activo real)
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Modo de proyección global")
                                .font(f_b(15.0))
                                .color(TEXT_MAIN),
                        );
                        ui.label(
                            RichText::new(
                                "Cambia entre Solo PC, Duplicar, Extender o Solo pantalla externa conservando tus Hz altos.",
                            )
                            .font(f_r(12.0))
                            .color(TEXT_DIM),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (arg, lbl) in [
                            ("external", "Solo 2ª"),
                            ("extend", "Extender"),
                            ("clone", "Duplicar"),
                            ("internal", "Solo PC"),
                        ] {
                            let is_active = st.projection_mode == arg;
                            if pill_choice_btn(ui, lbl, is_active, 86.0) && !is_active {
                                self.topo_sig.clear();
                                backend.change_projection(arg, lbl);
                            }
                        }
                    });
                });
            });

            if mon.attached {
                ui.add_space(12.0);

                // 4. resolucion de la pantalla seleccionada
                card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Resolución").font(f_b(15.0)).color(TEXT_MAIN));
                            ui.label(
                                RichText::new(
                                    "Cambia la resolución de la pantalla seleccionada manteniendo o maximizando sus Hz.",
                                )
                                .font(f_r(12.0))
                                .color(TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cur_lbl = format!("{} × {}", mon.width, mon.height);
                            egui::ComboBox::from_id_salt(("res_combo", &mon.device_name))
                                .selected_text(
                                    RichText::new(cur_lbl).font(f_b(12.5)).color(TEXT_MAIN),
                                )
                                .width(156.0)
                                .show_ui(ui, |ui| {
                                    for &(rw, rh) in &mon.available_res {
                                        let active = rw == mon.width && rh == mon.height;
                                        if ui
                                            .selectable_label(active, format!("{rw} × {rh}"))
                                            .clicked()
                                            && !active
                                        {
                                            self.topo_sig.clear();
                                            backend.change_resolution(
                                                mon.device_name.clone(),
                                                rw,
                                                rh,
                                            );
                                        }
                                    }
                                });
                        });
                    });
                });

                ui.add_space(12.0);

                // 5. tasa de refresco (hz)
                card().show(ui, |ui| {
                    let total_w = ui.available_width();
                    let left_w = (total_w * 0.48).max(260.0);
                    let right_w = (total_w - left_w - 18.0).max(240.0);

                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.label(
                                    RichText::new("Tasa de refresco (Hz)")
                                        .font(f_b(15.0))
                                        .color(TEXT_MAIN),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(
                                        "Elige directamente la frecuencia de actualización de esta pantalla. Bajar a 60 Hz en batería reduce el consumo; usar la máxima (144–180 Hz) da máxima fluidez.",
                                    )
                                    .font(f_r(12.0))
                                    .color(TEXT_DIM),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Frecuencia activa en {}: {} Hz ({} opciones disponibles)",
                                        mon.friendly_name,
                                        mon.current_hz,
                                        mon.available_hz.len()
                                    ))
                                    .monospace()
                                    .size(11.5)
                                    .color(TEXT_FAINT),
                                );
                            },
                        );

                        ui.add_space(14.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::RIGHT),
                            |ui| {
                                let per_row = 5usize;
                                for chunk in mon.available_hz.chunks(per_row) {
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            let pad_cols = per_row.saturating_sub(chunk.len());
                                            if pad_cols > 0 && mon.available_hz.len() <= per_row {
                                                ui.add_space((pad_cols as f32) * 86.0);
                                            }
                                            for &hz in chunk {
                                                let active = hz == mon.current_hz;
                                                if pill_choice_btn(
                                                    ui,
                                                    &format!("{hz} Hz"),
                                                    active,
                                                    78.0,
                                                ) && !active
                                                {
                                                    self.topo_sig.clear();
                                                    backend
                                                        .change_hz(mon.device_name.clone(), hz);
                                                }
                                            }
                                        },
                                    );
                                    ui.add_space(6.0);
                                }
                            },
                        );
                    });
                });
            }
        }

        ui.add_space(12.0);

        // 6. brillo del panel integrado
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Brillo del panel integrado")
                            .font(f_b(15.0))
                            .color(TEXT_MAIN),
                    );
                    ui.label(
                        RichText::new(
                            "Ajuste directo sobre la retroiluminación WMI del panel interno del notebook.",
                        )
                        .font(f_r(12.0))
                        .color(TEXT_DIM),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}%", self.pending_br))
                            .font(f_b(13.5))
                            .color(ac),
                    );
                });
            });
            ui.add_space(8.0);
            let (_, committed) = vortex_slider_i32(ui, &mut self.pending_br, 5..=100, ac);
            if committed {
                backend.change_brightness(self.pending_br);
            }
        });
    }
}
