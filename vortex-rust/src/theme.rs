// motor visual oscuro obsidian/navy fiel a docs/captura-inicio.png, logo.svg y vortex_icon.ico (sin gris lavado por gamma de egui)
use eframe::egui::{
    self, epaint::RectShape, epaint::Shadow, pos2, Color32, ColorImage, CornerRadius, FontData,
    FontDefinitions, FontFamily, FontId, Margin, Painter, Pos2, Rect, Sense, Stroke, TextStyle,
    TextureHandle, TextureId, TextureOptions, Vec2,
};
use std::fs;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

pub const BG_CANVAS: Color32 = Color32::from_rgb(6, 10, 19);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(7, 11, 20);
pub const BG_CARD: Color32 = Color32::from_rgb(12, 17, 30);
pub const BG_INSET: Color32 = Color32::from_rgb(8, 12, 23);
pub const SURFACE_2: Color32 = Color32::from_rgb(14, 20, 35);
pub const SURFACE_3: Color32 = Color32::from_rgb(20, 28, 48);
pub const BORDER_LINE: Color32 = Color32::from_rgb(24, 35, 56);
pub const BORDER_HI: Color32 = Color32::from_rgb(45, 62, 94);
pub const TEXT_MAIN: Color32 = Color32::from_rgb(244, 247, 252);
pub const TEXT_DIM: Color32 = Color32::from_rgb(152, 168, 194);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(98, 114, 139);

pub const ACCENT: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(37, 99, 235);
pub const ACCENT_MUTED: Color32 = Color32::from_rgb(17, 94, 122);
pub const OK_GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const WARN_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ERR_RED: Color32 = Color32::from_rgb(244, 63, 94);

const VORTEX_ICO_BYTES: &[u8] = include_bytes!("../../vortex_icon.ico");

static ACTIVE_ACCENT_IDX: AtomicU8 = AtomicU8::new(0);
static MESH_TEX: OnceLock<TextureHandle> = OnceLock::new();
static HERO_TEX_SET: OnceLock<[TextureHandle; 5]> = OnceLock::new();
static LOGO_TEX: OnceLock<TextureHandle> = OnceLock::new();

pub fn sync_accent_key(key: &str) {
    let idx = match key {
        "omen" => 1,
        "violet" => 2,
        "emerald" => 3,
        "minimal" => 4,
        _ => 0,
    };
    ACTIVE_ACCENT_IDX.store(idx, Ordering::Relaxed);
}

pub fn accent_for_idx(idx: u8) -> Color32 {
    match idx {
        1 => Color32::from_rgb(244, 63, 94),
        2 => Color32::from_rgb(168, 85, 247),
        3 => Color32::from_rgb(16, 185, 129),
        4 => Color32::from_rgb(226, 232, 240),
        _ => ACCENT,
    }
}

pub fn accent() -> Color32 {
    accent_for_idx(ACTIVE_ACCENT_IDX.load(Ordering::Relaxed))
}

// mezcla directa en rgb oscuro para evitar que el gamma srgb de egui lave los colores hacia gris plomo
pub fn blend_dark(base: Color32, tint: Color32, frac: f32) -> Color32 {
    let f = frac.clamp(0.0, 1.0);
    let inv = 1.0 - f;
    Color32::from_rgb(
        (base.r() as f32 * inv + tint.r() as f32 * f).round() as u8,
        (base.g() as f32 * inv + tint.g() as f32 * f).round() as u8,
        (base.b() as f32 * inv + tint.b() as f32 * f).round() as u8,
    )
}

pub fn accent_bg() -> Color32 {
    blend_dark(BG_INSET, accent(), 0.17)
}

pub fn accent_muted() -> Color32 {
    blend_dark(BG_INSET, accent(), 0.56)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Navy,
    Hero,
    Violet,
}

pub fn fam_sb() -> FontFamily {
    FontFamily::Name("sb".into())
}
pub fn fam_b() -> FontFamily {
    FontFamily::Name("b".into())
}
pub fn fam_mb() -> FontFamily {
    FontFamily::Name("mb".into())
}
pub fn f_r(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn f_sb(size: f32) -> FontId {
    FontId::new(size, fam_sb())
}
pub fn f_b(size: f32) -> FontId {
    FontId::new(size, fam_b())
}
pub fn f_mb(size: f32) -> FontId {
    FontId::new(size, fam_mb())
}

fn load_font_any(fonts: &mut FontDefinitions, key: &str, paths: &[&str]) -> Option<String> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            fonts
                .font_data
                .insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
            return Some(key.to_string());
        }
    }
    None
}

