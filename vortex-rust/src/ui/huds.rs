// renderizado de los 2 huds flotantes con transparencia os real (ws_ex_layered + dwm round corners), iconos vectoriales y arrastre libre
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Margin, Painter, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2, ViewportBuilder, ViewportId, WindowLevel,
};
use std::collections::VecDeque;
use std::mem::size_of;
use std::ptr::null;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW,
    SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
};

use crate::backend::hardware::local_hms;
use crate::backend::overlays::corner_position;
use crate::backend::{EngineState, VortexBackend};
use crate::theme::{
    accent, f_b, f_r, ERR_RED, OK_GREEN, TEXT_DIM, TEXT_MAIN, WARN_AMBER,
};
use crate::widgets::{paint_device_glyph, paint_nav_icon, DeviceGlyph, NavIcon};

const SPOTIFY_GREEN: Color32 = Color32::from_rgb(29, 185, 84);
const SPOTIFY_GREEN_HI: Color32 = Color32::from_rgb(38, 217, 100);
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: i32 = 2;

pub struct HudViewportState {
    pub cover_tex: Option<TextureHandle>,
    pub cover_key: String,
    pub cover_tint: Color32,
    pub hotkey_down: bool,
    pub last_game_alpha: (isize, i32),
    pub last_sp_alpha: (isize, i32),
    pub sp_drag_anchor: Option<(i32, i32, f32, f32)>,
    pub measured_hud_w: f32,
    pub fps_hist: VecDeque<f32>,
    pub last_fps_sample_t: f64,
    pub anim_cpu: f32,
    pub anim_gpu: f32,
    pub anim_ram: f32,
    pub anim_vram: f32,
    pub fan_angle: f32,
    pub last_anim_t: f64,
    pub sp_last_play_t: f64,
    pub sp_last_track_key: String,
}

impl Default for HudViewportState {
    fn default() -> Self {
        Self {
            cover_tex: None,
            cover_key: String::new(),
            cover_tint: SPOTIFY_GREEN,
            hotkey_down: false,
            last_game_alpha: (0, -1),
            last_sp_alpha: (0, -1),
            sp_drag_anchor: None,
            measured_hud_w: 0.0,
            fps_hist: VecDeque::with_capacity(20),
            last_fps_sample_t: 0.0,
            anim_cpu: 0.0,
            anim_gpu: 0.0,
            anim_ram: 0.0,
            anim_vram: 0.0,
            fan_angle: 0.0,
            last_anim_t: 0.0,
            sp_last_play_t: -1.0,
            sp_last_track_key: String::new(),
        }
    }
}

// aplica transparencia real dwm, no-activate y z-order topmost sin robar foco al juego en pantalla completa
fn sync_win32_hud_window(title: &str, opacity_pct: i32, cache: &mut (isize, i32)) {
    let clamped = opacity_pct.clamp(25, 100);
    unsafe {
        let wide: Vec<u16> = format!("{title}\0").encode_utf16().collect();
        let hwnd: HWND = FindWindowW(null(), wide.as_ptr());
        if hwnd.is_null() {
            return;
        }
        let raw = hwnd as isize;
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let want_ex = ex
            | (WS_EX_LAYERED as i32)
            | (WS_EX_NOACTIVATE as i32)
            | (WS_EX_TOPMOST as i32)
            | 0x0000_0080; // WS_EX_TOOLWINDOW
        if ex != want_ex {
            SetWindowLongW(hwnd, GWL_EXSTYLE, want_ex);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        if cache.0 == raw && cache.1 == clamped {
            return;
        }
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let alpha_byte = ((clamped as f32 / 100.0) * 255.0).round().clamp(60.0, 255.0) as u8;
        let _ = SetLayeredWindowAttributes(hwnd, 0, alpha_byte, LWA_ALPHA);

        let pref: i32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const i32 as *const _,
            size_of::<i32>() as u32,
        );
        *cache = (raw, clamped);
    }
}

// extrae un color dominante vibrante de la caratula para el halo ambiental del hud de spotify
fn sample_cover_tint(rgba: &[u8]) -> Color32 {
    if rgba.len() < 16 {
        return SPOTIFY_GREEN;
    }
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut cnt = 0u64;
    for px in rgba.chunks_exact(4).step_by(19) {
        let (r, g, b) = (px[0] as u64, px[1] as u64, px[2] as u64);
        let lum = r + g + b;
        if (65..=690).contains(&lum) {
            r_sum += r;
            g_sum += g;
            b_sum += b;
            cnt += 1;
        }
    }
    if cnt == 0 {
        return SPOTIFY_GREEN;
    }
    Color32::from_rgb(
        (r_sum / cnt) as u8,
        (g_sum / cnt) as u8,
        (b_sum / cnt) as u8,
    )
}

