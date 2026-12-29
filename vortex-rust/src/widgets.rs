// widgets vectoriales obsidian/navy fieles a docs/captura-inicio.png, captura-pantalla.png y captura-mando.png
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};
use std::ops::RangeInclusive;
use crate::theme::{
    accent, accent_bg, accent_muted, blend_dark, f_b, f_r, f_sb, paint_v_logo, ACCENT_BLUE,
    BG_CARD, BG_INSET, BORDER_HI, BORDER_LINE, ERR_RED, OK_GREEN, SURFACE_2, SURFACE_3, TEXT_DIM,
    TEXT_FAINT, TEXT_MAIN,
};

const PS5_DARK_TEXT: Color32 = Color32::from_rgb(9, 13, 22);

#[derive(Clone, Copy, PartialEq)]
pub enum NavIcon {
    Home,
    Diag,
    Perf,
    Gamepad,
    Display,
    Audio,
    Startup,
    Cleanup,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ModeGlyph {
    WindowsBars,
    Leaf,
    Gauge,
    Rocket,
    Sliders,
}

#[derive(Clone, Copy, PartialEq)]
pub enum DeviceGlyph {
    Plug,
    Headphones,
    Mouse,
    Keyboard,
    Gamepad,
    CpuChip,
    Globe,
    FanSpin,
    RamChip,
    VramChip,
    GitHub,
    Target,
    Waves,
    Music,
    Film,
    Scale,
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).font(f_b(20.5)).color(TEXT_MAIN));
    ui.add_space(2.0);
    ui.label(RichText::new(subtitle).font(f_r(12.5)).color(TEXT_DIM));
}

pub fn card_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(f_b(10.5))
            .color(TEXT_FAINT),
    );
}

pub fn paint_nav_icon(p: &Painter, center: Pos2, icon: NavIcon, col: Color32) {
    let st = Stroke::new(1.65_f32, col);
    let x = center.x;
    let y = center.y;
    match icon {
        NavIcon::Home => {
            p.line_segment([Pos2::new(x - 7.8, y - 0.5), Pos2::new(x, y - 7.6)], st);
            p.line_segment([Pos2::new(x, y - 7.6), Pos2::new(x + 7.8, y - 0.5)], st);
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y + 3.0), Vec2::new(10.8, 8.6)),
                1.5,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x - 2.0, y + 7.3), Pos2::new(x - 2.0, y + 2.5)], st);
            p.line_segment([Pos2::new(x + 2.0, y + 7.3), Pos2::new(x + 2.0, y + 2.5)], st);
        }
        NavIcon::Diag => {
            let pts = vec![
                Pos2::new(x - 8.5, y),
                Pos2::new(x - 4.5, y),
                Pos2::new(x - 1.8, y - 6.5),
                Pos2::new(x + 1.8, y + 6.5),
                Pos2::new(x + 4.5, y),
                Pos2::new(x + 8.5, y),
            ];
            p.add(egui::Shape::line(pts, st));
        }
        NavIcon::Perf => {
            p.circle_stroke(Pos2::new(x, y + 1.0), 7.2, st);
            p.line_segment([Pos2::new(x, y + 1.0), Pos2::new(x + 4.2, y - 3.5)], st);
        }
        NavIcon::Gamepad => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y + 0.5), Vec2::new(15.8, 10.0)),
                4.2,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x - 4.2, y - 1.5), Pos2::new(x - 4.2, y + 2.5)], st);
            p.line_segment([Pos2::new(x - 6.2, y + 0.5), Pos2::new(x - 2.2, y + 0.5)], st);
            p.circle_filled(Pos2::new(x + 3.8, y - 0.8), 1.3, col);
            p.circle_filled(Pos2::new(x + 5.3, y + 1.6), 1.3, col);
        }
        NavIcon::Display => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y - 1.5), Vec2::new(15.6, 10.2)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x, y + 3.6), Pos2::new(x, y + 7.2)], st);
            p.line_segment([Pos2::new(x - 4.8, y + 7.2), Pos2::new(x + 4.8, y + 7.2)], st);
        }
        NavIcon::Audio => {
            p.line_segment([Pos2::new(x - 2.2, y + 4.5), Pos2::new(x - 2.2, y - 5.8)], st);
            p.line_segment([Pos2::new(x - 2.2, y - 5.8), Pos2::new(x + 5.8, y - 7.4)], st);
            p.line_segment([Pos2::new(x + 5.8, y - 7.4), Pos2::new(x + 5.8, y + 2.8)], st);
            p.circle_stroke(Pos2::new(x - 4.3, y + 4.8), 2.3, st);
            p.circle_stroke(Pos2::new(x + 3.7, y + 3.2), 2.3, st);
        }
        NavIcon::Startup => {
            p.line_segment([Pos2::new(x, y - 7.8), Pos2::new(x, y)], st);
            let steps = 22usize;
            let start = -std::f32::consts::FRAC_PI_2 + 0.55;
            let end = start + std::f32::consts::TAU - 1.1;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + (end - start) * (i as f32 / steps as f32);
                    Pos2::new(x + 6.8 * a.cos(), y + 1.0 + 6.8 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, st));
        }
        NavIcon::Cleanup => {
            let pts = vec![
                Pos2::new(x, y - 7.8),
                Pos2::new(x + 6.5, y - 4.8),
                Pos2::new(x + 5.5, y + 3.2),
                Pos2::new(x, y + 7.8),
                Pos2::new(x - 5.5, y + 3.2),
                Pos2::new(x - 6.5, y - 4.8),
                Pos2::new(x, y - 7.8),
            ];
            p.add(egui::Shape::line(pts, st));
            p.line_segment([Pos2::new(x - 2.5, y + 0.4), Pos2::new(x - 0.5, y + 2.4)], st);
            p.line_segment([Pos2::new(x - 0.5, y + 2.4), Pos2::new(x + 3.4, y - 2.0)], st);
        }
        NavIcon::Settings => {
            p.circle_stroke(Pos2::new(x, y), 2.6, st);
            p.circle_stroke(Pos2::new(x, y), 6.2, st);
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                p.line_segment(
                    [
                        Pos2::new(x + 6.0 * a.cos(), y + 6.0 * a.sin()),
                        Pos2::new(x + 8.0 * a.cos(), y + 8.0 * a.sin()),
                    ],
                    st,
                );
            }
        }
    }
}