// extrae el frame png de mayor resolucion (256x256) dentro de vortex_icon.ico
pub fn decode_best_vortex_logo_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let b = VORTEX_ICO_BYTES;
    if b.len() >= 22 && b[0] == 0 && b[1] == 0 && b[2] == 1 && b[3] == 0 {
        let count = u16::from_le_bytes([b[4], b[5]]) as usize;
        let mut best_area = 0u32;
        let mut best_slice: Option<&[u8]> = None;
        for i in 0..count {
            let off = 6 + i * 16;
            if off + 16 > b.len() {
                break;
            }
            let w = if b[off] == 0 { 256u32 } else { b[off] as u32 };
            let h = if b[off + 1] == 0 { 256u32 } else { b[off + 1] as u32 };
            let sz = u32::from_le_bytes([b[off + 8], b[off + 9], b[off + 10], b[off + 11]]) as usize;
            let doff =
                u32::from_le_bytes([b[off + 12], b[off + 13], b[off + 14], b[off + 15]]) as usize;
            if doff + sz <= b.len() && sz >= 8 && b[doff] == 0x89 && b[doff + 1] == 0x50 {
                let area = w * h;
                if area >= best_area {
                    best_area = area;
                    best_slice = Some(&b[doff..doff + sz]);
                }
            }
        }
        if let Some(png_bytes) = best_slice
            && let Ok(img) = image::load_from_memory(png_bytes)
        {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            return Some((w, h, rgba.into_raw()));
        }
    }
    let img = image::load_from_memory(b).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

// fondo ambiental oscuro profundo fiel a docs/captura-inicio.png (#060a13 + resplandores suaves sin gris)
fn build_ambient_mesh(ctx: &egui::Context) -> TextureHandle {
    let w = 220usize;
    let h = 150usize;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;

            let mut r = 6.0_f32;
            let mut g = 9.5_f32;
            let mut b = 18.0_f32;

            // resplandor cian/teal suave bajo la cabecera superior
            let d1 = (((fx - 0.38) * 1.15).powi(2) + ((fy - 0.06) * 1.8).powi(2)).sqrt();
            let t1 = (1.0 - d1 / 0.56).clamp(0.0, 1.0).powi(2) * 0.22;
            r += 16.0 * t1;
            g += 175.0 * t1;
            b += 205.0 * t1;

            // azul cobalto profundo arriba-derecha
            let d2 = (((fx - 0.86) * 1.2).powi(2) + ((fy - 0.16) * 1.4).powi(2)).sqrt();
            let t2 = (1.0 - d2 / 0.55).clamp(0.0, 1.0).powi(2) * 0.18;
            r += 32.0 * t2;
            g += 88.0 * t2;
            b += 215.0 * t2;

            // indigo nocturno abajo-derecha
            let d3 = (((fx - 0.76) * 1.1).powi(2) + ((fy - 0.86) * 1.3).powi(2)).sqrt();
            let t3 = (1.0 - d3 / 0.58).clamp(0.0, 1.0).powi(2) * 0.16;
            r += 62.0 * t3;
            g += 54.0 * t3;
            b += 185.0 * t3;

            px.push(Color32::from_rgb(
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
            ));
        }
    }
    ctx.load_texture(
        "vortex_dark_mesh",
        ColorImage {
            size: [w, h],
            pixels: px,
        },
        TextureOptions::LINEAR,
    )
}

// textura suave sin anillos concentricos para la tarjeta Hero segun el acento activo
fn build_hero_tex(ctx: &egui::Context, idx: u8) -> TextureHandle {
    let ac = accent_for_idx(idx);
    let w = 140usize;
    let h = 84usize;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let mut r = 11.0_f32;
            let mut g = 16.5_f32;
            let mut b = 29.0_f32;

            // halo suave detras de la laptop y la temperatura cpu (como en docs/captura-inicio.png)
            let d = (((fx - 0.67) * 1.15).powi(2) + ((fy - 0.28) * 1.45).powi(2)).sqrt();
            let t = (1.0 - d / 0.62).clamp(0.0, 1.0).powi(2) * 0.24;
            r += (ac.r() as f32) * t * 0.55;
            g += (ac.g() as f32) * t * 0.62;
            b += (ac.b() as f32) * t * 0.68;

            px.push(Color32::from_rgb(
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
            ));
        }
    }
    ctx.load_texture(
        format!("vortex_hero_bg_{idx}"),
        ColorImage {
            size: [w, h],
            pixels: px,
        },
        TextureOptions::LINEAR,
    )
}