fn cursor_screen_pos() -> (i32, i32) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        (pt.x, pt.y)
    }
}

fn temp_pill(ui: &mut egui::Ui, deg: Option<f32>, t_sec: f64, scale: f32) {
    let val = deg.map(|d| format!("{d:.0}°")).unwrap_or_else(|| "--".into());
    let base_col = match deg {
        Some(t) if t >= 85.0 => ERR_RED,
        Some(t) if t >= 73.0 => WARN_AMBER,
        _ => OK_GREEN,
    };
    let col = if deg.unwrap_or(0.0) >= 82.0 {
        let pulse = 0.72 + 0.28 * (t_sec * 4.5).sin() as f32;
        Color32::from_rgb(
            (base_col.r() as f32 * pulse) as u8,
            (base_col.g() as f32 * pulse) as u8,
            (base_col.b() as f32 * pulse) as u8,
        )
    } else {
        base_col
    };
    ui.label(RichText::new(val).font(f_b(13.0 * scale)).color(col));
}

fn sep(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 14.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.top() + 2.0),
            Pos2::new(rect.center().x, rect.bottom() - 2.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 46)),
    );
}

pub fn paint_animated_fan_rotor(p: &Painter, c: Pos2, rad: f32, angle: f32, col: Color32) {
    // aro exterior sutil y 5 aspas curvas tipo turbina
    p.circle_stroke(
        c,
        rad,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 120)),
    );
    let blades = 5usize;
    for k in 0..blades {
        let a = angle + (k as f32) * (std::f32::consts::TAU / blades as f32);
        let p0 = Pos2::new(c.x + a.cos() * (rad * 0.22), c.y + a.sin() * (rad * 0.22));
        let p1 = Pos2::new(
            c.x + (a + 0.38).cos() * (rad * 0.56),
            c.y + (a + 0.38).sin() * (rad * 0.56),
        );
        let p2 = Pos2::new(
            c.x + (a + 0.62).cos() * (rad * 0.84),
            c.y + (a + 0.62).sin() * (rad * 0.84),
        );
        let p3 = Pos2::new(
            c.x + (a + 0.14).cos() * (rad * 0.72),
            c.y + (a + 0.14).sin() * (rad * 0.72),
        );
        p.add(egui::Shape::convex_polygon(
            vec![p0, p1, p2, p3],
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 225),
            Stroke::NONE,
        ));
    }
    p.circle_filled(c, (rad * 0.24).max(1.5), col);
}

// iconos vectoriales nitidos del reproductor spotify (sin caracteres ascii rancios)
fn paint_prev_icon(p: &Painter, c: Pos2, col: Color32) {
    p.rect_filled(
        Rect::from_min_size(Pos2::new(c.x - 4.8, c.y - 4.2), Vec2::new(1.6, 8.4)),
        0.7,
        col,
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x + 4.4, c.y - 4.4),
            Pos2::new(c.x + 4.4, c.y + 4.4),
            Pos2::new(c.x - 2.2, c.y),
        ],
        col,
        Stroke::NONE,
    ));
}

fn paint_next_icon(p: &Painter, c: Pos2, col: Color32) {
    p.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x - 4.4, c.y - 4.4),
            Pos2::new(c.x + 2.2, c.y),
            Pos2::new(c.x - 4.4, c.y + 4.4),
        ],
        col,
        Stroke::NONE,
    ));
    p.rect_filled(
        Rect::from_min_size(Pos2::new(c.x + 3.2, c.y - 4.2), Vec2::new(1.6, 8.4)),
        0.7,
        col,
    );
}

fn paint_play_or_pause_icon(p: &Painter, c: Pos2, playing: bool, col: Color32) {
    if playing {
        p.rect_filled(
            Rect::from_min_size(Pos2::new(c.x - 3.6, c.y - 4.4), Vec2::new(2.4, 8.8)),
            0.9,
            col,
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(c.x + 1.2, c.y - 4.4), Vec2::new(2.4, 8.8)),
            0.9,
            col,
        );
    } else {
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 2.6, c.y - 4.6),
                Pos2::new(c.x + 4.6, c.y),
                Pos2::new(c.x - 2.6, c.y + 4.6),
            ],
            col,
            Stroke::NONE,
        ));
    }
}

