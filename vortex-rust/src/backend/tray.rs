// bandeja nativa win32 con menu contextual ps5 (clic derecho) y audio flyout eartrumpet (clic izquierdo) pre-creados (<1ms, 0 opengl lag)
use eframe::egui;
use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateBitmap, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint,
    FillRect, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, DIB_RGB_COLORS, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, PAINTSTRUCT,
    PS_NULL, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DispatchMessageW, DrawIconEx,
    FindWindowW, GetCursorPos, GetMessageW, GetWindowThreadProcessId, IsWindowVisible, LoadCursorW,
    LoadIconW, PostMessageW, RegisterClassExW, SetForegroundWindow, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, DI_NORMAL, HICON,
    HWND_TOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, IDI_APPLICATION, MSG, SPI_GETWORKAREA,
    SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_PAINT, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::backend::audio_startup::AudioOutputDevice;
use crate::backend::{EngineState, VortexBackend};

const WM_TRAY_CALLBACK: u32 = WM_APP + 42;
const WM_TRAY_QUIT: u32 = WM_APP + 43;
const WM_TRAY_RESTORE: u32 = WM_APP + 44;
const TRAY_UID: u32 = 2026;
const VK_ESCAPE_KEY: usize = 0x1B;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: i32 = 2;

static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static MENU_HWND: AtomicIsize = AtomicIsize::new(0);
static FLYOUT_HWND: AtomicIsize = AtomicIsize::new(0);
static SINGLE_MTX: AtomicIsize = AtomicIsize::new(0);
static TRAY_ADDED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Default)]
pub struct TrayEvents {
    pub restore_main: bool,
}

#[derive(Clone)]
enum MenuAction {
    OpenHub,
    SetProfile(&'static str),
    SetFan(&'static str),
    IdentifyMonitors,
    SetHz(String, u32),
    SetPrimaryMonitor(String, String),
    ConnectMonitor(String, String),
    DisconnectMonitor(String, String),
    SetProjection(&'static str, &'static str),
    ToggleGameHud,
    ToggleSpotifyHud,
    ToggleTempIcon,
    CleanRam,
    ExitApp,
}

#[derive(Clone)]
enum FlyoutAction {
    OpenHub,
    SetDefaultDevice(String),
    MuteDevice(String),
    SliderDevice {
        dev_id: String,
        x1: i32,
        x2: i32,
    },
    MuteApp {
        dev_id: String,
        pid: u32,
    },
    SliderApp {
        dev_id: String,
        pid: u32,
        x1: i32,
        x2: i32,
    },
    SetEq(&'static str),
}

struct MenuRuntime {
    win_w: i32,
    win_h: i32,
    hits: Vec<(RECT, MenuAction)>,
    hover_idx: Option<usize>,
    opened_at: Instant,
}

struct FlyoutRuntime {
    win_w: i32,
    win_h: i32,
    content_h: i32,
    scroll_y: i32,
    anchor_x: i32,
    anchor_y: i32,
    hits: Vec<(RECT, FlyoutAction)>,
    hover_idx: Option<usize>,
    drag_slider: Option<FlyoutAction>,
    icon_cache: HashMap<String, isize>,
    opened_at: Instant,
}

static TRAY_BRIDGE: OnceLock<Mutex<Option<(Arc<Mutex<TrayEvents>>, egui::Context)>>> =
    OnceLock::new();
static TRAY_BACKEND: OnceLock<Mutex<Option<VortexBackend>>> = OnceLock::new();
static MENU_RT: OnceLock<Mutex<MenuRuntime>> = OnceLock::new();
static FLYOUT_RT: OnceLock<Mutex<FlyoutRuntime>> = OnceLock::new();

fn menu_rt() -> &'static Mutex<MenuRuntime> {
    MENU_RT.get_or_init(|| {
        Mutex::new(MenuRuntime {
            win_w: 368,
            win_h: 520,
            hits: Vec::new(),
            hover_idx: None,
            opened_at: Instant::now(),
        })
    })
}

fn flyout_rt() -> &'static Mutex<FlyoutRuntime> {
    FLYOUT_RT.get_or_init(|| {
        Mutex::new(FlyoutRuntime {
            win_w: 372,
            win_h: 280,
            content_h: 280,
            scroll_y: 0,
            anchor_x: 1600,
            anchor_y: 1000,
            hits: Vec::new(),
            hover_idx: None,
            drag_slider: None,
            icon_cache: HashMap::new(),
            opened_at: Instant::now(),
        })
    })
}

pub fn invalidate_flyout_if_visible() {
    let f_hwnd = FLYOUT_HWND.load(Ordering::SeqCst) as HWND;
    if f_hwnd.is_null() {
        return;
    }
    unsafe {
        if IsWindowVisible(f_hwnd) != 0 {
            relayout_flyout_window(f_hwnd, false);
            InvalidateRect(f_hwnd, null(), 0);
        }
    }
}

pub fn attach_backend_to_tray(backend: VortexBackend) {
    let lock = TRAY_BACKEND.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some(backend);
    }
}

fn get_backend() -> Option<VortexBackend> {
    TRAY_BACKEND
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|g| g.clone())
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn accent_rgb(key: &str) -> (u8, u8, u8) {
    match key {
        "omen" => (244, 63, 94),
        "violet" => (168, 85, 247),
        "emerald" => (16, 185, 129),
        "minimal" => (226, 232, 240),
        _ => (34, 211, 238),
    }
}

// paleta exacta de tray_menu.py y audio_flyout.py (playstation 5 console glass)
const COL_BG: COLORREF = rgb(13, 18, 32);
const COL_CARD: COLORREF = rgb(21, 28, 46);
const COL_CARD_ACTIVE: COLORREF = rgb(25, 34, 56);
const COL_CARD_BD: COLORREF = rgb(38, 49, 77);
const COL_OUTER_BD: COLORREF = rgb(58, 74, 112);
const COL_SEG_BG: COLORREF = rgb(11, 15, 27);
const COL_MON_ROW: COLORREF = rgb(27, 35, 56);
const COL_BTN: COLORREF = rgb(28, 37, 59);
const COL_BTN_HOV: COLORREF = rgb(42, 54, 84);
const COL_TRACK: COLORREF = rgb(42, 53, 82);
const COL_SW_OFF: COLORREF = rgb(44, 54, 80);
const COL_WHITE: COLORREF = rgb(255, 255, 255);
const COL_TEXT: COLORREF = rgb(244, 246, 251);
const COL_DARK_TEXT: COLORREF = rgb(11, 13, 20);
const COL_MUTED: COLORREF = rgb(154, 163, 184);
const COL_SUB: COLORREF = rgb(180, 188, 205);
const COL_GREEN: COLORREF = rgb(74, 222, 128);
const COL_AMBER: COLORREF = rgb(251, 191, 36);
const COL_RED: COLORREF = rgb(248, 113, 113);
const COL_RED_BG: COLORREF = rgb(48, 24, 38);
const COL_RED_HOV: COLORREF = rgb(72, 28, 46);
const COL_RED_BD: COLORREF = rgb(150, 52, 74);

fn to_wide_fixed<const N: usize>(s: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (i, c) in s.encode_utf16().take(N.saturating_sub(1)).enumerate() {
        out[i] = c;
    }
    out
}

pub fn work_area_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let mut rc: RECT = zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut _, 0) != 0 {
            (rc.left, rc.top, rc.right, rc.bottom)
        } else {
            (0, 0, 1920, 1032)
        }
    }
}

fn pt_in_rect(rc: &RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

unsafe fn make_font(px: i32, weight: i32) -> HFONT {
    let face: Vec<u16> = "Segoe UI Variable Display\0".encode_utf16().collect();
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

unsafe fn draw_round_box(
    hdc: HDC,
    r: RECT,
    radius: i32,
    fill: Option<COLORREF>,
    border: Option<(COLORREF, i32)>,
) {
    unsafe {
        let brush: HBRUSH = match fill {
            Some(c) => CreateSolidBrush(c),
            None => windows_sys::Win32::Graphics::Gdi::GetStockObject(5) as HBRUSH, // HOLLOW_BRUSH
        };
        let pen = match border {
            Some((c, w)) => CreatePen(PS_SOLID, w, c),
            None => CreatePen(PS_NULL, 0, 0),
        };
        let old_b = SelectObject(hdc, brush as _);
        let old_p = SelectObject(hdc, pen as _);
        let d = (radius * 2).max(2);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, d, d);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        if fill.is_some() {
            DeleteObject(brush as _);
        }
        DeleteObject(pen as _);
    }
}

unsafe fn draw_circle(hdc: HDC, cx: i32, cy: i32, rad: i32, fill: COLORREF, ring: Option<(COLORREF, i32)>) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = match ring {
            Some((c, w)) => CreatePen(PS_SOLID, w, c),
            None => CreatePen(PS_NULL, 0, 0),
        };
        let ob = SelectObject(hdc, brush as _);
        let op = SelectObject(hdc, pen as _);
        Ellipse(hdc, cx - rad, cy - rad, cx + rad, cy + rad);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(brush as _);
        DeleteObject(pen as _);
    }
}

unsafe fn draw_txt(hdc: HDC, text: &str, mut r: RECT, col: COLORREF, font: HFONT, flags: u32) {
    unsafe {
        let old_f = SelectObject(hdc, font as _);
        SetTextColor(hdc, col);
        let wide: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut r, flags);
        SelectObject(hdc, old_f);
    }
}