pub fn paint_mode_glyph(p: &Painter, center: Pos2, glyph: ModeGlyph, col: Color32) {
    let st = Stroke::new(1.65_f32, col);
    let x = center.x;
    let y = center.y;
    match glyph {
        ModeGlyph::WindowsBars => {
            for dy in [-4.5_f32, 0.0, 4.5] {
                p.line_segment([Pos2::new(x - 6.5, y + dy), Pos2::new(x + 6.5, y + dy)], st);
            }
        }
        ModeGlyph::Leaf => {
            let pts = vec![
                Pos2::new(x - 5.5, y + 5.5),
                Pos2::new(x - 4.5, y - 1.5),
                Pos2::new(x + 1.0, y - 5.5),
                Pos2::new(x + 6.5, y - 6.0),
                Pos2::new(x + 4.5, y + 1.0),
                Pos2::new(x - 0.5, y + 5.0),
                Pos2::new(x - 5.5, y + 5.5),
            ];
            p.add(egui::Shape::line(pts, st));
            p.line_segment([Pos2::new(x - 6.0, y + 6.2), Pos2::new(x + 2.5, y - 2.0)], st);
        }
        ModeGlyph::Gauge => {
            let steps = 18usize;
            let start = std::f32::consts::PI * 0.85;
            let end = std::f32::consts::PI * 2.15;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + (end - start) * (i as f32 / steps as f32);
                    Pos2::new(x + 7.2 * a.cos(), y + 2.0 + 7.2 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, st));
            p.circle_filled(Pos2::new(x, y + 2.0), 1.6, col);
            p.line_segment([Pos2::new(x, y + 2.0), Pos2::new(x + 4.8, y - 2.5)], st);
        }
        ModeGlyph::Rocket => {
            let body = vec![
                Pos2::new(x, y - 7.5),
                Pos2::new(x + 3.8, y - 2.0),
                Pos2::new(x + 3.2, y + 4.2),
                Pos2::new(x - 3.2, y + 4.2),
                Pos2::new(x - 3.8, y - 2.0),
                Pos2::new(x, y - 7.5),
            ];
            p.add(egui::Shape::line(body, st));
            p.circle_filled(Pos2::new(x, y - 1.2), 1.3, col);
            p.line_segment([Pos2::new(x - 3.2, y + 2.2), Pos2::new(x - 6.0, y + 5.5)], st);
            p.line_segment([Pos2::new(x + 3.2, y + 2.2), Pos2::new(x + 6.0, y + 5.5)], st);
            p.line_segment([Pos2::new(x, y + 4.4), Pos2::new(x, y + 7.2)], st);
        }
        ModeGlyph::Sliders => {
            for (dy, kx) in [(-4.5_f32, 2.5_f32), (0.0, -2.5), (4.5, 3.0)] {
                p.line_segment([Pos2::new(x - 6.8, y + dy), Pos2::new(x + 6.8, y + dy)], st);
                p.circle_filled(Pos2::new(x + kx, y + dy), 2.0, BG_INSET);
                p.circle_stroke(Pos2::new(x + kx, y + dy), 2.0, st);
            }
        }
    }
}