fn paint_spotify_waves_logo(p: &Painter, c: Pos2) {
    p.circle_filled(c, 13.5, Color32::from_rgba_unmultiplied(29, 185, 84, 34));
    p.circle_stroke(
        c,
        13.5,
        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(29, 185, 84, 150)),
    );
    for (dy, half_w, arch, sw) in [
        (-3.6_f32, 7.2_f32, 1.8_f32, 1.85_f32),
        (0.2, 5.8, 1.4, 1.6),
        (3.7, 4.3, 1.0, 1.4),
    ] {
        let pts: Vec<Pos2> = (0..=10)
            .map(|i| {
                let t = (i as f32 / 10.0) * 2.0 - 1.0; // -1..1
                let x = c.x + t * half_w;
                let y = c.y + dy - (1.0 - t * t) * arch + t * 0.55;
                Pos2::new(x, y)
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(sw, SPOTIFY_GREEN)));
    }
}

pub fn hud_theme_palette(theme: &str, fg_exe: &str, fallback_ac: Color32) -> (Color32, Color32) {
    let eff = if theme == "auto" {
        let low = fg_exe.to_lowercase();
        if low.contains("valorant") || low.contains("league") {
            "competitivo"
        } else if low.contains("rocketleague") || low.contains("fortnite") || low.contains("overwatch") {
            "arena"
        } else if low.contains("cs2") || low.contains("r6") || low.contains("rainbow") {
            "ops"
        } else if low.contains("pubg") || low.contains("apex") {
            "tactico"
        } else if low.contains("minecraft") || low.contains("terraria") {
            "pixel"
        } else {
            "ps5"
        }
    } else {
        theme
    };
    match eff {
        "ps5" => (Color32::from_rgb(96, 165, 250), Color32::from_rgb(14, 18, 30)),
        "vortex" => (Color32::from_rgb(0, 229, 255), Color32::from_rgb(12, 16, 24)),
        "tactico" => (Color32::from_rgb(242, 169, 0), Color32::from_rgb(18, 18, 16)),
        "arena" => (Color32::from_rgb(46, 139, 255), Color32::from_rgb(16, 20, 32)),
        "ops" => (Color32::from_rgb(224, 163, 63), Color32::from_rgb(28, 36, 46)),
        "pixel" => (Color32::from_rgb(85, 255, 85), Color32::from_rgb(24, 26, 24)),
        "competitivo" => (Color32::from_rgb(255, 70, 85), Color32::from_rgb(15, 25, 35)),
        _ => (fallback_ac, Color32::from_rgb(11, 15, 26)),
    }
}