unsafe fn draw_speaker_glyph(hdc: HDC, cx: i32, cy: i32, muted: bool, col: COLORREF) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, col);
        let op = SelectObject(hdc, pen as _);
        // cono de altavoz
        MoveToEx(hdc, cx - 6, cy - 2, null_mut());
        LineTo(hdc, cx - 3, cy - 2);
        LineTo(hdc, cx + 1, cy - 6);
        LineTo(hdc, cx + 1, cy + 6);
        LineTo(hdc, cx - 3, cy + 2);
        LineTo(hdc, cx - 6, cy + 2);
        LineTo(hdc, cx - 6, cy - 2);
        if muted {
            MoveToEx(hdc, cx + 4, cy - 3, null_mut());
            LineTo(hdc, cx + 9, cy + 3);
            MoveToEx(hdc, cx + 9, cy - 3, null_mut());
            LineTo(hdc, cx + 4, cy + 3);
        } else {
            MoveToEx(hdc, cx + 4, cy - 3, null_mut());
            LineTo(hdc, cx + 6, cy);
            LineTo(hdc, cx + 4, cy + 3);
            MoveToEx(hdc, cx + 7, cy - 5, null_mut());
            LineTo(hdc, cx + 9, cy);
            LineTo(hdc, cx + 7, cy + 5);
        }
        SelectObject(hdc, op);
        DeleteObject(pen as _);
    }
}

fn pick_quick_hz(avail: &[u32], cur: u32) -> Vec<u32> {
    if avail.len() <= 4 {
        return avail.to_vec();
    }
    let mut out = Vec::new();
    if avail.contains(&60) {
        out.push(60);
    } else if let Some(&f) = avail.first() {
        out.push(f);
    }
    for pref in [120u32, 144, 165, 180, 240] {
        if avail.contains(&pref) && !out.contains(&pref) && out.len() < 3 {
            out.push(pref);
        }
    }
    if cur > 0 && !out.contains(&cur) {
        out.push(cur);
    }
    if let Some(&last) = avail.last()
        && !out.contains(&last)
        && out.len() < 4
    {
        out.push(last);
    }
    out.sort();
    out.truncate(4);
    out
}

fn wake_and_restore_main_window() {
    unsafe {
        let title: Vec<u16> = "VortexCore Hub\0".encode_utf16().collect();
        let main_hwnd = FindWindowW(null(), title.as_ptr());
        if !main_hwnd.is_null() {
            ShowWindow(main_hwnd, SW_RESTORE);
            ShowWindow(main_hwnd, SW_SHOW);
            SetForegroundWindow(main_hwnd);
        }
    }
    if let Some(lock) = TRAY_BRIDGE.get()
        && let Ok(guard) = lock.lock()
        && let Some((ref ev, ref ctx)) = *guard
    {
        if let Ok(mut e) = ev.lock() {
            e.restore_main = true;
        }
        ctx.request_repaint();
    }
}

fn show_menu_popup_now(cursor_x: i32, cursor_y: i32) {
    let m_hwnd = MENU_HWND.load(Ordering::SeqCst) as HWND;
    let f_hwnd = FLYOUT_HWND.load(Ordering::SeqCst) as HWND;
    if m_hwnd.is_null() {
        return;
    }
    unsafe {
        if !f_hwnd.is_null() {
            ShowWindow(f_hwnd, SW_HIDE);
        }
        if IsWindowVisible(m_hwnd) != 0 {
            ShowWindow(m_hwnd, SW_HIDE);
            return;
        }

        let (mon_cnt, has_hz) = get_backend()
            .and_then(|b| b.state.lock().ok().map(|g| {
                let mc = g.monitors.len().min(4) as i32;
                let hh = g
                    .monitors
                    .iter()
                    .find(|m| m.attached && m.is_primary)
                    .or_else(|| g.monitors.iter().find(|m| m.attached))
                    .map(|m| !m.available_hz.is_empty())
                    .unwrap_or(false);
                (mc, hh)
            }))
            .unwrap_or((1, true));

        let disp_h = 30 + if has_hz { 36 } else { 0 } + (mon_cnt * 46 + 4) + 38;
        let total_h = 14 + 34 + 46 + 76 + 76 + disp_h + 8 + 122 + 36 + 14;
        let total_w = 368;

        if let Ok(mut rt) = menu_rt().lock() {
            rt.win_w = total_w;
            rt.win_h = total_h;
            rt.hover_idx = None;
            rt.opened_at = Instant::now();
        }

        let (wl, wt, wr, wb) = work_area_rect();
        let x = (cursor_x - total_w / 2).clamp(wl + 10, (wr - total_w - 10).max(wl));
        let y = (cursor_y - total_h - 10).clamp(wt + 10, (wb - total_h - 10).max(wt));

        SetWindowPos(m_hwnd, HWND_TOPMOST, x, y, total_w, total_h, SWP_SHOWWINDOW);
        ShowWindow(m_hwnd, SW_SHOW);
        SetForegroundWindow(m_hwnd);
        InvalidateRect(m_hwnd, null(), 0);
    }
}

fn effective_flyout_devices(st: &EngineState) -> Vec<AudioOutputDevice> {
    if !st.audio_devices.is_empty() {
        return st.audio_devices.clone();
    }
    vec![AudioOutputDevice {
        id: String::new(),
        name: if st.audio_device_name.is_empty() {
            String::from("Altavoces / Auriculares")
        } else {
            st.audio_device_name.clone()
        },
        is_default: true,
        volume_pct: st.master_vol,
        muted: st.master_muted,
        apps: st.audio_apps.clone(),
    }]
}

fn measure_flyout_content_h(st: &EngineState) -> i32 {
    let devs = effective_flyout_devices(st);
    let mut y = 44;
    for dev in &devs {
        let app_cnt = dev.apps.len().min(6) as i32;
        let apps_h = if app_cnt > 0 {
            12 + app_cnt * 36
        } else if dev.is_default {
            28
        } else {
            0
        };
        y += 66 + apps_h + 8;
    }
    y += 38; // barra eq
    let any_bat = st.gamepad.dualsense_connected
        || st.hw.usb_peripherals.iter().any(|p| p.battery_pct.is_some());
    if any_bat {
        y += 34;
    }
    y + 10
}

unsafe fn relayout_flyout_window(f_hwnd: HWND, reset_scroll: bool) {
    let content_h = get_backend()
        .and_then(|b| b.state.lock().ok().map(|g| measure_flyout_content_h(&g)))
        .unwrap_or(280);

    let (wl, wt, wr, wb) = work_area_rect();
    let max_h = (wb - wt - 24).clamp(240, 760);
    let total_w = 376;
    let total_h = content_h.min(max_h);

    let (ax, ay) = if let Ok(mut rt) = flyout_rt().lock() {
        rt.win_w = total_w;
        rt.win_h = total_h;
        rt.content_h = content_h;
        let max_sc = (content_h - total_h).max(0);
        if reset_scroll {
            rt.scroll_y = 0;
        } else {
            rt.scroll_y = rt.scroll_y.clamp(0, max_sc);
        }
        (rt.anchor_x, rt.anchor_y)
    } else {
        (wr - 40, wb - 10)
    };

    let x = (ax - total_w / 2).clamp(wl + 10, (wr - total_w - 10).max(wl));
    let y = (ay - total_h - 10).clamp(wt + 10, (wb - total_h - 10).max(wt));
    unsafe {
        SetWindowPos(
            f_hwnd,
            HWND_TOPMOST,
            x,
            y,
            total_w,
            total_h,
            windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
        );
    }
}

fn show_flyout_popup_now(cursor_x: i32, cursor_y: i32) {
    let f_hwnd = FLYOUT_HWND.load(Ordering::SeqCst) as HWND;
    let m_hwnd = MENU_HWND.load(Ordering::SeqCst) as HWND;
    if f_hwnd.is_null() {
        return;
    }
    unsafe {
        if !m_hwnd.is_null() {
            ShowWindow(m_hwnd, SW_HIDE);
        }
        if IsWindowVisible(f_hwnd) != 0 {
            ShowWindow(f_hwnd, SW_HIDE);
            return;
        }

        if let Some(backend) = get_backend() {
            backend.refresh_audio_devices_now();
        }

        if let Ok(mut rt) = flyout_rt().lock() {
            rt.anchor_x = cursor_x;
            rt.anchor_y = cursor_y;
            rt.hover_idx = None;
            rt.drag_slider = None;
            rt.scroll_y = 0;
            rt.opened_at = Instant::now();
        }

        relayout_flyout_window(f_hwnd, true);
        ShowWindow(f_hwnd, SW_SHOW);
        SetForegroundWindow(f_hwnd);
        InvalidateRect(f_hwnd, null(), 0);
    }
}