pub fn paint_device_glyph(p: &Painter, center: Pos2, glyph: DeviceGlyph, col: Color32) {
    let st = Stroke::new(1.55_f32, col);
    let x = center.x;
    let y = center.y;
    match glyph {
        DeviceGlyph::Plug => {
            p.line_segment([Pos2::new(x - 2.8, y - 6.8), Pos2::new(x - 2.8, y - 2.8)], st);
            p.line_segment([Pos2::new(x + 2.8, y - 6.8), Pos2::new(x + 2.8, y - 2.8)], st);
            p.rect_stroke(
                Rect::from_min_max(Pos2::new(x - 5.2, y - 2.8), Pos2::new(x + 5.2, y + 3.0)),
                2.5,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x, y + 3.0), Pos2::new(x, y + 7.0)], st);
        }
        DeviceGlyph::Headphones => {
            // diadema curva superior con grosor + copas acolchadas redondeadas + microfono sutil
            let steps = 18usize;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / steps as f32);
                    Pos2::new(x + 6.4 * a.cos(), y - 0.3 + 6.4 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.85_f32, col)));
            let cup_fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 65);
            for cx_off in [-6.0_f32, 6.0_f32] {
                let r_cup = Rect::from_center_size(Pos2::new(x + cx_off, y + 2.4), Vec2::new(3.6, 6.2));
                p.rect_filled(r_cup, 1.8, cup_fill);
                p.rect_stroke(r_cup, 1.8, Stroke::new(1.4_f32, col), egui::StrokeKind::Middle);
            }
            p.line_segment(
                [Pos2::new(x - 5.2, y + 5.2), Pos2::new(x - 1.6, y + 6.8)],
                Stroke::new(1.3_f32, col),
            );
        }
        DeviceGlyph::Mouse => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(9.5, 14.5)),
                4.7,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x, y - 4.5), Pos2::new(x, y - 1.2)], st);
        }
        DeviceGlyph::Keyboard => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(15.5, 10.0)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            for dx in [-4.2_f32, -1.4, 1.4, 4.2] {
                p.circle_filled(Pos2::new(x + dx, y - 1.6), 0.9, col);
            }
            p.line_segment([Pos2::new(x - 3.8, y + 2.2), Pos2::new(x + 3.8, y + 2.2)], st);
        }
        DeviceGlyph::Gamepad => {
            // silueta limpia tipo mando de consola con agarres en angulo, cruceta y botones nitidos
            let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 44);
            let silhouette = vec![
                Pos2::new(x - 4.8, y - 4.0),
                Pos2::new(x + 4.8, y - 4.0),
                Pos2::new(x + 6.9, y - 1.5),
                Pos2::new(x + 7.4, y + 3.6),
                Pos2::new(x + 5.2, y + 4.7),
                Pos2::new(x + 3.0, y + 1.8),
                Pos2::new(x - 3.0, y + 1.8),
                Pos2::new(x - 5.2, y + 4.7),
                Pos2::new(x - 7.4, y + 3.6),
                Pos2::new(x - 6.9, y - 1.5),
            ];
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x - 4.8, y - 4.0),
                    Pos2::new(x + 4.8, y - 4.0),
                    Pos2::new(x + 6.8, y - 1.4),
                    Pos2::new(x + 3.0, y + 1.8),
                    Pos2::new(x - 3.0, y + 1.8),
                    Pos2::new(x - 6.8, y - 1.4),
                ],
                fill,
                Stroke::NONE,
            ));
            let mut outline = silhouette;
            outline.push(outline[0]);
            p.add(egui::Shape::line(outline, Stroke::new(1.45_f32, col)));
            // cruceta izquierda
            p.line_segment(
                [Pos2::new(x - 4.6, y - 1.1), Pos2::new(x - 2.2, y - 1.1)],
                Stroke::new(1.3_f32, col),
            );
            p.line_segment(
                [Pos2::new(x - 3.4, y - 2.3), Pos2::new(x - 3.4, y + 0.1)],
                Stroke::new(1.3_f32, col),
            );
            // dos botones a la derecha
            p.circle_filled(Pos2::new(x + 4.2, y - 1.7), 0.95, col);
            p.circle_filled(Pos2::new(x + 2.8, y - 0.3), 0.95, col);
        }
        DeviceGlyph::CpuChip => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(10.5, 10.5)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(4.5, 4.5)),
                1.0,
                st,
                egui::StrokeKind::Middle,
            );
            for d in [-2.6_f32, 2.6] {
                p.line_segment([Pos2::new(x + d, y - 8.0), Pos2::new(x + d, y - 5.3)], st);
                p.line_segment([Pos2::new(x + d, y + 5.3), Pos2::new(x + d, y + 8.0)], st);
                p.line_segment([Pos2::new(x - 8.0, y + d), Pos2::new(x - 5.3, y + d)], st);
                p.line_segment([Pos2::new(x + 5.3, y + d), Pos2::new(x + 8.0, y + d)], st);
            }
        }
        DeviceGlyph::Globe => {
            p.circle_stroke(Pos2::new(x, y), 7.2, st);
            p.line_segment([Pos2::new(x - 7.0, y), Pos2::new(x + 7.0, y)], st);
            p.line_segment([Pos2::new(x, y - 7.0), Pos2::new(x, y + 7.0)], st);
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(7.2, 13.8)),
                3.6,
                st,
                egui::StrokeKind::Middle,
            );
        }
        DeviceGlyph::FanSpin => {
            p.circle_filled(Pos2::new(x, y), 1.6, col);
            for k in 0..4 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.35;
                let p1 = Pos2::new(x + 2.0 * a.cos(), y + 2.0 * a.sin());
                let p2 = Pos2::new(x + 6.2 * a.cos(), y + 6.2 * a.sin());
                let p3 = Pos2::new(x + 4.8 * (a + 0.65).cos(), y + 4.8 * (a + 0.65).sin());
                p.add(egui::Shape::line(vec![p1, p2, p3], st));
            }
        }
        DeviceGlyph::RamChip => {
            // modulo dimm con 3 chips internos y pines inferiores con muesca central
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y - 1.0), Vec2::new(14.0, 7.6)),
                1.4,
                st,
                egui::StrokeKind::Middle,
            );
            for dx in [-3.8_f32, 0.0, 3.8] {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(x + dx, y - 1.0), Vec2::new(2.2, 3.6)),
                    0.5,
                    col,
                );
            }
            for dx in [-5.0_f32, -2.5, 2.5, 5.0] {
                p.line_segment([Pos2::new(x + dx, y + 3.0), Pos2::new(x + dx, y + 5.1)], st);
            }
        }
        DeviceGlyph::VramChip => {
            // chip de memoria de video (bga con pines y nucleo interno)
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::splat(9.8)),
                1.6,
                st,
                egui::StrokeKind::Middle,
            );
            p.rect_filled(
                Rect::from_center_size(Pos2::new(x, y), Vec2::splat(4.0)),
                0.7,
                col,
            );
            for d in [-2.6_f32, 2.6] {
                p.line_segment([Pos2::new(x + d, y - 6.8), Pos2::new(x + d, y - 5.0)], st);
                p.line_segment([Pos2::new(x + d, y + 5.0), Pos2::new(x + d, y + 6.8)], st);
                p.line_segment([Pos2::new(x - 6.8, y + d), Pos2::new(x - 5.0, y + d)], st);
                p.line_segment([Pos2::new(x + 5.0, y + d), Pos2::new(x + 6.8, y + d)], st);
            }
        }
        DeviceGlyph::GitHub => {
            let dark = Color32::from_rgb(9, 13, 23);
            p.circle_filled(Pos2::new(x, y), 7.2, col);
            p.circle_filled(Pos2::new(x, y - 0.5), 3.8, dark);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x - 3.4, y - 2.2),
                    Pos2::new(x - 2.5, y - 4.9),
                    Pos2::new(x - 0.9, y - 3.1),
                ],
                dark,
                Stroke::NONE,
            ));
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x + 3.4, y - 2.2),
                    Pos2::new(x + 2.5, y - 4.9),
                    Pos2::new(x + 0.9, y - 3.1),
                ],
                dark,
                Stroke::NONE,
            ));
            p.rect_filled(
                Rect::from_center_size(Pos2::new(x, y + 4.5), Vec2::new(3.6, 4.4)),
                1.2,
                dark,
            );
        }
        DeviceGlyph::Target => {
            p.circle_stroke(Pos2::new(x, y), 6.8, st);
            p.circle_stroke(Pos2::new(x, y), 3.6, st);
            p.circle_filled(Pos2::new(x, y), 1.2, col);
        }
        DeviceGlyph::Waves => {
            let pts = vec![
                Pos2::new(x - 7.5, y),
                Pos2::new(x - 4.8, y),
                Pos2::new(x - 2.5, y - 5.5),
                Pos2::new(x + 0.5, y + 5.8),
                Pos2::new(x + 3.2, y - 3.8),
                Pos2::new(x + 5.2, y),
                Pos2::new(x + 7.5, y),
            ];
            p.add(egui::Shape::line(pts, st));
        }
        DeviceGlyph::Music => paint_nav_icon(p, center, NavIcon::Audio, col),
        DeviceGlyph::Film => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(x, y), Vec2::new(14.0, 11.0)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([Pos2::new(x - 3.5, y - 5.5), Pos2::new(x - 3.5, y + 5.5)], st);
            p.line_segment([Pos2::new(x + 3.5, y - 5.5), Pos2::new(x + 3.5, y + 5.5)], st);
        }
        DeviceGlyph::Scale => {
            p.line_segment([Pos2::new(x - 6.5, y - 3.0), Pos2::new(x + 6.5, y - 3.0)], st);
            p.line_segment([Pos2::new(x, y - 6.0), Pos2::new(x, y + 6.0)], st);
            p.line_segment([Pos2::new(x - 3.5, y + 6.0), Pos2::new(x + 3.5, y + 6.0)], st);
        }
    }
}