pub fn render_floating_huds(
    ctx: &egui::Context,
    backend: &VortexBackend,
    st: &EngineState,
    hud_state: &mut HudViewportState,
) {
    let fallback_ac = accent();
    let (_ac, hud_bg) = hud_theme_palette(&st.game_hud.theme, &st.fps_snap.fg_exe, fallback_ac);
    let scale = match st.game_hud.size.as_str() {
        "s" => 0.90_f32,
        "l" => 1.12_f32,
        _ => 1.0_f32,
    };
    let game_visible =
        st.game_hud.enabled && (!st.game_hud.only_in_games || st.fps_snap.fg_is_game);

    // 1. hud de rendimiento en juego con animaciones sutiles a 30 fps (pulso fps, sparkline, rotor ventilador, barras suaves)
    if game_visible {
        let now_t = ctx.input(|i| i.time);
        let dt = if hud_state.last_anim_t > 0.0 {
            ((now_t - hud_state.last_anim_t) as f32).clamp(0.001, 0.25)
        } else {
            0.033
        };
        hud_state.last_anim_t = now_t;

        let lerp_s = (dt * 7.5).clamp(0.05, 1.0);
        hud_state.anim_cpu += (st.hw.cpu_usage - hud_state.anim_cpu) * lerp_s;
        hud_state.anim_gpu += (st.hw.gpu_usage.unwrap_or(0.0) - hud_state.anim_gpu) * lerp_s;
        hud_state.anim_ram += (st.hw.ram_pct - hud_state.anim_ram) * lerp_s;
        let vram_pct = match (st.hw.gpu_vram_used_mb, st.hw.gpu_vram_total_mb) {
            (Some(u), Some(tot)) if tot > 0.0 => (u / tot) * 100.0,
            _ => 0.0,
        };
        hud_state.anim_vram += (vram_pct - hud_state.anim_vram) * lerp_s;

        let rpm_speed = match st.hw.fan1_rpm {
            Some(r) if r > 0 => (r as f32 / 1000.0).clamp(1.2, 6.5) * 2.1,
            _ => 2.2,
        };
        hud_state.fan_angle = (hud_state.fan_angle + dt * rpm_speed) % std::f32::consts::TAU;

        if let Some(f) = st.fps_snap.fps
            && now_t - hud_state.last_fps_sample_t >= 0.45
        {
            hud_state.last_fps_sample_t = now_t;
            hud_state.fps_hist.push_back(f as f32);
            if hud_state.fps_hist.len() > 18 {
                hud_state.fps_hist.pop_front();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(33));

        let g = &st.game_hud;
        let hp_bat = st.hw.usb_peripherals.iter().find_map(|p| p.battery_pct);
        let pad_bat = st.gamepad.battery_pct;

        let mut est_w = 28.0_f32;
        if g.show_fps {
            est_w += 84.0;
        }
        if g.show_cpu {
            est_w += 108.0;
        }
        if g.show_gpu {
            est_w += if st.hw.gpu_power_w.is_some() { 144.0 } else { 114.0 };
        }
        if g.show_vram && st.hw.gpu_vram_total_mb.unwrap_or(0.0) > 0.0 {
            est_w += 86.0;
        }
        if g.show_ram {
            est_w += 106.0;
        }
        if g.show_fan {
            est_w += 96.0;
        }
        if g.show_bat {
            if hp_bat.is_some() {
                est_w += 72.0;
            }
            if pad_bat.is_some() {
                est_w += 72.0;
            }
        }
        if g.show_sys {
            est_w += 68.0;
        }
        let hud_w = if hud_state.measured_hud_w > 120.0 {
            hud_state.measured_hud_w.clamp(180.0, 1080.0)
        } else {
            (est_w * scale).clamp(220.0, 1080.0)
        };
        let hud_h = (32.0 * scale).round();
        let (gx, gy) = corner_position(&g.corner, hud_w, hud_h, 0.0);

        let vp = ViewportBuilder::default()
            .with_title("Vortex Game HUD")
            .with_decorations(false)
            .with_always_on_top()
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(false)
            .with_taskbar(false)
            .with_resizable(false)
            .with_mouse_passthrough(true)
            .with_position([gx, gy])
            .with_inner_size([hud_w, hud_h]);

        let corner_rad = if g.style == "compact" { 6 } else { 10 };
        let card_bg = if matches!(g.theme.as_str(), "ps5" | "vortex" | "auto") {
            Color32::from_rgb(28, 33, 42)
        } else {
            hud_bg
        };
        let card_bd = Color32::from_rgb(52, 60, 74);
        let mut next_measured_w = hud_state.measured_hud_w;

        ctx.show_viewport_immediate(ViewportId::from_hash_of("vortex_game_hud"), vp, |vctx, _| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(card_bg)
                        .stroke(Stroke::new(1.0_f32, card_bd))
                        .corner_radius(CornerRadius::same(corner_rad))
                        .inner_margin(Margin::symmetric(10, 3)),
                )
                .show(vctx, |ui| {
                    let row_resp = ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.5 * scale;
                        let mut need_sep = false;

                        if st.game_hud.show_fps {
                            let (fps_txt, fps_col) = match st.fps_snap.fps {
                                Some(f) if f < 30 => (format!("{f}"), ERR_RED),
                                Some(f) if f < 45 => (format!("{f}"), WARN_AMBER),
                                Some(f) => (format!("{f}"), TEXT_MAIN),
                                None => ("--".into(), TEXT_MAIN),
                            };
                            ui.label(
                                RichText::new(fps_txt)
                                    .font(f_b(13.5 * scale))
                                    .color(fps_col),
                            );
                            ui.label(RichText::new("FPS").font(f_r(9.5 * scale)).color(TEXT_DIM));
                            need_sep = true;
                        }

                        if st.game_hud.show_cpu {
                            if need_sep {
                                sep(ui);
                            }
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0 * scale), Sense::hover());
                            paint_device_glyph(
                                ui.painter(),
                                ir.center(),
                                DeviceGlyph::CpuChip,
                                TEXT_MAIN,
                            );
                            temp_pill(ui, st.hw.cpu_temp, now_t, scale);
                            ui.label(
                                RichText::new(format!("{:.0}%", hud_state.anim_cpu))
                                    .font(f_b(13.0 * scale))
                                    .color(TEXT_MAIN),
                            );
                            need_sep = true;
                        }

                        if st.game_hud.show_gpu {
                            if need_sep {
                                sep(ui);
                            }
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0 * scale), Sense::hover());
                            paint_nav_icon(
                                ui.painter(),
                                ir.center(),
                                NavIcon::Display,
                                TEXT_MAIN,
                            );
                            temp_pill(ui, st.hw.gpu_temp, now_t, scale);
                            ui.label(
                                RichText::new(format!("{:.0}%", hud_state.anim_gpu))
                                    .font(f_b(13.0 * scale))
                                    .color(TEXT_MAIN),
                            );
                            need_sep = true;
                        }

                        if st.game_hud.show_vram
                            && let (Some(u), Some(tot)) =
                                (st.hw.gpu_vram_used_mb, st.hw.gpu_vram_total_mb)
                            && tot > 0.0
                        {
                            if need_sep {
                                sep(ui);
                            }
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0 * scale), Sense::hover());
                            paint_device_glyph(
                                ui.painter(),
                                ir.center(),
                                DeviceGlyph::VramChip,
                                TEXT_MAIN,
                            );
                            ui.label(
                                RichText::new(format!("{:.1}/{:.0}G", u / 1024.0, tot / 1024.0))
                                    .font(f_b(12.5 * scale))
                                    .color(TEXT_MAIN),
                            );
                            need_sep = true;
                        }

                        if st.game_hud.show_ram {
                            if need_sep {
                                sep(ui);
                            }
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0 * scale), Sense::hover());
                            paint_device_glyph(
                                ui.painter(),
                                ir.center(),
                                DeviceGlyph::RamChip,
                                TEXT_MAIN,
                            );
                            let ram_col = if hud_state.anim_ram >= 95.0 {
                                ERR_RED
                            } else if hud_state.anim_ram >= 90.0 {
                                WARN_AMBER
                            } else {
                                TEXT_MAIN
                            };
                            ui.label(
                                RichText::new(format!("{:.0}%", hud_state.anim_ram))
                                    .font(f_b(13.0 * scale))
                                    .color(ram_col),
                            );
                            need_sep = true;
                        }

                        if st.game_hud.show_fan {
                            if need_sep {
                                sep(ui);
                            }
                            let (fr, _) =
                                ui.allocate_exact_size(Vec2::splat(14.5 * scale), Sense::hover());
                            paint_animated_fan_rotor(
                                ui.painter(),
                                fr.center(),
                                6.0 * scale,
                                hud_state.fan_angle,
                                TEXT_MAIN,
                            );
                            let fan_txt = match (st.hw.fan1_rpm, st.hw.fan2_rpm) {
                                (Some(a), Some(b)) => format!("{} RPM", (a + b) / 2),
                                (Some(a), None) => format!("{a} RPM"),
                                _ => st
                                    .hw
                                    .gpu_fan_pct
                                    .map(|p| format!("{p}%"))
                                    .unwrap_or_else(|| "Auto".into()),
                            };
                            ui.label(
                                RichText::new(fan_txt)
                                    .font(f_b(12.5 * scale))
                                    .color(TEXT_MAIN),
                            );
                            need_sep = true;
                        }

                        if st.game_hud.show_bat && (hp_bat.is_some() || pad_bat.is_some()) {
                            if need_sep {
                                sep(ui);
                            }
                            if let Some(b_pct) = hp_bat {
                                let (hr, _) = ui.allocate_exact_size(
                                    Vec2::splat(16.0 * scale),
                                    Sense::hover(),
                                );
                                paint_device_glyph(
                                    ui.painter(),
                                    hr.center(),
                                    DeviceGlyph::Headphones,
                                    TEXT_MAIN,
                                );
                                let b_col = if b_pct < 20 {
                                    ERR_RED
                                } else if b_pct < 40 {
                                    WARN_AMBER
                                } else {
                                    TEXT_MAIN
                                };
                                ui.label(
                                    RichText::new(format!("{b_pct}%"))
                                        .font(f_b(13.5 * scale))
                                        .color(b_col),
                                );
                            }
                            if let Some(pad_bat) = pad_bat {
                                let (pr, _) = ui.allocate_exact_size(
                                    Vec2::splat(16.0 * scale),
                                    Sense::hover(),
                                );
                                paint_device_glyph(
                                    ui.painter(),
                                    pr.center(),
                                    DeviceGlyph::Gamepad,
                                    TEXT_MAIN,
                                );
                                let p_col = if pad_bat < 20 {
                                    ERR_RED
                                } else if pad_bat < 40 {
                                    WARN_AMBER
                                } else {
                                    TEXT_MAIN
                                };
                                let chg = if st.gamepad.battery_charging { "⚡" } else { "" };
                                ui.label(
                                    RichText::new(format!("{pad_bat}%{chg}"))
                                        .font(f_b(13.5 * scale))
                                        .color(p_col),
                                );
                            }
                            need_sep = true;
                        }

                        if st.game_hud.show_sys {
                            if need_sep {
                                sep(ui);
                            }
                            let hms = local_hms();
                            let hm = hms.get(..5).unwrap_or(&hms);
                            ui.label(RichText::new(hm).font(f_b(13.5 * scale)).color(TEXT_MAIN));
                        }
                    });
                    let content_w = row_resp.response.rect.width();
                    if content_w > 60.0 {
                        next_measured_w = (content_w + 26.0).ceil();
                    }
                });
        });
        hud_state.measured_hud_w = next_measured_w;

        sync_win32_hud_window(
            "Vortex Game HUD",
            st.game_hud.opacity,
            &mut hud_state.last_game_alpha,
        );
    } else {
        hud_state.last_game_alpha = (0, -1);
    }

    // 2. hud flotante de spotify alineado al modulo gamer y auto-ocultable tras pausa prolongada
    let now_sp_t = ctx.input(|i| i.time);
    let sp_track_id = format!("{}|{}", st.spotify_track.title, st.spotify_track.artist);
    if st.spotify_track.playing
        || sp_track_id != hud_state.sp_last_track_key
        || hud_state.sp_last_play_t < 0.0
    {
        hud_state.sp_last_play_t = now_sp_t;
        hud_state.sp_last_track_key = sp_track_id;
    }
    let sp_idle_hidden =
        !st.spotify_track.playing && (now_sp_t - hud_state.sp_last_play_t) > 15.0;

    let sp_visible = st.spotify_hud.enabled
        && (!st.spotify_hud.hide_when_closed || st.spotify_track.spotify_running)
        && (!st.spotify_hud.only_in_games || st.fps_snap.fg_is_game)
        && !sp_idle_hidden;

    if sp_visible {
        if !st.spotify_track.cover_key.is_empty()
            && st.spotify_track.cover_key != hud_state.cover_key
            && let Some((w, h, ref raw)) = st.spotify_track.cover_rgba
        {
            hud_state.cover_tint = sample_cover_tint(raw);
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], raw);
            hud_state.cover_tex =
                Some(ctx.load_texture("sp_cover_hud", ci, TextureOptions::LINEAR));
            hud_state.cover_key = st.spotify_track.cover_key.clone();
        } else if st.spotify_track.cover_rgba.is_none() {
            hud_state.cover_tex = None;
            hud_state.cover_key.clear();
            hud_state.cover_tint = SPOTIFY_GREEN;
        }

        let sp_w = 320.0;
        let sp_h = 36.0;
        let y_off = if game_visible && st.spotify_hud.corner == st.game_hud.corner {
            36.0
        } else {
            0.0
        };
        let (sx, sy) = st
            .spotify_hud
            .custom_pos
            .unwrap_or_else(|| corner_position(&st.spotify_hud.corner, sp_w, sp_h, y_off));
        let passthrough = st.spotify_hud.click_through_in_games && st.fps_snap.fg_is_game;

        let vp = ViewportBuilder::default()
            .with_title("Vortex Spotify HUD")
            .with_decorations(false)
            .with_always_on_top()
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(false)
            .with_taskbar(false)
            .with_resizable(false)
            .with_mouse_passthrough(passthrough)
            .with_position([sx, sy])
            .with_inner_size([sp_w, sp_h]);

        let track = st.spotify_track.clone();
        let cover_tex = hud_state.cover_tex.clone();
        let mut drag_new_pos: Option<(f32, f32)> = None;
        let mut drag_just_finished = false;
        let mut reset_corner = false;
        let mut sp_action: Option<&'static str> = None;
        let mut drag_anchor = hud_state.sp_drag_anchor;

        let sp_corner_rad = if st.game_hud.style == "compact" { 6 } else { 10 };
        ctx.show_viewport_immediate(ViewportId::from_hash_of("vortex_spotify_hud"), vp, |vctx, _| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(28, 33, 42))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 60, 74)))
                        .corner_radius(CornerRadius::same(sp_corner_rad))
                        .inner_margin(Margin::ZERO),
                )
                .show(vctx, |ui| {
                    let full = ui.max_rect();

                    // rueda del mouse encima del hud sube/baja volumen de spotify
                    let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll_y.abs() > 2.0 {
                        sp_action = Some(if scroll_y > 0.0 { "volup" } else { "voldown" });
                    }

                    // 1. caratula 24x24 redondeada (foto real de spotify o tile limpio)
                    let art_rect = Rect::from_min_size(
                        Pos2::new(full.left() + 6.0, full.center().y - 12.0),
                        Vec2::splat(24.0),
                    );
                    if let Some(ref tex) = cover_tex {
                        egui::Image::new((tex.id(), Vec2::splat(24.0)))
                            .corner_radius(CornerRadius::same(5))
                            .paint_at(ui, art_rect);
                    } else {
                        ui.painter().rect_filled(
                            art_rect,
                            CornerRadius::same(5),
                            Color32::from_rgb(41, 48, 59),
                        );
                        paint_spotify_waves_logo(ui.painter(), art_rect.center());
                    }

                    // 2. bloque derecho compacto: volumen (- 100% + con barra verde inferior)
                    let vol_area = Rect::from_min_size(
                        Pos2::new(full.right() - 70.0, full.center().y - 14.0),
                        Vec2::new(66.0, 28.0),
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(vol_area.left() - 3.5, full.top() + 8.0),
                            Pos2::new(vol_area.left() - 3.5, full.bottom() - 8.0),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(66, 74, 88)),
                    );

                    let vd_rect = Rect::from_min_size(
                        Pos2::new(vol_area.left(), vol_area.top() + 1.0),
                        Vec2::new(16.0, 22.0),
                    );
                    let vm_rect = Rect::from_min_size(
                        Pos2::new(vol_area.left() + 16.0, vol_area.top() + 1.0),
                        Vec2::new(34.0, 22.0),
                    );
                    let vu_rect = Rect::from_min_size(
                        Pos2::new(vol_area.right() - 16.0, vol_area.top() + 1.0),
                        Vec2::new(16.0, 22.0),
                    );

                    for (id_s, r_btn, act_name) in [
                        ("sp_vd", vd_rect, "voldown"),
                        ("sp_vm", vm_rect, "volmute"),
                        ("sp_vu", vu_rect, "volup"),
                    ] {
                        let resp = ui.interact(r_btn, ui.id().with(id_s), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            ui.painter().rect_filled(
                                r_btn.shrink(1.0),
                                CornerRadius::same(6),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                            );
                        }
                        if resp.clicked() {
                            sp_action = Some(act_name);
                        }
                    }

                    ui.painter().rect_filled(
                        Rect::from_center_size(vd_rect.center(), Vec2::new(7.5, 1.8)),
                        0.9,
                        TEXT_MAIN,
                    );
                    let vol_txt = if track.muted {
                        String::from("MUTE")
                    } else {
                        format!("{}%", track.volume_pct)
                    };
                    ui.painter().text(
                        vm_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        vol_txt,
                        f_b(if track.muted { 9.0 } else { 11.0 }),
                        if track.muted { ERR_RED } else { TEXT_MAIN },
                    );
                    ui.painter().rect_filled(
                        Rect::from_center_size(vu_rect.center(), Vec2::new(7.5, 1.8)),
                        0.9,
                        TEXT_MAIN,
                    );
                    ui.painter().rect_filled(
                        Rect::from_center_size(vu_rect.center(), Vec2::new(1.8, 7.5)),
                        0.9,
                        TEXT_MAIN,
                    );

                    // barra verde limpia debajo del porcentaje
                    let vbar_bg = Rect::from_min_size(
                        Pos2::new(vm_rect.left() + 2.0, vol_area.bottom() - 3.0),
                        Vec2::new(vm_rect.width() - 4.0, 2.0),
                    );
                    ui.painter().rect_filled(
                        vbar_bg,
                        1.2,
                        Color32::from_rgb(55, 62, 74),
                    );
                    let vfrac = if track.muted {
                        0.0
                    } else {
                        (track.volume_pct as f32 / 100.0).clamp(0.0, 1.0)
                    };
                    if vfrac > 0.02 {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                vbar_bg.min,
                                Vec2::new(vbar_bg.width() * vfrac, 2.5),
                            ),
                            1.2,
                            SPOTIFY_GREEN,
                        );
                    }

                    // 3. transporte compacto (|◀, circulo verde ▶ / ||, ▶|) con divisor izquierdo
                    let tr_cap = Rect::from_min_size(
                        Pos2::new(vol_area.left() - 80.0, full.center().y - 14.0),
                        Vec2::new(74.0, 28.0),
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(tr_cap.left() - 3.5, full.top() + 8.0),
                            Pos2::new(tr_cap.left() - 3.5, full.bottom() - 8.0),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(66, 74, 88)),
                    );

                    let prev_r = Rect::from_min_size(
                        Pos2::new(tr_cap.left() + 1.0, tr_cap.top() + 1.0),
                        Vec2::new(22.0, 26.0),
                    );
                    let play_r = Rect::from_center_size(tr_cap.center(), Vec2::splat(22.0));
                    let next_r = Rect::from_min_size(
                        Pos2::new(tr_cap.right() - 23.0, tr_cap.top() + 1.0),
                        Vec2::new(22.0, 26.0),
                    );

                    let pr_prev = ui.interact(prev_r, ui.id().with("sp_prev"), Sense::click());
                    if pr_prev.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            prev_r.shrink(2.0),
                            CornerRadius::same(7),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                        );
                    }
                    paint_prev_icon(ui.painter(), prev_r.center(), TEXT_MAIN);
                    if pr_prev.clicked() {
                        sp_action = Some("prev");
                    }

                    let pr_play = ui.interact(play_r, ui.id().with("sp_play"), Sense::click());
                    if pr_play.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().circle_filled(
                        play_r.center(),
                        10.5,
                        if pr_play.hovered() {
                            SPOTIFY_GREEN_HI
                        } else {
                            SPOTIFY_GREEN
                        },
                    );
                    paint_play_or_pause_icon(
                        ui.painter(),
                        play_r.center(),
                        track.playing,
                        Color32::from_rgb(8, 12, 18),
                    );
                    if pr_play.clicked() {
                        sp_action = Some("play");
                    }

                    let pr_next = ui.interact(next_r, ui.id().with("sp_next"), Sense::click());
                    if pr_next.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            next_r.shrink(2.0),
                            CornerRadius::same(7),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                        );
                    }
                    paint_next_icon(ui.painter(), next_r.center(), TEXT_MAIN);
                    if pr_next.clicked() {
                        sp_action = Some("next");
                    }

                    // 4. zona izquierda clicable/arrastrable (caratula + titulo + punto luminoso + artista)
                    let info_left = art_rect.right() + 7.0;
                    let info_right = (tr_cap.left() - 6.0).max(info_left + 32.0);
                    let drag_zone = Rect::from_min_max(
                        Pos2::new(full.left() + 4.0, full.top() + 4.0),
                        Pos2::new(info_right, full.bottom() - 4.0),
                    );
                    let drag_resp =
                        ui.interact(drag_zone, ui.id().with("sp_drag_zone"), Sense::click_and_drag());
                    if drag_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if drag_resp.secondary_clicked() {
                        reset_corner = true;
                    }
                    if drag_resp.drag_started() {
                        let (cx, cy) = cursor_screen_pos();
                        drag_anchor = Some((cx, cy, sx, sy));
                    }
                    if drag_resp.dragged()
                        && let Some((ax, ay, ox, oy)) = drag_anchor
                    {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        let (cx, cy) = cursor_screen_pos();
                        drag_new_pos = Some((ox + (cx - ax) as f32, oy + (cy - ay) as f32));
                    }
                    if drag_resp.drag_stopped() {
                        drag_anchor = None;
                        drag_just_finished = true;
                    }

                    let mut text_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_min_max(
                                Pos2::new(info_left, full.top() + 4.0),
                                Pos2::new(info_right, full.bottom() - 3.0),
                            ))
                            .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    );
                    text_ui.spacing_mut().item_spacing.y = 0.0;

                    let t_str = if !track.title.is_empty() {
                        track.title.as_str()
                    } else if track.spotify_running {
                        "Spotify en espera"
                    } else {
                        "Spotify cerrado"
                    };
                    text_ui.add(
                        egui::Label::new(RichText::new(t_str).font(f_b(11.0)).color(TEXT_MAIN))
                            .truncate(),
                    );

                    text_ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                        if track.playing {
                            ui.painter().circle_filled(
                                dr.center(),
                                3.6,
                                Color32::from_rgba_unmultiplied(29, 185, 84, 58),
                            );
                            ui.painter().circle_filled(dr.center(), 2.0, SPOTIFY_GREEN);
                        } else {
                            ui.painter().circle_filled(dr.center(), 2.0, TEXT_DIM);
                        }
                        let a_str = if !track.artist.is_empty() {
                            track.artist.as_str()
                        } else if track.playing {
                            "Reproduciendo"
                        } else {
                            "En pausa"
                        };
                        ui.add(
                            egui::Label::new(RichText::new(a_str).font(f_r(9.5)).color(TEXT_DIM))
                                .truncate(),
                        );
                    });
                });
        });

        hud_state.sp_drag_anchor = drag_anchor;

        if let Some(act) = sp_action {
            backend.spotify_action(act);
        }
        if reset_corner {
            let mut next = st.spotify_hud.clone();
            next.custom_pos = None;
            backend.update_spotify_hud(next);
        } else if let Some(pos) = drag_new_pos {
            if drag_just_finished {
                let mut next = st.spotify_hud.clone();
                next.custom_pos = Some(pos);
                backend.update_spotify_hud(next);
            } else if let Ok(mut g) = backend.state.lock() {
                g.spotify_hud.custom_pos = Some(pos);
            }
        } else if drag_just_finished {
            backend.update_spotify_hud(st.spotify_hud.clone());
        }

        sync_win32_hud_window(
            "Vortex Spotify HUD",
            st.spotify_hud.opacity,
            &mut hud_state.last_sp_alpha,
        );
    } else {
        hud_state.last_sp_alpha = (0, -1);
    }
}