pub fn setup_fonts_and_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let base_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let base_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let r = load_font_any(
        &mut fonts,
        "win_sans_r",
        &[
            r"C:\Windows\Fonts\Inter-Regular.ttf",
            r"C:\Windows\Fonts\SegUIVar.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ],
    );
    let sb = load_font_any(
        &mut fonts,
        "win_sans_sb",
        &[
            r"C:\Windows\Fonts\Inter-SemiBold.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
        ],
    );
    let b = load_font_any(
        &mut fonts,
        "win_sans_b",
        &[
            r"C:\Windows\Fonts\Inter-Bold.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
        ],
    );
    let sym = load_font_any(&mut fonts, "win_sym", &[r"C:\Windows\Fonts\seguisym.ttf"]);
    let m = load_font_any(
        &mut fonts,
        "consolas",
        &[
            r"C:\Windows\Fonts\CascadiaCode.ttf",
            r"C:\Windows\Fonts\consola.ttf",
        ],
    );
    let mb = load_font_any(
        &mut fonts,
        "consolas_b",
        &[
            r"C:\Windows\Fonts\CascadiaMono.ttf",
            r"C:\Windows\Fonts\consolab.ttf",
        ],
    );

    let chain = |first: &[Option<String>], tail: &[String]| -> Vec<String> {
        let mut v: Vec<String> = first.iter().flatten().cloned().collect();
        v.extend(tail.iter().cloned());
        v
    };
    fonts.families.insert(
        FontFamily::Proportional,
        chain(&[r.clone(), sym.clone()], &base_prop),
    );
    fonts.families.insert(
        fam_sb(),
        chain(&[sb, r.clone(), sym.clone()], &base_prop),
    );
    fonts
        .families
        .insert(fam_b(), chain(&[b, r, sym], &base_prop));
    fonts
        .families
        .insert(FontFamily::Monospace, chain(&[m.clone()], &base_mono));
    fonts
        .families
        .insert(fam_mb(), chain(&[mb, m], &base_mono));
    ctx.set_fonts(fonts);

    let _ = MESH_TEX.set(build_ambient_mesh(ctx));
    let _ = HERO_TEX_SET.set([
        build_hero_tex(ctx, 0),
        build_hero_tex(ctx, 1),
        build_hero_tex(ctx, 2),
        build_hero_tex(ctx, 3),
        build_hero_tex(ctx, 4),
    ]);
    if let Some((lw, lh, lraw)) = decode_best_vortex_logo_rgba() {
        let ci = ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], &lraw);
        let _ = LOGO_TEX.set(ctx.load_texture("vortex_logo_256", ci, TextureOptions::LINEAR));
    }

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Small, f_r(11.0)),
        (TextStyle::Body, f_r(13.0)),
        (TextStyle::Button, f_sb(12.5)),
        (TextStyle::Heading, f_b(20.0)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.slider_trailing_fill = true;
    v.panel_fill = BG_CANVAS;
    v.window_fill = BG_CARD;
    v.extreme_bg_color = BG_INSET;
    v.faint_bg_color = SURFACE_2;
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_DIM);
    v.widgets.inactive.bg_fill = SURFACE_2;
    v.widgets.inactive.weak_bg_fill = SURFACE_2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    v.widgets.inactive.corner_radius = CornerRadius::same(10);
    v.widgets.hovered.bg_fill = SURFACE_3;
    v.widgets.hovered.weak_bg_fill = SURFACE_3;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_HI);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    v.widgets.hovered.corner_radius = CornerRadius::same(10);
    v.widgets.active.bg_fill = Color32::WHITE;
    v.widgets.active.weak_bg_fill = Color32::WHITE;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(9, 13, 22));
    v.widgets.active.corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = ACCENT_MUTED;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.slider_width = 240.0;
    ctx.set_style(style);
}

fn mesh_tex_id() -> Option<TextureId> {
    MESH_TEX.get().map(|h| h.id())
}

fn active_hero_tex_id() -> Option<TextureId> {
    let idx = (ACTIVE_ACCENT_IDX.load(Ordering::Relaxed) as usize).min(4);
    HERO_TEX_SET.get().map(|arr| arr[idx].id())
}

pub fn vortex_logo_tex_id() -> Option<TextureId> {
    LOGO_TEX.get().map(|h| h.id())
}