pub fn icon_box(ui: &mut egui::Ui, icon: NavIcon, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 9.0, blend_dark(BG_INSET, col, 0.16));
    p.rect_stroke(
        rect,
        9.0,
        Stroke::new(1.0_f32, blend_dark(BORDER_LINE, col, 0.35)),
        egui::StrokeKind::Inside,
    );
    paint_nav_icon(p, rect.center(), icon, col);
}

pub fn device_icon_box(ui: &mut egui::Ui, glyph: DeviceGlyph, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 10.0, blend_dark(BG_INSET, col, 0.16));
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, blend_dark(BORDER_LINE, col, 0.32)),
        egui::StrokeKind::Inside,
    );
    paint_device_glyph(p, rect.center(), glyph, col);
}

// item del rail lateral identico a docs/captura-inicio.png y captura-pantalla.png (fondo oscuro #131b2e + borde blanco 1.6px + icono cian)
pub fn rail_nav_item(ui: &mut egui::Ui, icon: NavIcon, label: &str, active: bool) -> bool {
    let desired = Vec2::new(ui.available_width(), 54.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let box_rect = rect.shrink2(Vec2::new(1.5, 1.0));

    if active {
        p.rect_filled(box_rect, 13.5, Color32::from_rgb(19, 27, 46));
        p.rect_stroke(
            box_rect,
            13.5,
            Stroke::new(1.65_f32, Color32::from_rgb(241, 245, 249)),
            egui::StrokeKind::Inside,
        );
    } else if resp.hovered() {
        p.rect_filled(box_rect, 13.5, Color32::from_rgb(14, 20, 35));
    }

    let ic_col = if active {
        accent()
    } else if resp.hovered() {
        TEXT_MAIN
    } else {
        TEXT_DIM
    };
    let txt_col = if active || resp.hovered() {
        Color32::WHITE
    } else {
        TEXT_DIM
    };

    paint_nav_icon(
        p,
        Pos2::new(box_rect.center().x, box_rect.top() + 18.5),
        icon,
        ic_col,
    );
    p.text(
        Pos2::new(box_rect.center().x, box_rect.bottom() - 11.5),
        egui::Align2::CENTER_CENTER,
        label,
        if active { f_sb(10.5) } else { f_r(10.5) },
        txt_col,
    );
    resp.clicked()
}

// anillo bento 72x72 con pista oscura #182235 (sin gris lavado)
pub fn mini_ring_gauge(ui: &mut egui::Ui, pct: f32, color: Color32) {
    let size = 72.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let r = 28.5;
    let stroke_w = 6.2_f32;
    let steps = 56usize;

    let track_pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = std::f32::consts::TAU * (i as f32 / steps as f32);
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(
        track_pts,
        Stroke::new(stroke_w, Color32::from_rgb(24, 34, 54)),
    ));

    let cl = (pct / 100.0).clamp(0.0, 1.0);
    if cl > 0.01 {
        let n = ((steps as f32) * cl).round().max(1.0) as usize;
        let start = -std::f32::consts::FRAC_PI_2;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = start + std::f32::consts::TAU * (i as f32 / steps as f32);
                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        if let Some(&first) = pts.first() {
            p.circle_filled(first, stroke_w * 0.5, color);
        }
        if let Some(&last) = pts.last() {
            p.circle_filled(last, stroke_w * 0.5, color);
        }
        p.add(egui::Shape::line(pts, Stroke::new(stroke_w, color)));
    }

    p.text(
        c,
        egui::Align2::CENTER_CENTER,
        format!("{:.0}%", pct.clamp(0.0, 100.0)),
        f_b(14.0),
        Color32::WHITE,
    );
}