unsafe fn paint_ps5_menu(hwnd: HWND) {
    let Some(backend) = get_backend() else { return };
    let Ok(st) = backend.state.lock().map(|g| g.clone()) else { return };
    let (w, h, hover_idx) = menu_rt()
        .lock()
        .map(|rt| (rt.win_w, rt.win_h, rt.hover_idx))
        .unwrap_or((368, 520, None));

    let (ar, ag, ab) = accent_rgb(&st.accent_key);
    let col_acc = rgb(ar, ag, ab);

    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc_win = BeginPaint(hwnd, &mut ps);
        let hdc = CreateCompatibleDC(hdc_win);
        let bmp = CreateCompatibleBitmap(hdc_win, w, h);
        let old_bmp = SelectObject(hdc, bmp as _);
        SetBkMode(hdc, TRANSPARENT as i32);

        let bg_br = CreateSolidBrush(COL_BG);
        let full = rc(0, 0, w, h);
        FillRect(hdc, &full, bg_br);
        DeleteObject(bg_br as _);

        let f_title = make_font(13, 700);
        let f_sec = make_font(11, 700);
        let f_item = make_font(13, 600);
        let f_pill = make_font(12, 600);
        let f_sub = make_font(11, 400);

        let mut hits: Vec<(RECT, MenuAction)> = Vec::new();
        let pad = 14;
        let cw = w - pad * 2;
        let mut y = 14;

        let add_pill = |hits_vec: &mut Vec<(RECT, MenuAction)>,
                        r: RECT,
                        radius: i32,
                        txt: &str,
                        act: MenuAction,
                        active: bool,
                        danger: bool,
                        subtle: bool| {
            let idx = hits_vec.len();
            let hov = hover_idx == Some(idx);
            let (fill, bd, fg) = if active {
                (Some(COL_WHITE), Some((COL_WHITE, 1)), COL_DARK_TEXT)
            } else if danger {
                (
                    Some(if hov { COL_RED_HOV } else { COL_RED_BG }),
                    Some((COL_RED_BD, 1)),
                    COL_RED,
                )
            } else if subtle {
                (
                    if hov { Some(COL_BTN_HOV) } else { None },
                    None,
                    if hov { COL_TEXT } else { COL_SUB },
                )
            } else {
                (
                    Some(if hov { COL_BTN_HOV } else { COL_BTN }),
                    Some((if hov { COL_OUTER_BD } else { COL_CARD_BD }, 1)),
                    COL_TEXT,
                )
            };
            if fill.is_some() || bd.is_some() {
                draw_round_box(hdc, r, radius, fill, bd);
            }
            draw_txt(
                hdc,
                txt,
                r,
                fg,
                f_pill,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            hits_vec.push((r, act));
        };

        // 1. cabecera: punto verde + VORTEXCORE HUB + pastilla termica
        draw_circle(hdc, pad + 6, y + 12, 4, COL_GREEN, None);
        draw_txt(
            hdc,
            "VORTEXCORE HUB",
            rc(pad + 16, y, pad + 185, y + 24),
            COL_TEXT,
            f_title,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let ct = st.hw.cpu_temp.map(|t| t.round() as i32);
        let gt = st.hw.gpu_temp.map(|t| t.round() as i32);
        let peak = ct.unwrap_or(0).max(gt.unwrap_or(0));
        let t_col = if peak >= 85 {
            COL_RED
        } else if peak >= 70 {
            COL_AMBER
        } else {
            COL_GREEN
        };
        let temp_str = format!(
            "CPU {}° · GPU {}°",
            ct.map(|v| v.to_string()).unwrap_or_else(|| "--".into()),
            gt.map(|v| v.to_string()).unwrap_or_else(|| "--".into())
        );
        let tw = 136;
        let tr = rc(pad + cw - tw, y, pad + cw, y + 24);
        draw_round_box(hdc, tr, 12, Some(COL_CARD), Some((COL_CARD_BD, 1)));
        draw_txt(
            hdc,
            &temp_str,
            tr,
            t_col,
            f_sec,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        y += 34;

        // boton principal blanco estilo ps5
        add_pill(
            &mut hits,
            rc(pad, y, pad + cw, y + 36),
            18,
            "Abrir VortexCore Hub  ↗",
            MenuAction::OpenHub,
            true,
            false,
            false,
        );
        y += 46;

        // 2. modo de energia (.seg estilo ps5)
        draw_round_box(
            hdc,
            rc(pad, y, pad + cw, y + 68),
            14,
            Some(COL_CARD),
            Some((COL_CARD_BD, 1)),
        );
        draw_txt(
            hdc,
            "MODO DE ENERGÍA",
            rc(pad + 12, y + 6, pad + cw - 12, y + 22),
            COL_MUTED,
            f_sec,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let in_x = pad + 10;
        let in_w = cw - 20;
        draw_round_box(
            hdc,
            rc(in_x, y + 25, in_x + in_w, y + 59),
            10,
            Some(COL_SEG_BG),
            None,
        );
        let pw = (in_w - 8) / 3;
        for (i, (pid, lbl)) in [
            ("ECO", "Silencioso"),
            ("DEFAULT", "Equilibrado"),
            ("PERFORMANCE", "Rendimiento"),
        ]
        .iter()
        .enumerate()
        {
            let px = in_x + 3 + (i as i32) * (pw + 1);
            let act = (*pid == "DEFAULT"
                && matches!(st.current_profile.as_str(), "DEFAULT" | "SILENT"))
                || st.current_profile == *pid;
            add_pill(
                &mut hits,
                rc(px, y + 28, px + pw, y + 56),
                8,
                lbl,
                MenuAction::SetProfile(pid),
                act,
                false,
                !act,
            );
        }
        y += 76;

        // 3. refrigeracion (.seg estilo ps5)
        draw_round_box(
            hdc,
            rc(pad, y, pad + cw, y + 68),
            14,
            Some(COL_CARD),
            Some((COL_CARD_BD, 1)),
        );
        let rpm_hdr = st
            .hw
            .fan1_rpm
            .map(|r| format!("REFRIGERACIÓN  ·  {r} RPM"))
            .unwrap_or_else(|| String::from("REFRIGERACIÓN"));
        draw_txt(
            hdc,
            &rpm_hdr,
            rc(pad + 12, y + 6, pad + cw - 12, y + 22),
            COL_MUTED,
            f_sec,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_round_box(
            hdc,
            rc(in_x, y + 25, in_x + in_w, y + 59),
            10,
            Some(COL_SEG_BG),
            None,
        );
        let is_turbo = st.hw.fan_mode.contains("TURBO");
        let fw = (in_w - 8) / 2;
        add_pill(
            &mut hits,
            rc(in_x + 3, y + 28, in_x + 3 + fw, y + 56),
            8,
            "Automático (BIOS)",
            MenuAction::SetFan("auto"),
            !is_turbo,
            false,
            is_turbo,
        );
        add_pill(
            &mut hits,
            rc(in_x + 5 + fw, y + 28, in_x + in_w - 3, y + 56),
            8,
            "Máximo (100%)",
            MenuAction::SetFan("max"),
            is_turbo,
            false,
            !is_turbo,
        );
        y += 76;

        // 4. pantallas y frecuencia (hz) con estado real activa/desconectada, hacer principal y conectar/desconectar
        let mons: Vec<_> = st.monitors.iter().take(4).cloned().collect();
        let active_cnt = mons.iter().filter(|m| m.attached).count();
        let prim_mon = mons
            .iter()
            .find(|m| m.attached && m.is_primary)
            .or_else(|| mons.iter().find(|m| m.attached));
        let cur_hz = prim_mon.map(|m| m.current_hz).unwrap_or(0);
        let hz_opts = prim_mon
            .map(|m| pick_quick_hz(&m.available_hz, m.current_hz))
            .unwrap_or_default();
        let disp_h = 30
            + if !hz_opts.is_empty() { 36 } else { 0 }
            + ((mons.len() as i32) * 46 + 4)
            + 38;
        draw_round_box(
            hdc,
            rc(pad, y, pad + cw, y + disp_h),
            14,
            Some(COL_CARD),
            Some((COL_CARD_BD, 1)),
        );
        let hdr_hz = if cur_hz > 0 {
            format!("PANTALLAS Y FRECUENCIA  ·  {cur_hz} HZ")
        } else {
            String::from("PANTALLAS Y FRECUENCIA")
        };
        draw_txt(
            hdc,
            &hdr_hz,
            rc(pad + 12, y + 6, pad + cw - 92, y + 24),
            COL_MUTED,
            f_sec,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        add_pill(
            &mut hits,
            rc(pad + cw - 88, y + 5, pad + cw - 10, y + 25),
            10,
            "Identificar",
            MenuAction::IdentifyMonitors,
            false,
            false,
            false,
        );
        let mut dy = y + 30;

        if !hz_opts.is_empty()
            && let Some(pm) = prim_mon
        {
            draw_round_box(
                hdc,
                rc(in_x, dy, in_x + in_w, dy + 30),
                9,
                Some(COL_SEG_BG),
                None,
            );
            let hw = (in_w - 6) / (hz_opts.len() as i32);
            for (i, &hz_v) in hz_opts.iter().enumerate() {
                let hx = in_x + 3 + (i as i32) * hw;
                let act = hz_v == cur_hz;
                add_pill(
                    &mut hits,
                    rc(hx, dy + 3, hx + hw - 1, dy + 27),
                    7,
                    &format!("{hz_v} Hz"),
                    MenuAction::SetHz(pm.device_name.clone(), hz_v),
                    act,
                    false,
                    !act,
                );
            }
            dy += 36;
        }

        for (idx, m) in mons.iter().enumerate() {
            let row_r = rc(in_x, dy, in_x + in_w, dy + 42);
            let bd = if m.attached && m.is_primary {
                (col_acc, 1)
            } else {
                (COL_CARD_BD, 1)
            };
            let fill = if m.attached { COL_MON_ROW } else { COL_SEG_BG };
            draw_round_box(hdc, row_r, 10, Some(fill), Some(bd));

            let title = format!("{} · {}", idx + 1, m.friendly_name);
            let sub = if m.attached {
                let badge = if m.is_primary {
                    "★ PRINCIPAL"
                } else if m.is_cloned {
                    "◈ DUPLICADA"
                } else {
                    "☆ HACER 1ª"
                };
                format!(
                    "{} × {} · {} Hz ({badge})",
                    m.width, m.height, m.current_hz
                )
            } else {
                String::from("Desconectada del escritorio")
            };

            draw_txt(
                hdc,
                &title,
                rc(in_x + 10, dy + 3, in_x + in_w - 94, dy + 22),
                if m.attached { COL_TEXT } else { COL_SUB },
                f_item,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            draw_txt(
                hdc,
                &sub,
                rc(in_x + 10, dy + 21, in_x + in_w - 94, dy + 40),
                if m.attached && m.is_primary {
                    col_acc
                } else if m.attached {
                    COL_SUB
                } else {
                    COL_MUTED
                },
                f_sub,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );

            if m.attached && !m.is_primary {
                hits.push((
                    rc(in_x, dy, in_x + in_w - 92, dy + 42),
                    MenuAction::SetPrimaryMonitor(m.device_name.clone(), m.friendly_name.clone()),
                ));
            }

            let btn_r = rc(in_x + in_w - 88, dy + 8, in_x + in_w - 6, dy + 34);
            if !m.attached {
                add_pill(
                    &mut hits,
                    btn_r,
                    13,
                    "Conectar",
                    MenuAction::ConnectMonitor(m.device_name.clone(), m.friendly_name.clone()),
                    true,
                    false,
                    false,
                );
            } else if active_cnt > 1 {
                add_pill(
                    &mut hits,
                    btn_r,
                    13,
                    "Desconectar",
                    MenuAction::DisconnectMonitor(m.device_name.clone(), m.friendly_name.clone()),
                    false,
                    true,
                    false,
                );
            } else {
                add_pill(
                    &mut hits,
                    btn_r,
                    13,
                    "Activa",
                    MenuAction::OpenHub,
                    true,
                    false,
                    false,
                );
            }
            dy += 46;
        }
        dy += 4;

        // modo de proyeccion segmentado con resaltado del modo activo
        draw_round_box(
            hdc,
            rc(in_x, dy, in_x + in_w, dy + 30),
            9,
            Some(COL_SEG_BG),
            None,
        );
        let pm_w = (in_w - 6) / 4;
        for (i, (pk, pl)) in [
            ("extend", "Extender"),
            ("internal", "Solo 1"),
            ("external", "Solo 2"),
            ("clone", "Duplicar"),
        ]
        .iter()
        .enumerate()
        {
            let px = in_x + 3 + (i as i32) * pm_w;
            let is_cur_proj = st.projection_mode == *pk;
            add_pill(
                &mut hits,
                rc(px, dy + 3, px + pm_w - 1, dy + 27),
                7,
                pl,
                MenuAction::SetProjection(pk, pl),
                is_cur_proj,
                false,
                !is_cur_proj,
            );
        }
        y += disp_h + 8;

        // 5. switches rapidos estilo ps5
        draw_round_box(
            hdc,
            rc(pad, y, pad + cw, y + 114),
            14,
            Some(COL_CARD),
            Some((COL_CARD_BD, 1)),
        );
        let mut ry = y + 6;
        let switches = [
            ("Overlay dentro del juego", MenuAction::ToggleGameHud, st.game_hud.enabled),
            ("HUD de Spotify", MenuAction::ToggleSpotifyHud, st.spotify_hud.enabled),
            ("Temperatura en icono de bandeja", MenuAction::ToggleTempIcon, st.tray_temp_icon),
        ];
        for (si, (lbl, act, is_on)) in switches.into_iter().enumerate() {
            let idx = hits.len();
            let row_rc = rc(pad + 6, ry, pad + cw - 6, ry + 33);
            if hover_idx == Some(idx) {
                draw_round_box(hdc, row_rc, 8, Some(COL_BTN_HOV), None);
            }
            draw_txt(
                hdc,
                lbl,
                rc(pad + 14, ry, pad + cw - 60, ry + 33),
                COL_TEXT,
                f_item,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let sw_r = rc(pad + cw - 50, ry + 6, pad + cw - 14, ry + 27);
            draw_round_box(
                hdc,
                sw_r,
                10,
                Some(if is_on { col_acc } else { COL_SW_OFF }),
                None,
            );
            let dot_x = if is_on { sw_r.right - 10 } else { sw_r.left + 10 };
            draw_circle(
                hdc,
                dot_x,
                (sw_r.top + sw_r.bottom) / 2,
                7,
                if is_on { COL_WHITE } else { COL_SUB },
                None,
            );
            hits.push((row_rc, act));
            ry += 34;
            if si < 2 {
                let div_br = CreateSolidBrush(COL_CARD_BD);
                FillRect(hdc, &rc(pad + 14, ry, pad + cw - 14, ry + 1), div_br);
                DeleteObject(div_br as _);
                ry += 1;
            }
        }
        y += 122;

        // 6. fila inferior: Liberar RAM + Salir
        let bw = (cw - 8) / 2;
        add_pill(
            &mut hits,
            rc(pad, y, pad + bw, y + 36),
            18,
            "Liberar RAM",
            MenuAction::CleanRam,
            false,
            false,
            false,
        );
        add_pill(
            &mut hits,
            rc(pad + bw + 8, y, pad + cw, y + 36),
            18,
            "Salir",
            MenuAction::ExitApp,
            false,
            true,
            false,
        );

        draw_round_box(hdc, rc(0, 0, w, h), 14, None, Some((COL_OUTER_BD, 1)));

        BitBlt(hdc_win, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
        for f in [f_title, f_sec, f_item, f_pill, f_sub] {
            DeleteObject(f as _);
        }
        SelectObject(hdc, old_bmp);
        DeleteObject(bmp as _);
        DeleteDC(hdc);
        EndPaint(hwnd, &ps);

        if let Ok(mut rt) = menu_rt().lock() {
            rt.hits = hits;
        }
    }
}

unsafe fn draw_ps5_slider(hdc: HDC, x1: i32, y_mid: i32, x2: i32, pct: i32, muted: bool, col_acc: COLORREF) {
    unsafe {
        draw_round_box(hdc, rc(x1, y_mid - 2, x2, y_mid + 2), 2, Some(COL_TRACK), None);
        let cl = pct.clamp(0, 100);
        let fw = ((x2 - x1) * cl) / 100;
        if fw > 1 {
            draw_round_box(
                hdc,
                rc(x1, y_mid - 2, x1 + fw, y_mid + 2),
                2,
                Some(if muted { COL_MUTED } else { COL_WHITE }),
                None,
            );
        }
        let cx = x1 + fw;
        draw_circle(
            hdc,
            cx,
            y_mid,
            6,
            if muted { COL_MUTED } else { COL_WHITE },
            Some((if muted { COL_TRACK } else { col_acc }, 2)),
        );
    }
}

fn resolve_app_hicon(exe_path: &str) -> Option<HICON> {
    if exe_path.is_empty() {
        return None;
    }
    if let Ok(rt) = flyout_rt().lock()
        && let Some(&cached) = rt.icon_cache.get(exe_path)
    {
        return if cached == 0 { None } else { Some(cached as HICON) };
    }
    let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut small_ic: HICON = null_mut();
    unsafe {
        let n = ExtractIconExW(wide.as_ptr(), 0, null_mut(), &mut small_ic, 1);
        let ptr_val = if n > 0 && !small_ic.is_null() {
            small_ic as isize
        } else {
            0
        };
        if let Ok(mut rt) = flyout_rt().lock() {
            rt.icon_cache.insert(exe_path.to_string(), ptr_val);
        }
        if ptr_val == 0 { None } else { Some(small_ic) }
    }
}

unsafe fn paint_ps5_flyout(hwnd: HWND) {
    let Some(backend) = get_backend() else { return };
    let Ok(st) = backend.state.lock().map(|g| g.clone()) else { return };
    let (w, h, content_h, scroll_y, hover_idx) = flyout_rt()
        .lock()
        .map(|rt| (rt.win_w, rt.win_h, rt.content_h, rt.scroll_y, rt.hover_idx))
        .unwrap_or((376, 280, 280, 0, None));

    let (ar, ag, ab) = accent_rgb(&st.accent_key);
    let col_acc = rgb(ar, ag, ab);

    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc_win = BeginPaint(hwnd, &mut ps);
        let hdc = CreateCompatibleDC(hdc_win);
        let bmp = CreateCompatibleBitmap(hdc_win, w, h);
        let old_bmp = SelectObject(hdc, bmp as _);
        SetBkMode(hdc, TRANSPARENT as i32);

        let bg_br = CreateSolidBrush(COL_BG);
        FillRect(hdc, &rc(0, 0, w, h), bg_br);
        DeleteObject(bg_br as _);

        let f_title = make_font(12, 700);
        let f_dev = make_font(13, 600);
        let f_app = make_font(12, 400);
        let f_num = make_font(13, 600);
        let f_small = make_font(11, 600);

        let mut hits: Vec<(RECT, FlyoutAction)> = Vec::new();
        let has_scroll = content_h > h;
        let pad = 10;
        let right_pad = if has_scroll { 15 } else { 10 };
        let card_w = w - pad - right_pad;

        // 1. tarjetas desplazables de TODAS las salidas de audio activas en windows
        let devs = effective_flyout_devices(&st);
        let mut y = 44 - scroll_y;

        for dev in &devs {
            let apps: Vec<_> = dev.apps.iter().take(6).cloned().collect();
            let apps_h = if !apps.is_empty() {
                12 + (apps.len() as i32) * 36
            } else if dev.is_default {
                28
            } else {
                0
            };
            let card_h = 66 + apps_h;
            let header_hit_idx = hits.len();
            let header_hov = hover_idx == Some(header_hit_idx);

            if y + card_h >= 38 && y <= h {
                let border = if dev.is_default {
                    Some((col_acc, 2))
                } else if header_hov {
                    Some((COL_OUTER_BD, 1))
                } else {
                    Some((COL_CARD_BD, 1))
                };
                let fill = if dev.is_default || header_hov {
                    COL_CARD_ACTIVE
                } else {
                    COL_CARD
                };
                draw_round_box(hdc, rc(pad, y, pad + card_w, y + card_h), 14, Some(fill), border);

                // icono puntos de agarre 2x3 + nombre limpio de la salida + pastilla ACTIVO / USAR
                let dot_col = if dev.is_default { col_acc } else { COL_MUTED };
                for gr in 0..3 {
                    for gc in 0..2 {
                        draw_circle(hdc, pad + 14 + gc * 5, y + 12 + gr * 5, 1, dot_col, None);
                    }
                }
                draw_txt(
                    hdc,
                    &dev.name,
                    rc(pad + 27, y + 7, pad + card_w - 72, y + 29),
                    COL_TEXT,
                    f_dev,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                let badge_rc = rc(pad + card_w - 66, y + 8, pad + card_w - 10, y + 26);
                if dev.is_default {
                    draw_round_box(hdc, badge_rc, 9, Some(COL_WHITE), Some((COL_WHITE, 1)));
                    draw_txt(
                        hdc,
                        "ACTIVO",
                        badge_rc,
                        COL_DARK_TEXT,
                        f_small,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                } else {
                    draw_round_box(
                        hdc,
                        badge_rc,
                        9,
                        Some(if header_hov { COL_BTN_HOV } else { COL_BTN }),
                        Some((if header_hov { col_acc } else { COL_CARD_BD }, 1)),
                    );
                    draw_txt(
                        hdc,
                        "USAR",
                        badge_rc,
                        if header_hov { COL_WHITE } else { COL_SUB },
                        f_small,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            }

            // clic en cualquier parte de la cabecera de una salida cambia el dispositivo predeterminado de windows
            if !dev.is_default && !dev.id.is_empty() && y + 30 > 38 {
                hits.push((
                    rc(pad, (y + 2).max(38), pad + card_w, y + 30),
                    FlyoutAction::SetDefaultDevice(dev.id.clone()),
                ));
            }

            // fila de volumen individual de este dispositivo
            let row_y = y + 31;
            let mute_rc = rc(pad + 10, row_y + 2, pad + 36, row_y + 28);
            if row_y + 30 >= 38 && row_y <= h {
                draw_round_box(hdc, mute_rc, 8, Some(COL_BTN), None);
                draw_speaker_glyph(
                    hdc,
                    (mute_rc.left + mute_rc.right) / 2,
                    (mute_rc.top + mute_rc.bottom) / 2,
                    dev.muted,
                    if dev.muted { COL_RED } else { COL_TEXT },
                );
            }
            if row_y + 28 > 38 {
                hits.push((mute_rc, FlyoutAction::MuteDevice(dev.id.clone())));
            }

            let sl_x1 = pad + 46;
            let sl_x2 = pad + card_w - 46;
            if row_y + 30 >= 38 && row_y <= h {
                draw_ps5_slider(
                    hdc,
                    sl_x1,
                    row_y + 15,
                    sl_x2,
                    dev.volume_pct,
                    dev.muted,
                    col_acc,
                );
                draw_txt(
                    hdc,
                    &dev.volume_pct.to_string(),
                    rc(sl_x2 + 6, row_y, pad + card_w - 10, row_y + 30),
                    if dev.muted { COL_MUTED } else { COL_TEXT },
                    f_num,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
            }
            if row_y + 30 > 38 {
                hits.push((
                    rc(sl_x1 - 6, row_y.max(38), sl_x2 + 6, row_y + 30),
                    FlyoutAction::SliderDevice {
                        dev_id: dev.id.clone(),
                        x1: sl_x1,
                        x2: sl_x2,
                    },
                ));
            }

            // subpanel oscuro de aplicaciones reproduciendo audio en esta salida
            if apps_h > 0 {
                let sy = y + 63;
                if y + card_h >= 38 && sy <= h {
                    draw_round_box(
                        hdc,
                        rc(pad + 5, sy, pad + card_w - 5, y + card_h - 5),
                        9,
                        Some(COL_SEG_BG),
                        None,
                    );
                }
                if apps.is_empty() {
                    if y + card_h >= 38 && sy <= h {
                        draw_txt(
                            hdc,
                            "Sin aplicaciones activas en este canal",
                            rc(pad + 14, sy, pad + card_w - 14, y + card_h - 5),
                            COL_MUTED,
                            f_app,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                } else {
                    let mut ay = sy + 5;
                    for app in &apps {
                        let am_rc = rc(pad + 11, ay + 5, pad + 35, ay + 29);
                        if ay + 34 >= 38 && ay <= h {
                            draw_round_box(hdc, am_rc, 6, Some(COL_BTN), None);
                            if let Some(hic) = resolve_app_hicon(&app.exe_path) {
                                DrawIconEx(
                                    hdc,
                                    am_rc.left + 4,
                                    am_rc.top + 4,
                                    hic,
                                    16,
                                    16,
                                    0,
                                    null_mut(),
                                    DI_NORMAL,
                                );
                            } else {
                                draw_speaker_glyph(
                                    hdc,
                                    (am_rc.left + am_rc.right) / 2,
                                    (am_rc.top + am_rc.bottom) / 2,
                                    app.muted,
                                    if app.muted { COL_RED } else { COL_MUTED },
                                );
                            }

                            draw_txt(
                                hdc,
                                &app.name,
                                rc(pad + 42, ay, pad + 156, ay + 34),
                                if app.muted { COL_MUTED } else { COL_TEXT },
                                f_app,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                        }
                        if ay + 29 > 38 {
                            hits.push((
                                am_rc,
                                FlyoutAction::MuteApp {
                                    dev_id: dev.id.clone(),
                                    pid: app.pid,
                                },
                            ));
                        }

                        let ax1 = pad + 162;
                        let ax2 = pad + card_w - 46;
                        if ay + 34 >= 38 && ay <= h {
                            draw_ps5_slider(
                                hdc,
                                ax1,
                                ay + 17,
                                ax2,
                                app.volume_pct,
                                app.muted,
                                col_acc,
                            );
                            draw_txt(
                                hdc,
                                &app.volume_pct.to_string(),
                                rc(ax2 + 6, ay, pad + card_w - 10, ay + 34),
                                if app.muted { COL_MUTED } else { COL_TEXT },
                                f_num,
                                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                            );
                        }
                        if ay + 34 > 38 {
                            hits.push((
                                rc(ax1 - 6, ay.max(38), ax2 + 6, ay + 34),
                                FlyoutAction::SliderApp {
                                    dev_id: dev.id.clone(),
                                    pid: app.pid,
                                    x1: ax1,
                                    x2: ax2,
                                },
                            ));
                        }
                        ay += 36;
                    }
                }
            }
            y += card_h + 8;
        }

        // 2. barra segmentada rapida de presets EQ estilo ps5
        if y + 32 >= 38 && y <= h {
            draw_round_box(
                hdc,
                rc(pad, y, pad + card_w, y + 32),
                10,
                Some(COL_SEG_BG),
                Some((COL_CARD_BD, 1)),
            );
        }
        let eq_items = [
            ("FPS (Pasos)", "FPS"),
            ("Bass Boost", "Bass"),
            ("Música Hi-Fi", "Música"),
            ("Cine", "Cine"),
            ("Plano (0 dB)", "Plano"),
        ];
        let pw = (card_w - 6) / 5;
        for (i, (full_p, short_lbl)) in eq_items.iter().enumerate() {
            let px = pad + 3 + (i as i32) * pw;
            let pr = rc(px, y + 3, px + pw - 1, y + 29);
            let is_act = if st.eq_enabled {
                st.active_eq_preset == *full_p
            } else {
                *short_lbl == "Plano"
            };
            if y + 32 >= 38 && y <= h {
                if is_act {
                    draw_round_box(hdc, pr, 7, Some(COL_WHITE), Some((COL_WHITE, 1)));
                }
                draw_txt(
                    hdc,
                    short_lbl,
                    pr,
                    if is_act { COL_DARK_TEXT } else { COL_MUTED },
                    f_small,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            if pr.bottom > 38 {
                hits.push((pr, FlyoutAction::SetEq(full_p)));
            }
        }
        y += 38;

        // 3. bateria en vivo de auriculares bluetooth / 2.4ghz y mando dualsense
        let mut bat_parts: Vec<String> = Vec::new();
        for pdev in &st.hw.usb_peripherals {
            if let Some(bp) = pdev.battery_pct {
                bat_parts.push(format!("{}: {bp}%", pdev.name));
            }
        }
        if st.gamepad.dualsense_connected {
            let ds_part = match st.gamepad.battery_pct {
                Some(b) => format!(
                    "DualSense ({}): {b}%{}",
                    st.gamepad.connection_type,
                    if st.gamepad.battery_charging { " ⚡" } else { "" }
                ),
                None => format!("DualSense ({})", st.gamepad.connection_type),
            };
            bat_parts.push(ds_part);
        }
        if !bat_parts.is_empty() && y + 26 >= 38 && y <= h {
            let bat_str = bat_parts.into_iter().take(2).collect::<Vec<_>>().join("  •  ");
            let br = rc(pad, y, pad + card_w, y + 26);
            draw_round_box(hdc, br, 8, Some(COL_SEG_BG), Some((COL_CARD_BD, 1)));
            draw_txt(
                hdc,
                &bat_str,
                br,
                COL_TEXT,
                f_small,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        // 4. cabecera superior fija (pinta encima del contenido desplazado para recorte limpio)
        let hdr_br = CreateSolidBrush(COL_BG);
        FillRect(hdc, &rc(0, 0, w, 38), hdr_br);
        DeleteObject(hdr_br as _);

        draw_circle(hdc, 16, 19, 4, COL_GREEN, None);
        let cnt_lbl = format!("VORTEX AUDIO ({})", devs.len());
        draw_txt(
            hdc,
            &cnt_lbl,
            rc(26, 0, 220, 37),
            COL_TEXT,
            f_title,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let hub_rc = rc(w - 110, 6, w - 10, 31);
        draw_round_box(hdc, hub_rc, 12, Some(COL_WHITE), Some((COL_WHITE, 1)));
        draw_txt(
            hdc,
            "Abrir Hub ↗",
            hub_rc,
            COL_DARK_TEXT,
            f_small,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        hits.push((hub_rc, FlyoutAction::OpenHub));

        let sep_br = CreateSolidBrush(COL_CARD_BD);
        FillRect(hdc, &rc(0, 37, w, 38), sep_br);
        DeleteObject(sep_br as _);

        // 5. barra de scroll lateral cuando hay varias salidas de audio
        if has_scroll {
            let sb_top = 42;
            let sb_bot = h - 8;
            let track_h = (sb_bot - sb_top).max(1);
            draw_round_box(hdc, rc(w - 7, sb_top, w - 3, sb_bot), 2, Some(COL_SEG_BG), None);
            let thumb_h = ((track_h as f32 * (h as f32 / content_h.max(1) as f32)).round() as i32)
                .clamp(24, track_h);
            let max_sc = (content_h - h).max(1);
            let thumb_y =
                sb_top + (((track_h - thumb_h) as f32) * (scroll_y as f32 / max_sc as f32)) as i32;
            draw_round_box(
                hdc,
                rc(w - 7, thumb_y, w - 3, thumb_y + thumb_h),
                2,
                Some(COL_MUTED),
                None,
            );
        }

        draw_round_box(hdc, rc(0, 0, w, h), 12, None, Some((COL_OUTER_BD, 1)));

        BitBlt(hdc_win, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
        for f in [f_title, f_dev, f_app, f_num, f_small] {
            DeleteObject(f as _);
        }
        SelectObject(hdc, old_bmp);
        DeleteObject(bmp as _);
        DeleteDC(hdc);
        EndPaint(hwnd, &ps);

        if let Ok(mut rt) = flyout_rt().lock() {
            rt.hits = hits;
        }
    }
}

fn apply_flyout_slider_drag(hwnd: HWND, act: &FlyoutAction, mouse_x: i32) {
    let Some(backend) = get_backend() else { return };
    match act {
        FlyoutAction::SliderDevice { dev_id, x1, x2 } => {
            let pct = (((mouse_x - *x1) as f32 / (*x2 - *x1).max(1) as f32).clamp(0.0, 1.0) * 100.0)
                .round() as i32;
            let unmute = if pct > 0 { Some(false) } else { None };
            if dev_id.is_empty() {
                backend.set_master_vol(pct, unmute);
            } else {
                backend.set_device_vol(dev_id.clone(), pct, unmute);
            }
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        FlyoutAction::SliderApp {
            dev_id,
            pid,
            x1,
            x2,
        } => {
            let pct = (((mouse_x - *x1) as f32 / (*x2 - *x1).max(1) as f32).clamp(0.0, 1.0) * 100.0)
                .round() as i32;
            let unmute = if pct > 0 { Some(false) } else { None };
            let did_opt = if dev_id.is_empty() {
                None
            } else {
                Some(dev_id.clone())
            };
            backend.set_device_app_vol(did_opt, *pid, pct, unmute);
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe {
                paint_ps5_menu(hwnd);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE as usize {
                let elapsed_ok = menu_rt()
                    .lock()
                    .map(|rt| rt.opened_at.elapsed().as_millis() > 160)
                    .unwrap_or(true);
                if elapsed_ok {
                    unsafe {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            0
        }
        WM_KEYDOWN if wparam == VK_ESCAPE_KEY => {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut changed = false;
            if let Ok(mut rt) = menu_rt().lock() {
                let next = rt.hits.iter().position(|(r, _)| pt_in_rect(r, x, y));
                if next != rt.hover_idx {
                    rt.hover_idx = next;
                    changed = true;
                }
            }
            if changed {
                unsafe {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hit = menu_rt().lock().ok().and_then(|rt| {
                rt.hits
                    .iter()
                    .find(|(r, _)| pt_in_rect(r, x, y))
                    .map(|(_, a)| a.clone())
            });
            if let Some(act) = hit
                && let Some(backend) = get_backend()
            {
                let mut keep_open = false;
                match act {
                    MenuAction::OpenHub => wake_and_restore_main_window(),
                    MenuAction::SetProfile(p) => {
                        backend.set_profile(p);
                        keep_open = true;
                    }
                    MenuAction::SetFan(m) => {
                        backend.set_fan_mode(m);
                        keep_open = true;
                    }
                    MenuAction::IdentifyMonitors => {
                        backend.identify_monitors();
                    }
                    MenuAction::SetHz(dev, hz) => {
                        backend.change_hz(dev, hz);
                    }
                    MenuAction::SetPrimaryMonitor(dev, name) => {
                        backend.make_monitor_primary(dev, name);
                    }
                    MenuAction::ConnectMonitor(dev, name) => {
                        backend.connect_monitor_on_side(dev, name, "right");
                    }
                    MenuAction::DisconnectMonitor(dev, name) => {
                        backend.disconnect_single_monitor(dev, name);
                    }
                    MenuAction::SetProjection(p, lbl) => {
                        backend.change_projection(p, lbl);
                    }
                    MenuAction::ToggleGameHud => {
                        if let Ok(g) = backend.state.lock() {
                            let mut c = g.game_hud.clone();
                            drop(g);
                            c.enabled = !c.enabled;
                            backend.update_game_hud(c);
                        }
                        keep_open = true;
                    }
                    MenuAction::ToggleSpotifyHud => {
                        if let Ok(g) = backend.state.lock() {
                            let mut c = g.spotify_hud.clone();
                            drop(g);
                            c.enabled = !c.enabled;
                            backend.update_spotify_hud(c);
                        }
                        keep_open = true;
                    }
                    MenuAction::ToggleTempIcon => {
                        let cur = backend.state.lock().map(|g| g.tray_temp_icon).unwrap_or(false);
                        backend.set_tray_temp_icon(!cur);
                        keep_open = true;
                    }
                    MenuAction::CleanRam => backend.clean_ram(),
                    MenuAction::ExitApp => backend.quit_app(),
                }
                unsafe {
                    if keep_open {
                        InvalidateRect(hwnd, null(), 0);
                    } else {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe {
                paint_ps5_flyout(hwnd);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE as usize {
                let elapsed_ok = flyout_rt()
                    .lock()
                    .map(|rt| rt.opened_at.elapsed().as_millis() > 160)
                    .unwrap_or(true);
                if elapsed_ok {
                    unsafe {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            0
        }
        WM_KEYDOWN if wparam == VK_ESCAPE_KEY => {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            let mut changed = false;
            if let Ok(mut rt) = flyout_rt().lock() {
                let max_sc = (rt.content_h - rt.win_h).max(0);
                if max_sc > 0 {
                    let step = if delta > 0 { -48 } else { 48 };
                    let next = (rt.scroll_y + step).clamp(0, max_sc);
                    if next != rt.scroll_y {
                        rt.scroll_y = next;
                        changed = true;
                    }
                }
            }
            if changed {
                unsafe {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hit = flyout_rt().lock().ok().and_then(|rt| {
                rt.hits
                    .iter()
                    .rfind(|(r, _)| pt_in_rect(r, x, y))
                    .map(|(_, a)| a.clone())
            });
            if let Some(act) = hit {
                match act {
                    FlyoutAction::SliderDevice { .. } | FlyoutAction::SliderApp { .. } => {
                        if let Ok(mut rt) = flyout_rt().lock() {
                            rt.drag_slider = Some(act.clone());
                        }
                        unsafe {
                            SetCapture(windows::Win32::Foundation::HWND(hwnd as isize));
                        }
                        apply_flyout_slider_drag(hwnd, &act, x);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let drag = flyout_rt().lock().ok().and_then(|rt| rt.drag_slider.clone());
            if let Some(act) = drag {
                apply_flyout_slider_drag(hwnd, &act, x);
            } else {
                let mut changed = false;
                if let Ok(mut rt) = flyout_rt().lock() {
                    let next = rt.hits.iter().rposition(|(r, _)| pt_in_rect(r, x, y));
                    if next != rt.hover_idx {
                        rt.hover_idx = next;
                        changed = true;
                    }
                }
                if changed {
                    unsafe {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let was_drag = flyout_rt()
                .lock()
                .ok()
                .and_then(|mut rt| rt.drag_slider.take());
            if let Some(act) = was_drag {
                unsafe {
                    let _ = ReleaseCapture();
                }
                apply_flyout_slider_drag(hwnd, &act, x);
                return 0;
            }

            let hit = flyout_rt().lock().ok().and_then(|rt| {
                rt.hits
                    .iter()
                    .rfind(|(r, _)| pt_in_rect(r, x, y))
                    .map(|(_, a)| a.clone())
            });
            if let Some(act) = hit
                && let Some(backend) = get_backend()
            {
                match act {
                    FlyoutAction::OpenHub => {
                        unsafe {
                            ShowWindow(hwnd, SW_HIDE);
                        }
                        wake_and_restore_main_window();
                    }
                    FlyoutAction::SetDefaultDevice(dev_id) => {
                        backend.set_default_audio_output(dev_id);
                        unsafe {
                            relayout_flyout_window(hwnd, false);
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                    FlyoutAction::MuteDevice(dev_id) => {
                        if dev_id.is_empty() {
                            let (v, m) = backend
                                .state
                                .lock()
                                .map(|g| (g.master_vol, g.master_muted))
                                .unwrap_or((80, false));
                            backend.set_master_vol(v, Some(!m));
                        } else {
                            let cur = backend.state.lock().ok().and_then(|g| {
                                g.audio_devices
                                    .iter()
                                    .find(|d| d.id.eq_ignore_ascii_case(&dev_id))
                                    .map(|d| (d.volume_pct, d.muted))
                            });
                            if let Some((v, m)) = cur {
                                backend.set_device_vol(dev_id, v, Some(!m));
                            }
                        }
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                    FlyoutAction::MuteApp { dev_id, pid } => {
                        let cur = backend.state.lock().ok().and_then(|g| {
                            g.audio_devices
                                .iter()
                                .find(|d| dev_id.is_empty() || d.id.eq_ignore_ascii_case(&dev_id))
                                .and_then(|d| d.apps.iter().find(|a| a.pid == pid))
                                .or_else(|| g.audio_apps.iter().find(|a| a.pid == pid))
                                .map(|a| (a.volume_pct, a.muted))
                        });
                        if let Some((v, m)) = cur {
                            let did_opt = if dev_id.is_empty() {
                                None
                            } else {
                                Some(dev_id)
                            };
                            backend.set_device_app_vol(did_opt, pid, v, Some(!m));
                            unsafe {
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                    }
                    FlyoutAction::SetEq(preset_name) => {
                        backend.apply_eq_preset(preset_name, None, 0.0, true);
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY_RESTORE {
        wake_and_restore_main_window();
        return 0;
    }
    if msg == WM_TRAY_CALLBACK {
        let ev = (lparam as u32) & 0xFFFF;
        if matches!(ev, WM_RBUTTONUP | WM_LBUTTONUP | WM_LBUTTONDBLCLK) {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut pt);
            }
            match ev {
                WM_RBUTTONUP => show_menu_popup_now(pt.x, pt.y),
                WM_LBUTTONUP => show_flyout_popup_now(pt.x, pt.y),
                WM_LBUTTONDBLCLK => {
                    unsafe {
                        let m = MENU_HWND.load(Ordering::SeqCst) as HWND;
                        let f = FLYOUT_HWND.load(Ordering::SeqCst) as HWND;
                        if !m.is_null() {
                            ShowWindow(m, SW_HIDE);
                        }
                        if !f.is_null() {
                            ShowWindow(f, SW_HIDE);
                        }
                    }
                    wake_and_restore_main_window();
                }
                _ => {}
            }
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn load_embedded_app_icon() -> HICON {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let h = LoadIconW(hinst, 1usize as *const u16);
        if !h.is_null() {
            h
        } else {
            LoadIconW(null_mut(), IDI_APPLICATION)
        }
    }
}

// dibuja icono 32x32 con grados de cpu en pixel-font para la bandeja del sistema
fn create_temp_hicon(temp_c: u32) -> Option<HICON> {
    const DIGITS: [[u8; 15]; 10] = [
        [1, 1, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 1, 1],
        [0, 1, 0, 1, 1, 0, 0, 1, 0, 0, 1, 0, 1, 1, 1],
        [1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1],
        [1, 1, 1, 0, 0, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1],
        [1, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 0, 0, 1],
        [1, 1, 1, 1, 0, 0, 1, 1, 1, 0, 0, 1, 1, 1, 1],
        [1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 0, 1, 1, 1, 1],
        [1, 1, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1],
        [1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1],
        [1, 1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1],
    ];

    let (r, g, b) = if temp_c >= 82 {
        (248u8, 113u8, 113u8)
    } else if temp_c >= 70 {
        (251u8, 191u8, 36u8)
    } else {
        (34u8, 211u8, 238u8)
    };
    let bg_argb: u32 = (240 << 24) | (11 << 16) | (16 << 8) | 28;
    let fg_argb: u32 = (255 << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

    let mut pixels = [0u32; 32 * 32];
    for y in 2..30 {
        for x in 1..31 {
            if (x == 1 || x == 30) && (y == 2 || y == 29) {
                continue;
            }
            pixels[y * 32 + x] = bg_argb;
        }
    }
    for y in 26..29 {
        for x in 4..28 {
            pixels[y * 32 + x] = fg_argb;
        }
    }

    let clamped = temp_c.min(99);
    let d1 = (clamped / 10) as usize;
    let d2 = (clamped % 10) as usize;
    let mut draw_digit = |dig: usize, ox: usize, oy: usize, scale: usize| {
        for row in 0..5 {
            for col in 0..3 {
                if DIGITS[dig][row * 3 + col] == 1 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let px = ox + col * scale + dx;
                            let py = oy + row * scale + dy;
                            if px < 32 && py < 32 {
                                pixels[py * 32 + px] = fg_argb;
                            }
                        }
                    }
                }
            }
        }
    };
    draw_digit(d1, 4, 6, 3);
    draw_digit(d2, 15, 6, 3);
    for &(dx, dy) in &[(26usize, 6usize), (27, 6), (26, 7), (27, 7)] {
        pixels[dy * 32 + dx] = fg_argb;
    }

    unsafe {
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 32;
        bmi.bmiHeader.biHeight = -32;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let hdc = CreateCompatibleDC(null_mut());
        let mut bits: *mut core::ffi::c_void = null_mut();
        let hbm_color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        DeleteDC(hdc);
        if hbm_color.is_null() || bits.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, 32 * 32);
        let mask_bytes = [0u8; (32 * 32) / 8];
        let hbm_mask = CreateBitmap(32, 32, 1, 1, mask_bytes.as_ptr() as *const _);
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
        if hicon.is_null() { None } else { Some(hicon) }
    }
}

unsafe fn create_popup_window(
    hinst: windows_sys::Win32::Foundation::HMODULE,
    class_str: &str,
    proc_fn: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    hand_cursor: bool,
) -> HWND {
    unsafe {
        let cls_wide: Vec<u16> = format!("{class_str}\0").encode_utf16().collect();
        let cur_id = if hand_cursor { IDC_HAND } else { IDC_ARROW };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_fn),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), cur_id),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_wide.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_wide.as_ptr(),
            cls_wide.as_ptr(),
            WS_POPUP,
            0,
            0,
            368,
            520,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if !hwnd.is_null() {
            let pref: i32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const i32 as *const _,
                size_of::<i32>() as u32,
            );
        }
        hwnd
    }
}

pub fn start_system_tray(ctx: egui::Context) -> Arc<Mutex<TrayEvents>> {
    let events = Arc::new(Mutex::new(TrayEvents::default()));
    let lock = TRAY_BRIDGE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some((Arc::clone(&events), ctx));
    }

    thread::spawn(move || unsafe {
        let hinst = GetModuleHandleW(null());

        // pre-crear ambas ventanas emergentes nativas para apertura instantanea (<1ms) al hacer clic
        let m_hwnd = create_popup_window(hinst, "VortexTrayMenu2026Rust", menu_wnd_proc, true);
        let f_hwnd = create_popup_window(hinst, "VortexAudioFlyout2026Rust", flyout_wnd_proc, true);
        MENU_HWND.store(m_hwnd as isize, Ordering::SeqCst);
        FLYOUT_HWND.store(f_hwnd as isize, Ordering::SeqCst);

        let host_hwnd = create_popup_window(hinst, "VortexRustTrayHost", tray_wnd_proc, false);
        if host_hwnd.is_null() {
            return;
        }
        // permitir que un clic desde el escritorio (sin uac) despierte la instancia elevada activa (uipi)
        if let Ok(u32_lib) = libloading::Library::new("user32.dll")
            && let Ok(allow_msg) = u32_lib.get::<unsafe extern "system" fn(
                HWND,
                u32,
                u32,
                *mut core::ffi::c_void,
            ) -> i32>(b"ChangeWindowMessageFilterEx\0")
        {
            let _ = allow_msg(host_hwnd, WM_TRAY_RESTORE, 1, null_mut());
            let _ = allow_msg(host_hwnd, WM_TRAY_QUIT, 1, null_mut());
        }
        TRAY_HWND.store(host_hwnd as isize, Ordering::SeqCst);

        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = host_hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = load_embedded_app_icon();
        nid.szTip = to_wide_fixed::<128>("VortexCore Hub · Activo");

        if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
            TRAY_ADDED.store(true, Ordering::SeqCst);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TRAY_QUIT {
                if TRAY_ADDED.swap(false, Ordering::SeqCst) {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                }
                if msg.wParam == 1 {
                    std::process::exit(0);
                }
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if TRAY_ADDED.swap(false, Ordering::SeqCst) {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    });

    events
}

// comprueba si existe otra instancia ya abierta y la trae al frente antes de pedir uac o crear mutex
pub fn wake_existing_instance_if_running() -> bool {
    unsafe {
        let host_cls: Vec<u16> = "VortexRustTrayHost\0".encode_utf16().collect();
        let existing_hwnd = FindWindowW(host_cls.as_ptr(), null());
        if existing_hwnd.is_null() {
            return false;
        }
        let my_exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        let mut old_pid: u32 = 0;
        GetWindowThreadProcessId(existing_hwnd, &mut old_pid);
        let mut is_stale_bak = false;
        if old_pid != 0 && old_pid != std::process::id() {
            let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, old_pid);
            if !h_proc.is_null() {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h_proc, 0, buf.as_mut_ptr(), &mut len) != 0 {
                    let old_path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                    let old_len = std::fs::metadata(&old_path).map(|m| m.len()).unwrap_or(0);
                    let my_len = std::fs::metadata(&my_exe).map(|m| m.len()).unwrap_or(0);
                    if old_path.ends_with(".bak")
                        || (old_len > 0 && my_len > 0 && old_len != my_len)
                    {
                        is_stale_bak = true;
                    }
                }
                let _ = CloseHandle(h_proc);
            }
        }

        if is_stale_bak {
            let _ = PostMessageW(existing_hwnd, WM_TRAY_QUIT, 1, 0);
            std::thread::sleep(std::time::Duration::from_millis(160));
            false
        } else {
            let _ = PostMessageW(existing_hwnd, WM_TRAY_RESTORE, 0, 0);
            wake_and_restore_main_window();
            true
        }
    }
}

pub fn is_running_as_admin() -> bool {
    unsafe {
        let Ok(sh) = libloading::Library::new("shell32.dll") else {
            return false;
        };
        let Ok(f) = sh.get::<unsafe extern "system" fn() -> i32>(b"IsUserAnAdmin\0") else {
            return false;
        };
        f() != 0
    }
}

// solicita elevacion uac estandar de windows para habilitar control bios hp (hpqBIntM); si el usuario cancela, continua sin cerrarse
pub fn try_elevate_self() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut args: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| format!("\"{a}\""))
        .collect();
    args.push("\"--no-elevate\"".into());
    let params_str = args.join(" ");
    let work_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let verb_w: Vec<u16> = "runas\0".encode_utf16().collect();
    let exe_w: Vec<u16> = format!("{}\0", exe.display()).encode_utf16().collect();
    let params_w: Vec<u16> = format!("{params_str}\0").encode_utf16().collect();
    let dir_w: Vec<u16> = format!("{work_dir}\0").encode_utf16().collect();

    unsafe {
        let Ok(sh) = libloading::Library::new("shell32.dll") else {
            return false;
        };
        let Ok(shell_exec) = sh.get::<unsafe extern "system" fn(
            HWND,
            *const u16,
            *const u16,
            *const u16,
            *const u16,
            i32,
        ) -> isize>(b"ShellExecuteW\0") else {
            return false;
        };
        let ret = shell_exec(
            null_mut(),
            verb_w.as_ptr(),
            exe_w.as_ptr(),
            params_w.as_ptr(),
            dir_w.as_ptr(),
            1, // SW_SHOWNORMAL
        );
        ret > 32
    }
}

// cuando corre como administrador, sincroniza automaticamente C:\Program Files\VortexCore Hub\VortexCoreHub.exe con el binario rust v8.0 y limpia _internal antiguo
pub fn sync_installed_program_files_binary() {
    if !is_running_as_admin() {
        return;
    }
    let Ok(my_exe) = std::env::current_exe() else {
        return;
    };
    // marcar compatibilidad RUNASADMIN para que windows lo ejecute como administrador al abrir
    if let Ok(hkcu) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(
        r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
    ) {
        let (k, _) = hkcu;
        let _ = k.set_value(my_exe.to_string_lossy().as_ref(), &"~ RUNASADMIN");
        let pf_exe = r"C:\Program Files\VortexCore Hub\VortexCoreHub.exe";
        if std::path::Path::new(pf_exe).exists() {
            let _ = k.set_value(pf_exe, &"~ RUNASADMIN");
        }
    }
    let install_dir = std::path::Path::new(r"C:\Program Files\VortexCore Hub");
    if !install_dir.is_dir() {
        return;
    }
    let target_exe = install_dir.join("VortexCoreHub.exe");
    if my_exe
        .to_string_lossy()
        .eq_ignore_ascii_case(&target_exe.to_string_lossy())
    {
        // si ya estamos corriendo desde Program Files, limpiar carpeta legacy _internal de PyInstaller si quedo
        let legacy_internal = install_dir.join("_internal");
        if legacy_internal.is_dir() {
            let _ = std::fs::remove_dir_all(&legacy_internal);
        }
        return;
    }

    let my_len = std::fs::metadata(&my_exe).map(|m| m.len()).unwrap_or(0);
    let dst_len = std::fs::metadata(&target_exe).map(|m| m.len()).unwrap_or(0);
    let dst_mtime = std::fs::metadata(&target_exe)
        .and_then(|m| m.modified())
        .ok();
    let my_mtime = std::fs::metadata(&my_exe).and_then(|m| m.modified()).ok();

    let needs_sync = my_len > 0
        && (my_len != dst_len
            || match (my_mtime, dst_mtime) {
                (Some(a), Some(b)) => a > b,
                _ => true,
            });
    if needs_sync {
        let _ = std::fs::copy(&my_exe, &target_exe);
    }
    let legacy_internal = install_dir.join("_internal");
    if legacy_internal.is_dir() {
        let _ = std::fs::remove_dir_all(&legacy_internal);
    }
}

// bloqueo de instancia unica con mutex local tras verificar/elevar
pub fn ensure_single_instance_or_wake() -> bool {
    if wake_existing_instance_if_running() {
        return false;
    }
    unsafe {
        let mtx_name: Vec<u16> = "Local\\VortexCoreHub_SingleInstance_v8\0"
            .encode_utf16()
            .collect();
        let h_mtx = CreateMutexW(null(), 0, mtx_name.as_ptr());
        if !h_mtx.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            wake_and_restore_main_window();
            return false;
        }
        SINGLE_MTX.store(h_mtx as isize, Ordering::SeqCst);
        true
    }
}

// libera el mutex y bandeja actual, reemplaza el binario si aplica y relanza la nueva compilacion
pub fn relaunch_updated_binary(target_exe: &std::path::Path) -> ! {
    shutdown_system_tray();
    let raw_mtx = SINGLE_MTX.swap(0, Ordering::SeqCst);
    if raw_mtx != 0 {
        unsafe {
            let _ = CloseHandle(raw_mtx as _);
        }
    }
    let is_vis = unsafe {
        let title: Vec<u16> = "VortexCore Hub\0".encode_utf16().collect();
        let hw = FindWindowW(null(), title.as_ptr());
        !hw.is_null() && IsWindowVisible(hw) != 0
    };
    let mut cmd = std::process::Command::new(target_exe);
    if let Some(dir) = target_exe.parent() {
        cmd.current_dir(dir);
    }
    if !is_vis {
        cmd.arg("--minimized");
    }
    let _ = cmd.spawn();
    std::thread::sleep(std::time::Duration::from_millis(80));
    std::process::exit(0);
}

pub fn update_tray_tooltip_and_icon(tip: &str, show_temp_icon: bool, cpu_temp: Option<f32>) {
    let raw_hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if raw_hwnd == 0 || !TRAY_ADDED.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = raw_hwnd as HWND;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_TIP | NIF_ICON;
        nid.szTip = to_wide_fixed::<128>(tip);

        let mut temp_icon_to_destroy: Option<HICON> = None;
        if show_temp_icon
            && let Some(t) = cpu_temp
            && let Some(hi) = create_temp_hicon(t.round().max(0.0) as u32)
        {
            nid.hIcon = hi;
            temp_icon_to_destroy = Some(hi);
        } else {
            nid.hIcon = load_embedded_app_icon();
        }

        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        if let Some(hi) = temp_icon_to_destroy {
            let _ = DestroyIcon(hi);
        }
    }
}

pub fn shutdown_system_tray() {
    let raw_hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if raw_hwnd != 0 && TRAY_ADDED.swap(false, Ordering::SeqCst) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = raw_hwnd as HWND;
            nid.uID = TRAY_UID;
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = PostMessageW(raw_hwnd as HWND, WM_TRAY_QUIT, 0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_temp_hicon_creation_and_tooltip_wide() {
        let wide = to_wide_fixed::<16>("VortexCore Hub 8.0 Extra Largo");
        assert_eq!(wide[15], 0);
        if let Some(hi) = create_temp_hicon(64) {
            unsafe {
                assert_ne!(DestroyIcon(hi), 0);
            }
        } else {
            panic!("create_temp_hicon devolvio None");
        }
    }
}