pub fn paint_app_background(painter: &Painter, rect: Rect) {
    match mesh_tex_id() {
        Some(id) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.add(RectShape::filled(rect, 0.0, Color32::WHITE).with_texture(id, uv));
        }
        None => {
            painter.rect_filled(rect, 0.0, BG_CANVAS);
        }
    }
}

pub fn temp_color(temp: Option<f32>) -> Color32 {
    match temp {
        Some(t) if t >= 85.0 => ERR_RED,
        Some(t) if t >= 73.0 => WARN_AMBER,
        _ => accent(),
    }
}

// tarjeta obsidian navy profunda fiel a docs/captura-inicio.png (cero gris plomo, cero circulos concentricos)
pub struct Card {
    tone: Tone,
    pad: i8,
    min_h: f32,
}

pub fn card() -> Card {
    Card {
        tone: Tone::Navy,
        pad: 16,
        min_h: 0.0,
    }
}

impl Card {
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }

    pub fn pad(mut self, p: i8) -> Self {
        self.pad = p;
        self
    }

    pub fn min_height(mut self, h: f32) -> Self {
        self.min_h = h;
        self
    }

    pub fn show<R>(
        self,
        ui: &mut egui::Ui,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let shadow_idx = ui.painter().add(egui::Shape::Noop);
        let fill_idx = ui.painter().add(egui::Shape::Noop);
        let rim_idx = ui.painter().add(egui::Shape::Noop);

        let min_h = self.min_h;
        let cr = CornerRadius::same(16);
        let ac = accent();
        let border_col = match self.tone {
            Tone::Hero => blend_dark(BORDER_LINE, ac, 0.28),
            Tone::Violet => Color32::from_rgb(28, 38, 62),
            Tone::Navy => BORDER_LINE,
        };

        let resp = egui::Frame::new()
            .stroke(Stroke::new(1.0_f32, border_col))
            .corner_radius(cr)
            .inner_margin(Margin::same(self.pad))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if min_h > 0.0 {
                    ui.set_min_height(min_h);
                }
                add(ui)
            });

        let rect = resp.response.rect;
        let hovered = ui.rect_contains_pointer(rect);
        let shadow = Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
        };
        ui.painter().set(shadow_idx, shadow.as_shape(rect, cr));

        if self.tone == Tone::Hero
            && let Some(hid) = active_hero_tex_id()
        {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().set(
                fill_idx,
                RectShape::filled(rect, cr, Color32::WHITE).with_texture(hid, uv),
            );
        } else {
            let dark_fill = match (self.tone, hovered) {
                (Tone::Violet, true) => Color32::from_rgb(15, 22, 39),
                (Tone::Violet, false) => Color32::from_rgb(12, 18, 33),
                (_, true) => Color32::from_rgb(15, 21, 37),
                (_, false) => BG_CARD,
            };
            ui.painter()
                .set(fill_idx, RectShape::filled(rect, cr, dark_fill));
        }

        let rim = egui::Shape::line_segment(
            [
                Pos2::new(rect.left() + 16.0, rect.top() + 0.5),
                Pos2::new(rect.right() - 16.0, rect.top() + 0.5),
            ],
            Stroke::new(
                1.0_f32,
                if self.tone == Tone::Hero {
                    blend_dark(BORDER_LINE, ac, 0.42)
                } else {
                    Color32::from_rgb(33, 46, 72)
                },
            ),
        );
        ui.painter().set(rim_idx, rim);

        resp
    }
}

// sub-tarjetas oscuras obsidian (#080c17) fieles a Perifericos y Nucleos en docs/captura-inicio.png
pub fn inset_box() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_INSET)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(22, 32, 52)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 10))
}

// pinta el logo oficial de vortex (textura png 256x256 extraida de vortex_icon.ico / logo.svg)
pub fn paint_v_logo(p: &Painter, rect: Rect) {
    if let Some(id) = vortex_logo_tex_id() {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.add(RectShape::filled(rect, 0.0, Color32::WHITE).with_texture(id, uv));
        return;
    }
    let s = rect.width() / 64.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.left() + x * s, rect.top() + y * s);
    let left = vec![pt(14.0, 16.0), pt(26.0, 16.0), pt(35.0, 36.0), pt(32.0, 50.0)];
    let right = vec![pt(39.0, 16.0), pt(50.0, 16.0), pt(32.0, 50.0), pt(28.0, 38.0)];
    p.add(egui::Shape::convex_polygon(left, ACCENT_BLUE, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(right, ACCENT, Stroke::NONE));
}

pub fn draw_vortex_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    paint_v_logo(&p, rect);
}