pub fn big_health_ring(ui: &mut egui::Ui, score: u8, color: Color32) {
    let size = 118.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let r = 48.0;
    let stroke_w = 8.8_f32;
    let steps = 64usize;

    let track: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = std::f32::consts::TAU * (i as f32 / steps as f32);
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(
        track,
        Stroke::new(stroke_w, Color32::from_rgb(24, 34, 54)),
    ));

    let cl = (score as f32 / 100.0).clamp(0.0, 1.0);
    if cl > 0.01 {
        let n = ((steps as f32) * cl).round().max(1.0) as usize;
        let start = -std::f32::consts::FRAC_PI_2;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = start + std::f32::consts::TAU * (i as f32 / steps as f32);
                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        if let Some(&first) = pts.first() {
            p.circle_filled(first, stroke_w * 0.5, color);
        }
        if let Some(&last) = pts.last() {
            p.circle_filled(last, stroke_w * 0.5, color);
        }
        p.add(egui::Shape::line(pts, Stroke::new(stroke_w, color)));
    }

    p.text(
        Pos2::new(c.x, c.y - 7.0),
        egui::Align2::CENTER_CENTER,
        score.to_string(),
        f_b(31.0),
        Color32::WHITE,
    );
    p.text(
        Pos2::new(c.x, c.y + 15.0),
        egui::Align2::CENTER_CENTER,
        "salud",
        f_r(11.5),
        TEXT_DIM,
    );
}

// laptop gaming frontal con el logo oficial 256x256 de Vortex en la pantalla (sin circulos concentricos)
pub fn draw_laptop_illustration(ui: &mut egui::Ui) {
    let desired = Vec2::new(152.0, 92.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let p = ui.painter_at(rect);
    let ac = accent();

    let lid = Rect::from_min_max(
        Pos2::new(rect.left() + 21.0, rect.top() + 4.0),
        Pos2::new(rect.right() - 21.0, rect.bottom() - 18.0),
    );
    p.rect_filled(lid, 6.5, Color32::from_rgb(10, 14, 24));
    p.rect_stroke(
        lid,
        6.5,
        Stroke::new(1.4_f32, Color32::from_rgb(44, 58, 86)),
        egui::StrokeKind::Inside,
    );

    let panel = lid.shrink(4.5);
    p.rect_filled(panel, 3.5, Color32::from_rgb(5, 8, 15));
    let logo_r = Rect::from_center_size(
        Pos2::new(panel.center().x, panel.center().y - 3.5),
        Vec2::splat(32.0),
    );
    paint_v_logo(&p, logo_r);
    let bar = Rect::from_center_size(
        Pos2::new(panel.center().x, panel.bottom() - 7.5),
        Vec2::new(28.0, 2.2),
    );
    p.rect_filled(bar, 1.1, ac);

    let base_pts = vec![
        Pos2::new(lid.left() - 3.5, lid.bottom() + 2.0),
        Pos2::new(lid.right() + 3.5, lid.bottom() + 2.0),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 4.0),
        Pos2::new(rect.left() + 6.0, rect.bottom() - 4.0),
    ];
    p.add(egui::Shape::convex_polygon(
        base_pts,
        Color32::from_rgb(14, 20, 34),
        Stroke::new(1.2_f32, Color32::from_rgb(42, 56, 82)),
    ));
    let notch = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - 7.5),
        Vec2::new(26.0, 2.8),
    );
    p.rect_filled(notch, 1.4, Color32::from_rgb(38, 50, 74));
}

pub fn vortex_slider_i32(
    ui: &mut egui::Ui,
    val: &mut i32,
    range: RangeInclusive<i32>,
    col: Color32,
) -> (bool, bool) {
    vortex_slider_styled(ui, val, range, col, col)
}

pub fn vortex_slider_styled(
    ui: &mut egui::Ui,
    val: &mut i32,
    range: RangeInclusive<i32>,
    fill_col: Color32,
    ring_col: Color32,
) -> (bool, bool) {
    let lo = *range.start();
    let hi = (*range.end()).max(lo + 1);
    let w = ui.available_width().max(110.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let pad = 10.5;
    let track_w = (rect.width() - pad * 2.0).max(20.0);
    let x0 = rect.left() + pad;
    let cy = rect.center().y;

    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - x0) / track_w).clamp(0.0, 1.0);
        let next = (lo as f32 + t * (hi - lo) as f32).round() as i32;
        if next != *val {
            *val = next;
            changed = true;
        }
    }

    let frac = ((*val - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0);
    let thumb_x = x0 + frac * track_w;

    let p = ui.painter();
    let track = Rect::from_min_size(Pos2::new(x0, cy - 2.8), Vec2::new(track_w, 5.6));
    p.rect_filled(track, 2.8, Color32::from_rgb(24, 34, 54));
    if frac > 0.005 {
        let fill = Rect::from_min_size(track.min, Vec2::new(frac * track_w, 5.6));
        p.rect_filled(fill, 2.8, fill_col);
    }

    let r = if resp.dragged() || resp.hovered() { 8.5 } else { 7.5 };
    p.circle_filled(Pos2::new(thumb_x, cy), r + 3.0, ring_col);
    p.circle_filled(Pos2::new(thumb_x, cy), r - 1.2, Color32::WHITE);

    (changed, resp.drag_stopped() || resp.clicked())
}

pub fn vortex_eq_fader(ui: &mut egui::Ui, db: &mut f32, height: f32, col: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, height), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.double_clicked() {
        *db = 0.0;
        return true;
    }

    let pad = 10.0;
    let track_h = (rect.height() - pad * 2.0).max(40.0);
    let y0 = rect.top() + pad;
    let cx = rect.center().x;

    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = 1.0 - ((pos.y - y0) / track_h).clamp(0.0, 1.0);
        let raw = -12.0 + t * 24.0;
        let stepped = (raw * 2.0).round() / 2.0;
        if (stepped - *db).abs() > 0.05 {
            *db = stepped.clamp(-12.0, 12.0);
            changed = true;
        }
    }

    let frac = ((*db + 12.0) / 24.0).clamp(0.0, 1.0);
    let thumb_y = y0 + (1.0 - frac) * track_h;
    let mid_y = y0 + 0.5 * track_h;

    let p = ui.painter();
    p.line_segment(
        [Pos2::new(cx - 8.0, mid_y), Pos2::new(cx + 8.0, mid_y)],
        Stroke::new(1.0_f32, BORDER_HI),
    );
    let track = Rect::from_min_size(Pos2::new(cx - 2.5, y0), Vec2::new(5.0, track_h));
    p.rect_filled(track, 2.5, SURFACE_3);

    let top_fill = thumb_y.min(mid_y);
    let bot_fill = thumb_y.max(mid_y);
    if (bot_fill - top_fill) > 1.0 {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(cx - 2.5, top_fill), Pos2::new(cx + 2.5, bot_fill)),
            2.5,
            col,
        );
    }

    let r = if resp.dragged() || resp.hovered() { 7.5 } else { 6.5 };
    p.circle_filled(Pos2::new(cx, thumb_y), r + 2.2, col);
    p.circle_filled(Pos2::new(cx, thumb_y), r - 1.0, Color32::WHITE);

    changed
}

pub fn pill_switch(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let desired = Vec2::new(45.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let ac = accent();
    let bg = if *on {
        blend_dark(BG_INSET, ac, 0.58)
    } else {
        Color32::from_rgb(19, 27, 45)
    };
    let border = if *on { ac } else { BORDER_LINE };
    p.rect_filled(rect, 12.0, bg);
    p.rect_stroke(
        rect,
        12.0,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let cx = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), how_on);
    p.circle_filled(Pos2::new(cx, rect.center().y), 8.5, Color32::WHITE);
    resp.changed()
}

pub fn ps5_switch_with_label(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        let lbl = if *on { "Encendido" } else { "Apagado" };
        let col = if *on { OK_GREEN } else { TEXT_DIM };
        if pill_switch(ui, on) {
            ch = true;
        }
        ui.label(RichText::new(lbl).font(f_sb(12.0)).color(col));
    });
    ch
}

pub fn slim_bar(ui: &mut egui::Ui, pct: f32, color: Color32) {
    slim_bar_marked(ui, pct, color, None);
}

pub fn slim_bar_marked(
    ui: &mut egui::Ui,
    pct: f32,
    color: Color32,
    marker_frac: Option<(f32, &str)>,
) {
    let w = ui.available_width().max(32.0);
    let h = if marker_frac.is_some() { 16.0 } else { 5.5 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let bar_rect = Rect::from_min_size(rect.min, Vec2::new(w, 4.8));
    let p = ui.painter();
    p.rect_filled(bar_rect, 2.4, Color32::from_rgb(22, 31, 49));
    let fill_w = (w * (pct / 100.0).clamp(0.0, 1.0)).max(0.0);
    if fill_w > 1.5 {
        let mut mesh = egui::Mesh::default();
        let left_col = ACCENT_BLUE;
        let r_fill = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 4.8));
        let v0 = mesh.vertices.len() as u32;
        mesh.colored_vertex(r_fill.left_top(), left_col);
        mesh.colored_vertex(r_fill.right_top(), color);
        mesh.colored_vertex(r_fill.right_bottom(), color);
        mesh.colored_vertex(r_fill.left_bottom(), left_col);
        mesh.add_triangle(v0, v0 + 1, v0 + 2);
        mesh.add_triangle(v0, v0 + 2, v0 + 3);
        p.add(egui::Shape::mesh(mesh));
    }
    if let Some((mf, lbl)) = marker_frac {
        let mx = bar_rect.left() + w * mf.clamp(0.08, 0.92);
        p.text(
            Pos2::new(mx, bar_rect.bottom() + 6.0),
            egui::Align2::CENTER_CENTER,
            format!("▲ {lbl}"),
            f_r(9.5),
            TEXT_DIM,
        );
    }
}

pub fn sparkline(ui: &mut egui::Ui, history: &[f32], color: Color32, height: f32) {
    let w = ui.available_width().max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 7.0, Color32::from_rgb(7, 11, 21));
    p.rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0_f32, Color32::from_rgb(20, 29, 46)),
        egui::StrokeKind::Inside,
    );

    if history.len() < 2 {
        return;
    }
    let max_idx = (history.len() - 1) as f32;
    let pts: Vec<Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, &val)| {
            let x = rect.left() + 3.0 + (i as f32 / max_idx) * (rect.width() - 6.0);
            let y = rect.bottom() - 3.5 - (val.clamp(0.0, 100.0) / 100.0) * (rect.height() - 8.0);
            Pos2::new(x, y)
        })
        .collect();

    let fill_col = blend_dark(Color32::from_rgb(7, 11, 21), color, 0.22);
    let bot_y = rect.bottom() - 1.5;
    for pair in pts.windows(2) {
        let quad = vec![
            pair[0],
            pair[1],
            Pos2::new(pair[1].x, bot_y),
            Pos2::new(pair[0].x, bot_y),
        ];
        p.add(egui::Shape::convex_polygon(quad, fill_col, Stroke::NONE));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.75_f32, color)));
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    // tamano exacto para que nunca se estire a lo alto de la fila ni forme circulos gigantes
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), f_sb(11.0), color);
    let sz = Vec2::new((galley.size().x + 16.0).ceil(), 22.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(6),
        blend_dark(BG_INSET, color, 0.14),
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, blend_dark(BORDER_LINE, color, 0.42)),
        egui::StrokeKind::Inside,
    );
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    p.galley(text_pos, galley, color);
}

pub fn chip_pill(ui: &mut egui::Ui, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), f_sb(11.0), TEXT_DIM);
    let sz = Vec2::new((galley.size().x + 18.0).ceil(), 23.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(7), Color32::from_rgb(12, 18, 33));
    p.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, Color32::from_rgb(30, 42, 66)),
        egui::StrokeKind::Inside,
    );
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    p.galley(text_pos, galley, TEXT_DIM);
}

// pildora segmentada: inactiva en azul noche oscuro (#0c1221) y activa en blanco ps5 (#ffffff) igual a captura-pantalla.png
pub fn pill_choice_btn(ui: &mut egui::Ui, label: &str, active: bool, min_w: f32) -> bool {
    let fg = if active { PS5_DARK_TEXT } else { TEXT_MAIN };
    let bg = if active {
        Color32::WHITE
    } else {
        Color32::from_rgb(11, 17, 31)
    };
    let stroke = if active {
        Stroke::new(1.0_f32, Color32::WHITE)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(31, 43, 68))
    };
    let btn = egui::Button::new(
        RichText::new(label)
            .font(if active { f_b(12.0) } else { f_sb(12.0) })
            .color(fg),
    )
    .fill(bg)
    .stroke(stroke)
    .corner_radius(CornerRadius::same(99))
    .min_size(Vec2::new(min_w, 33.0));
    let r = ui.add(btn);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

pub fn primary_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let btn = egui::Button::new(RichText::new(label).font(f_b(12.5)).color(Color32::WHITE))
        .fill(accent_bg())
        .stroke(Stroke::new(1.2_f32, accent_muted()))
        .corner_radius(CornerRadius::same(99))
        .min_size(Vec2::new(0.0, 33.0));
    let r = ui.add(btn);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

pub fn secondary_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let btn = egui::Button::new(RichText::new(label).font(f_sb(12.0)).color(TEXT_MAIN))
        .fill(SURFACE_2)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(32, 44, 70)))
        .corner_radius(CornerRadius::same(99))
        .min_size(Vec2::new(0.0, 33.0));
    let r = ui.add(btn);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

pub fn danger_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let btn = egui::Button::new(RichText::new(label).font(f_sb(12.0)).color(ERR_RED))
        .fill(blend_dark(BG_CARD, ERR_RED, 0.16))
        .stroke(Stroke::new(1.0_f32, blend_dark(BORDER_LINE, ERR_RED, 0.50)))
        .corner_radius(CornerRadius::same(99))
        .min_size(Vec2::new(0.0, 33.0));
    let r = ui.add(btn);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

pub fn kv_row(ui: &mut egui::Ui, key: &str, val: &str, val_col: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).font(f_r(12.0)).color(TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(val)
                    .font(FontId::new(12.0, crate::theme::fam_sb()))
                    .color(val_col),
            );
        });
    });
}
