"""
Menú contextual GDI+ con estética moderna de consola PlayStation 5 (Indigo-Slate + Píldoras Blancas de Alto Contraste)
para el icono de la bandeja de VortexCore Hub.
"""

import ctypes
from ctypes import wintypes
import json
import os
import threading
import time

user32 = ctypes.WinDLL("user32")
gdi32 = ctypes.WinDLL("gdi32")
kernel32 = ctypes.WinDLL("kernel32")
gdiplus = ctypes.WinDLL("gdiplus")
try:
    dwmapi = ctypes.windll.dwmapi
except Exception:
    dwmapi = None

kernel32.GetModuleHandleW.restype = wintypes.HMODULE
kernel32.GetModuleHandleW.argtypes = [wintypes.LPCWSTR]
user32.LoadCursorW.restype = wintypes.HANDLE
user32.LoadCursorW.argtypes = [wintypes.HINSTANCE, ctypes.c_void_p]
user32.RegisterClassExW.restype = wintypes.ATOM
user32.RegisterClassExW.argtypes = [ctypes.c_void_p]
user32.DefWindowProcW.restype = ctypes.c_ssize_t
user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.CreateWindowExW.restype = wintypes.HWND
user32.CreateWindowExW.argtypes = [
    wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD,
    ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
    wintypes.HWND, wintypes.HMENU, wintypes.HINSTANCE, wintypes.LPVOID,
]
user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]
user32.GetDpiForWindow.argtypes = [wintypes.HWND]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.InvalidateRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT), wintypes.BOOL]
user32.FillRect.argtypes = [wintypes.HDC, ctypes.POINTER(wintypes.RECT), wintypes.HBRUSH]
user32.DrawTextW.argtypes = [wintypes.HDC, wintypes.LPCWSTR, ctypes.c_int, ctypes.POINTER(wintypes.RECT), wintypes.UINT]
user32.BeginPaint.restype = wintypes.HDC
user32.BeginPaint.argtypes = [wintypes.HWND, ctypes.c_void_p]
user32.EndPaint.argtypes = [wintypes.HWND, ctypes.c_void_p]

gdi32.SelectObject.restype = wintypes.HGDIOBJ
gdi32.SelectObject.argtypes = [wintypes.HDC, wintypes.HGDIOBJ]
gdi32.DeleteObject.argtypes = [wintypes.HGDIOBJ]
gdi32.CreateCompatibleDC.restype = wintypes.HDC
gdi32.CreateCompatibleDC.argtypes = [wintypes.HDC]
gdi32.DeleteDC.argtypes = [wintypes.HDC]
gdi32.CreateCompatibleBitmap.restype = wintypes.HBITMAP
gdi32.CreateCompatibleBitmap.argtypes = [wintypes.HDC, ctypes.c_int, ctypes.c_int]
gdi32.CreateFontW.restype = wintypes.HFONT
gdi32.CreateSolidBrush.restype = wintypes.HBRUSH
gdi32.CreateSolidBrush.argtypes = [wintypes.DWORD]
gdi32.SetBkMode.argtypes = [wintypes.HDC, ctypes.c_int]
gdi32.SetTextColor.argtypes = [wintypes.HDC, wintypes.DWORD]
gdi32.BitBlt.argtypes = [
    wintypes.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
    wintypes.HDC, ctypes.c_int, ctypes.c_int, wintypes.DWORD,
]

gdiplus.GdipCreateFromHDC.argtypes = [wintypes.HDC, ctypes.POINTER(ctypes.c_void_p)]
gdiplus.GdipDeleteGraphics.argtypes = [ctypes.c_void_p]
gdiplus.GdipSetSmoothingMode.argtypes = [ctypes.c_void_p, ctypes.c_int]
gdiplus.GdipCreatePath.argtypes = [ctypes.c_int, ctypes.POINTER(ctypes.c_void_p)]
gdiplus.GdipDeletePath.argtypes = [ctypes.c_void_p]
gdiplus.GdipClosePathFigure.argtypes = [ctypes.c_void_p]
gdiplus.GdipAddPathLine.argtypes = [ctypes.c_void_p, ctypes.c_float, ctypes.c_float, ctypes.c_float, ctypes.c_float]
gdiplus.GdipAddPathArc.argtypes = [ctypes.c_void_p, ctypes.c_float, ctypes.c_float, ctypes.c_float, ctypes.c_float, ctypes.c_float, ctypes.c_float]
gdiplus.GdipCreateSolidFill.argtypes = [ctypes.c_uint32, ctypes.POINTER(ctypes.c_void_p)]
gdiplus.GdipDeleteBrush.argtypes = [ctypes.c_void_p]
gdiplus.GdipFillPath.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
gdiplus.GdipCreatePen1.argtypes = [ctypes.c_uint32, ctypes.c_float, ctypes.c_int, ctypes.POINTER(ctypes.c_void_p)]
gdiplus.GdipDeletePen.argtypes = [ctypes.c_void_p]
gdiplus.GdipDrawPath.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
gdiplus.GdipFillEllipse.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_float, ctypes.c_float, ctypes.c_float, ctypes.c_float]

WS_POPUP = 0x80000000
WS_EX_TOPMOST = 0x00000008
WS_EX_TOOLWINDOW = 0x00000080
SW_HIDE = 0
SW_SHOW = 5
WM_DESTROY = 0x0002
WM_PAINT = 0x000F
WM_ERASEBKGND = 0x0014
WM_ACTIVATE = 0x0006
WM_KEYDOWN = 0x0100
WM_MOUSEMOVE = 0x0200
WM_LBUTTONDOWN = 0x0201
WM_LBUTTONUP = 0x0202
WM_APP = 0x8000
WM_MENU_SHOW = WM_APP + 20
WA_INACTIVE = 0
VK_ESCAPE = 0x1B
SPI_GETWORKAREA = 0x0030
HWND_TOPMOST = -1
TRANSPARENT = 1
DT_LEFT = 0x00000000
DT_CENTER = 0x00000001
DT_RIGHT = 0x00000002
DT_VCENTER = 0x00000004
DT_SINGLELINE = 0x00000020
DT_END_ELLIPSIS = 0x00008000
FW_NORMAL = 400
FW_MEDIUM = 500
FW_SEMIBOLD = 600
FW_BOLD = 700

WNDPROC_TYPE = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)


class WNDCLASSEXW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.UINT), ("style", wintypes.UINT), ("lpfnWndProc", WNDPROC_TYPE),
        ("cbClsExtra", ctypes.c_int), ("cbWndExtra", ctypes.c_int), ("hInstance", wintypes.HINSTANCE),
        ("hIcon", wintypes.HICON), ("hCursor", wintypes.HANDLE), ("hbrBackground", wintypes.HBRUSH),
        ("lpszMenuName", wintypes.LPCWSTR), ("lpszClassName", wintypes.LPCWSTR), ("hIconSm", wintypes.HICON),
    ]


class PAINTSTRUCT(ctypes.Structure):
    _fields_ = [
        ("hdc", wintypes.HDC), ("fErase", wintypes.BOOL), ("rcPaint", wintypes.RECT),
        ("fRestore", wintypes.BOOL), ("fIncUpdate", wintypes.BOOL), ("rgbReserved", ctypes.c_byte * 32),
    ]


def _rgb(r: int, g: int, b: int) -> int:
    return r | (g << 8) | (b << 16)


def _argb(a: int, r: int, g: int, b: int) -> int:
    return ((a & 0xFF) << 24) | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF)


# Paleta PlayStation 5 Console Glass con soporte dinámico del Color de Acento elegido en Ajustes
COL_BG = _rgb(13, 18, 32)          # #0d1220
COL_TEXT = _rgb(244, 246, 251)     # #f4f6fb
COL_DARK_TEXT = _rgb(11, 13, 20)   # #0b0d14 (texto sobre píldora blanca PS5)
COL_MUTED = _rgb(154, 163, 184)    # #9aa3b8
COL_SUB = _rgb(180, 188, 205)      # #b4bccd
COL_BLUE = _rgb(96, 165, 250)      # #60a5fa
COL_GREEN = _rgb(74, 222, 128)     # #4ade80
COL_AMBER = _rgb(251, 191, 36)     # #fbbf24
COL_RED = _rgb(248, 113, 113)      # #f87171

ARGB_CARD = _argb(255, 21, 28, 46)         # #151c2e (tarjeta Bento PS5)
ARGB_CARD_BORDER = _argb(255, 38, 49, 77)  # #26314d
ARGB_SEG_BG = _argb(255, 11, 15, 27)       # #0b0f1b (canal contenedor .seg)
ARGB_MON_ROW = _argb(255, 27, 35, 56)      # #1b2338 (fila de monitor)
ARGB_MON_ROW_HOV = _argb(255, 35, 45, 72)  # #232d48
ARGB_PILL_WHITE = _argb(255, 255, 255, 255)
ARGB_PILL_HOVER = _argb(255, 40, 50, 78)
ARGB_BTN = _argb(255, 28, 37, 59)
ARGB_BTN_HOVER = _argb(255, 42, 54, 84)
ARGB_PS_BLUE = _argb(255, 31, 111, 224)    # #1f6fe0 (switch PS5 por defecto)
ARGB_SW_OFF = _argb(255, 44, 54, 80)
ARGB_GREEN = _argb(255, 74, 222, 128)
ARGB_RED_BG = _argb(255, 48, 24, 38)
ARGB_RED_HOV = _argb(255, 72, 28, 46)
ARGB_RED_BD = _argb(255, 150, 52, 74)
ARGB_OUTER_BORDER = _argb(255, 52, 66, 102)

_ACCENT_RGB = {
    "cyan": (34, 211, 238),
    "omen": (244, 63, 94),
    "violet": (168, 85, 247),
    "emerald": (16, 185, 129),
    "minimal": (226, 232, 240),
}


def _load_accent_palette() -> dict:
    key = "cyan"
    try:
        p = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub", "accent.json")
        if os.path.isfile(p):
            with open(p, encoding="utf-8") as f:
                key = str((json.load(f) or {}).get("accent") or "cyan").lower()
    except Exception:
        pass
    r, g, b = _ACCENT_RGB.get(key, _ACCENT_RGB["cyan"])
    return {
        "col": _rgb(r, g, b),
        "argb": _argb(255, r, g, b),
        "border": _argb(220, r, g, b),
    }

_gdip_token = ctypes.c_ulonglong(0)


def _ensure_gdiplus():
    if _gdip_token.value == 0:
        inp = (ctypes.c_uint32 * 6)(1, 0, 0, 0, 0, 0)
        gdiplus.GdiplusStartup(ctypes.byref(_gdip_token), ctypes.byref(inp), None)


class TrayPopupMenu:
    """Menú rápido con estética de consola PlayStation 5 junto al icono de la bandeja."""

    def __init__(self, get_state_cb, on_action_cb):
        self.get_state_cb = get_state_cb
        self.on_action_cb = on_action_cb
        self.hwnd = None
        self._thread = None
        self._ready = threading.Event()
        self._wnd_proc_ref = None
        self._state = {}
        self._hit_regions = []
        self._hover_idx = -1
        self._win_w = 368
        self._win_h = 520
        self._dpi = 96
        self._last_show_ts = 0.0

    def start(self):
        if self._thread is not None:
            return
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()
        self._ready.wait(timeout=3.0)

    def show(self):
        self.start()
        if self.hwnd:
            user32.PostMessageW(self.hwnd, WM_MENU_SHOW, 0, 0)

    def _s(self, px: float) -> int:
        return int(round(px * (self._dpi / 96.0)))

    def _run(self):
        if hasattr(user32, "SetThreadDpiAwarenessContext"):
            try:
                user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
            except Exception:
                pass
        try:
            ctypes.windll.ole32.CoInitialize(None)
        except Exception:
            pass
        hinst = kernel32.GetModuleHandleW(None)
        cls_name = "VortexTrayMenu2026"
        self._wnd_proc_ref = WNDPROC_TYPE(self._wnd_proc)
        wc = WNDCLASSEXW()
        wc.cbSize = ctypes.sizeof(WNDCLASSEXW)
        wc.style = 0x0003
        wc.lpfnWndProc = self._wnd_proc_ref
        wc.hInstance = hinst
        wc.hCursor = user32.LoadCursorW(None, 32512)
        wc.lpszClassName = cls_name
        user32.RegisterClassExW(ctypes.byref(wc))

        self.hwnd = user32.CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW, cls_name, "VortexCore Menu", WS_POPUP,
            0, 0, 368, 520, None, None, hinst, None,
        )
        if self.hwnd and dwmapi:
            try:
                pref = ctypes.c_int(2)
                dwmapi.DwmSetWindowAttribute(self.hwnd, 33, ctypes.byref(pref), 4)
            except Exception:
                pass
        self._ready.set()
        msg = wintypes.MSG()
        while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))

    def _pick_tray_hz_options(self) -> list[int]:
        avail = sorted({int(h) for h in (self._state.get("available_hz") or []) if int(h) >= 24})
        if not avail:
            return []
        if len(avail) <= 4:
            return avail
        cur = int(self._state.get("current_hz") or 0)
        picked = {avail[0], avail[-1]}
        if 60 in avail:
            picked.add(60)
        if cur in avail:
            picked.add(cur)
        for pref in (180, 165, 144, 120, 75):
            if len(picked) >= 4:
                break
            if pref in avail:
                picked.add(pref)
        while len(picked) < 4:
            for h in reversed(avail):
                picked.add(h)
                if len(picked) >= 4:
                    break
        return sorted(picked)[:4]

    def _compute_display_card_height(self) -> int:
        s = self._s
        displays = (self._state.get("displays") or [])[:4]
        hz_opts = self._pick_tray_hz_options()
        ch = s(30)  # Cabecera de tarjeta + botón Identificar
        if hz_opts:
            ch += s(36)  # Selector segmentado de Hz
        if displays:
            ch += len(displays) * s(46) + s(4)  # Tarjetas de monitor de 2 líneas (sin truncar)
        ch += s(34) + s(8)  # Selector segmentado de proyección (Extender / Solo 1 / Solo 2 / Duplicar)
        return ch

    def _refresh_and_position(self):
        try:
            self._dpi = user32.GetDpiForWindow(self.hwnd) or 96
        except Exception:
            self._dpi = 96
        try:
            self._state = self.get_state_cb() or {}
        except Exception:
            self._state = {}
        s = self._s
        disp_card_h = self._compute_display_card_height()
        h = s(14) + s(26) + s(8) + s(36) + s(10)  # Header + Abrir Hub
        h += s(68) + s(8)  # Tarjeta Energía
        h += s(68) + s(8)  # Tarjeta Refrigeración
        h += disp_card_h + s(8)  # Tarjeta Pantallas y Hz
        h += s(114) + s(10)  # Tarjeta Switches (3 filas)
        h += s(36) + s(14)  # Fila inferior (Liberar RAM + Salir)

        self._win_w = s(368)
        self._win_h = h
        pt = wintypes.POINT()
        user32.GetCursorPos(ctypes.byref(pt))
        wa = wintypes.RECT()
        user32.SystemParametersInfoW(SPI_GETWORKAREA, 0, ctypes.byref(wa), 0)
        x = max(wa.left + s(10), min(pt.x - self._win_w // 2, wa.right - self._win_w - s(10)))
        y = max(wa.top + s(10), min(pt.y - self._win_h - s(10), wa.bottom - self._win_h - s(10)))
        self._last_show_ts = time.monotonic()
        user32.SetWindowPos(self.hwnd, HWND_TOPMOST, int(x), int(y), self._win_w, self._win_h, 0x0040)
        user32.ShowWindow(self.hwnd, SW_SHOW)
        user32.SetForegroundWindow(self.hwnd)
        user32.InvalidateRect(self.hwnd, None, False)

    def _gp_round_rect(self, gp, x1, y1, x2, y2, r, fill_argb=None, border_argb=None, bw=1.0):
        cf = ctypes.c_float
        x1, y1, x2, y2 = float(x1), float(y1), float(x2), float(y2)
        if x2 <= x1 or y2 <= y1:
            return
        d = min(max(1.0, float(r) * 2.0), x2 - x1, y2 - y1)
        path = ctypes.c_void_p()
        gdiplus.GdipCreatePath(0, ctypes.byref(path))
        if r <= 0:
            gdiplus.GdipAddPathLine(path, cf(x1), cf(y1), cf(x2), cf(y1))
            gdiplus.GdipAddPathLine(path, cf(x2), cf(y1), cf(x2), cf(y2))
            gdiplus.GdipAddPathLine(path, cf(x2), cf(y2), cf(x1), cf(y2))
        else:
            gdiplus.GdipAddPathArc(path, cf(x1), cf(y1), cf(d), cf(d), cf(180.0), cf(90.0))
            gdiplus.GdipAddPathArc(path, cf(x2 - d), cf(y1), cf(d), cf(d), cf(270.0), cf(90.0))
            gdiplus.GdipAddPathArc(path, cf(x2 - d), cf(y2 - d), cf(d), cf(d), cf(0.0), cf(90.0))
            gdiplus.GdipAddPathArc(path, cf(x1), cf(y2 - d), cf(d), cf(d), cf(90.0), cf(90.0))
        gdiplus.GdipClosePathFigure(path)
        if fill_argb is not None:
            br = ctypes.c_void_p()
            gdiplus.GdipCreateSolidFill(ctypes.c_uint32(fill_argb), ctypes.byref(br))
            gdiplus.GdipFillPath(gp, br, path)
            gdiplus.GdipDeleteBrush(br)
        if border_argb is not None:
            pen = ctypes.c_void_p()
            gdiplus.GdipCreatePen1(ctypes.c_uint32(border_argb), cf(bw), 2, ctypes.byref(pen))
            gdiplus.GdipDrawPath(gp, pen, path)
            gdiplus.GdipDeletePen(pen)
        gdiplus.GdipDeletePath(path)

    def _create_font(self, px, weight=FW_NORMAL):
        return gdi32.CreateFontW(-int(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, "Segoe UI Variable Display")

    def _draw_text(self, hdc, text, x1, y1, x2, y2, color, font, flags=DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS):
        old_f = gdi32.SelectObject(hdc, font)
        gdi32.SetTextColor(hdc, color)
        r = wintypes.RECT(int(x1), int(y1), int(x2), int(y2))
        user32.DrawTextW(hdc, str(text), -1, ctypes.byref(r), flags)
        gdi32.SelectObject(hdc, old_f)

    def _paint(self, hwnd):
        _ensure_gdiplus()
        ps = PAINTSTRUCT()
        hdc_win = user32.BeginPaint(hwnd, ctypes.byref(ps))
        w, h = self._win_w, self._win_h
        hdc = gdi32.CreateCompatibleDC(hdc_win)
        bmp = gdi32.CreateCompatibleBitmap(hdc_win, w, h)
        old_bmp = gdi32.SelectObject(hdc, bmp)
        gdi32.SetBkMode(hdc, TRANSPARENT)

        gp = ctypes.c_void_p()
        gdiplus.GdipCreateFromHDC(hdc, ctypes.byref(gp))
        gdiplus.GdipSetSmoothingMode(gp, 4)

        s = self._s
        f_title = self._create_font(s(13), FW_BOLD)
        f_sec = self._create_font(s(10.5), FW_BOLD)
        f_item = self._create_font(s(12.5), FW_SEMIBOLD)
        f_pill = self._create_font(s(11.5), FW_SEMIBOLD)
        f_sub = self._create_font(s(10.5), FW_NORMAL)

        br = gdi32.CreateSolidBrush(COL_BG)
        rect = wintypes.RECT(0, 0, w, h)
        user32.FillRect(hdc, ctypes.byref(rect), br)
        gdi32.DeleteObject(br)

        self._hit_regions = []
        pal = _load_accent_palette()
        col_acc = pal["col"]
        argb_acc = pal["argb"]
        argb_acc_bd = pal["border"]
        pad = s(14)
        cw = w - pad * 2
        y = s(14)

        def _add_ps5_pill(x1, y1, x2, y2, r, text, act, payload=None, active=False, danger=False, subtle=False):
            idx = len(self._hit_regions)
            hov = (idx == self._hover_idx)
            if active:
                # Píldora activa estilo PS5: fondo blanco puro y texto oscuro en negrita
                bg = ARGB_PILL_WHITE
                bd = ARGB_PILL_WHITE
                fg = COL_DARK_TEXT
            elif danger:
                bg = ARGB_RED_HOV if hov else ARGB_RED_BG
                bd = ARGB_RED_BD
                fg = COL_RED
            elif subtle:
                bg = ARGB_PILL_HOVER if hov else None
                bd = None
                fg = COL_TEXT if hov else COL_SUB
            else:
                bg = ARGB_BTN_HOVER if hov else ARGB_BTN
                bd = ARGB_OUTER_BORDER if hov else ARGB_CARD_BORDER
                fg = COL_TEXT
            if bg is not None or bd is not None:
                self._gp_round_rect(gp, x1, y1, x2, y2, r, bg, bd, 1.0)
            self._draw_text(hdc, text, x1 + s(4), y1, x2 - s(4), y2, fg, f_pill, DT_CENTER | DT_VCENTER | DT_SINGLELINE)
            self._hit_regions.append({"rect": (x1, y1, x2, y2), "action": act, "payload": payload})

        # 1. Cabecera superior: Punto verde + VORTEXCORE HUB + Pastilla térmica CPU/GPU
        br_dot = ctypes.c_void_p()
        gdiplus.GdipCreateSolidFill(ARGB_GREEN, ctypes.byref(br_dot))
        gdiplus.GdipFillEllipse(gp, br_dot, ctypes.c_float(pad + s(2)), ctypes.c_float(y + s(8)), ctypes.c_float(s(8)), ctypes.c_float(s(8)))
        gdiplus.GdipDeleteBrush(br_dot)
        self._draw_text(hdc, "VORTEXCORE HUB", pad + s(16), y, pad + s(170), y + s(24), COL_TEXT, f_title)

        ct = self._state.get("cpu_temp")
        gt = self._state.get("gpu_temp")
        peak = max(int(ct or 0), int(gt or 0))
        t_col = COL_RED if peak >= 85 else (COL_AMBER if peak >= 70 else COL_GREEN)
        temp_str = f"CPU {ct or '--'}°  ·  GPU {gt or '--'}°"
        tw = s(134)
        self._gp_round_rect(gp, pad + cw - tw, y, pad + cw, y + s(24), s(12), ARGB_CARD, ARGB_CARD_BORDER, 1.0)
        self._draw_text(hdc, temp_str, pad + cw - tw + s(6), y, pad + cw - s(6), y + s(24), t_col, f_sec, DT_CENTER | DT_VCENTER | DT_SINGLELINE)
        y += s(34)

        # Botón principal estilo PS5 (Píldora blanca de alto contraste)
        _add_ps5_pill(pad, y, pad + cw, y + s(36), s(18), "Abrir VortexCore Hub  ↗", "open_hub", active=True)
        y += s(46)

        # 2. Tarjeta Bento: Modo de energía (contenedor segmentado .seg estilo PS5)
        self._gp_round_rect(gp, pad, y, pad + cw, y + s(68), s(14), ARGB_CARD, ARGB_CARD_BORDER, 1.0)
        self._draw_text(hdc, "MODO DE ENERGÍA", pad + s(12), y + s(6), pad + cw - s(12), y + s(22), COL_MUTED, f_sec)
        in_pad = pad + s(10)
        in_w = cw - s(20)
        self._gp_round_rect(gp, in_pad, y + s(25), in_pad + in_w, y + s(59), s(10), ARGB_SEG_BG)
        prof = str(self._state.get("profile", "SILENT")).upper()
        modes = [("ECO", "Silencioso"), ("SILENT", "Equilibrado"), ("PERFORMANCE", "Rendimiento")]
        pw = (in_w - s(8)) / 3.0
        for i, (k, lbl) in enumerate(modes):
            px = in_pad + s(3) + i * (pw + s(1))
            act = (k == "SILENT" and prof in ("SILENT", "DEFAULT", "BALANCED")) or (prof == k)
            _add_ps5_pill(px, y + s(28), px + pw, y + s(56), s(8), lbl, "set_profile", k, active=act, subtle=not act)
        y += s(76)

        # 3. Tarjeta Bento: Refrigeración (.seg estilo PS5)
        self._gp_round_rect(gp, pad, y, pad + cw, y + s(68), s(14), ARGB_CARD, ARGB_CARD_BORDER, 1.0)
        self._draw_text(hdc, "REFRIGERACIÓN", pad + s(12), y + s(6), pad + cw - s(12), y + s(22), COL_MUTED, f_sec)
        self._gp_round_rect(gp, in_pad, y + s(25), in_pad + in_w, y + s(59), s(10), ARGB_SEG_BG)
        is_turbo = bool(self._state.get("fan_turbo"))
        fw = (in_w - s(8)) / 2.0
        _add_ps5_pill(in_pad + s(3), y + s(28), in_pad + s(3) + fw, y + s(56), s(8), "Automático (BIOS)", "set_fan", "auto", active=not is_turbo, subtle=is_turbo)
        _add_ps5_pill(in_pad + s(5) + fw, y + s(28), in_pad + in_w - s(3), y + s(56), s(8), "Máximo (100%)", "set_fan", "max", active=is_turbo, subtle=not is_turbo)
        y += s(76)

        # 4. Tarjeta Bento: Pantallas y Frecuencia (Hz)
        disp_card_h = self._compute_display_card_height()
        self._gp_round_rect(gp, pad, y, pad + cw, y + disp_card_h, s(14), ARGB_CARD, ARGB_CARD_BORDER, 1.0)
        cur_hz = int(self._state.get("current_hz") or 0)
        hdr_txt = f"PANTALLAS Y FRECUENCIA  ·  {cur_hz} HZ" if cur_hz else "PANTALLAS Y FRECUENCIA"
        self._draw_text(hdc, hdr_txt, pad + s(12), y + s(6), pad + cw - s(92), y + s(24), COL_MUTED, f_sec)
        _add_ps5_pill(pad + cw - s(86), y + s(5), pad + cw - s(10), y + s(25), s(10), "Identificar", "identify_displays")
        dy = y + s(30)

        # Selector segmentado de Hz para los monitores activos
        hz_opts = self._pick_tray_hz_options()
        if hz_opts:
            self._gp_round_rect(gp, in_pad, dy, in_pad + in_w, dy + s(30), s(9), ARGB_SEG_BG)
            hw = (in_w - s(6)) / float(len(hz_opts))
            for i, hz_val in enumerate(hz_opts):
                hx = in_pad + s(3) + i * hw
                is_cur_hz = (hz_val == cur_hz)
                _add_ps5_pill(hx, dy + s(3), hx + hw - s(1), dy + s(27), s(7), f"{hz_val} Hz", "set_hz", hz_val, active=is_cur_hz, subtle=not is_cur_hz)
            dy += s(36)

        # Tarjetas individuales de 2 líneas por cada monitor (sin texto truncado)
        displays = (self._state.get("displays") or [])[:4]
        active_count = sum(1 for d in displays if d.get("attached"))
        for idx, d in enumerate(displays, 1):
            att = bool(d.get("attached"))
            is_prim = bool(d.get("is_primary"))
            m_lbl = str(d.get("monitor") or f"Pantalla {idx}")
            if m_lbl == "Generic PnP Monitor":
                m_lbl = f"Pantalla {idx}"

            row_y1, row_y2 = dy, dy + s(42)
            row_idx = len(self._hit_regions)
            row_hov = (row_idx == self._hover_idx) and att and not is_prim
            row_bg = ARGB_MON_ROW_HOV if row_hov else (ARGB_MON_ROW if att else ARGB_SEG_BG)
            row_bd = argb_acc_bd if is_prim else ARGB_CARD_BORDER
            self._gp_round_rect(gp, in_pad, row_y1, in_pad + in_w, row_y2, s(10), row_bg, row_bd, 1.5 if is_prim else 1.0)

            if att:
                badge = "★ PRINCIPAL" if is_prim else "☆ HACER 1ª"
                title_txt = f"{idx} · {m_lbl}"
                sub_txt = f"{d.get('width', 1920)} × {d.get('height', 1080)}  ·  {d.get('current_hz', 60)} Hz   ({badge})"
                self._draw_text(hdc, title_txt, in_pad + s(10), row_y1 + s(3), in_pad + in_w - s(94), row_y1 + s(22), COL_TEXT, f_item)
                self._draw_text(hdc, sub_txt, in_pad + s(10), row_y1 + s(21), in_pad + in_w - s(94), row_y2 - s(3), col_acc if is_prim else COL_SUB, f_sub)
                if not is_prim:
                    self._hit_regions.append({"rect": (in_pad, row_y1, in_pad + in_w - s(92), row_y2), "action": "set_primary_display", "payload": d.get("id")})
            else:
                title_txt = f"{idx} · {m_lbl}"
                sub_txt = "Desconectada del escritorio"
                self._draw_text(hdc, title_txt, in_pad + s(10), row_y1 + s(3), in_pad + in_w - s(94), row_y1 + s(22), COL_SUB, f_item)
                self._draw_text(hdc, sub_txt, in_pad + s(10), row_y1 + s(21), in_pad + in_w - s(94), row_y2 - s(3), COL_MUTED, f_sub)

            btn_x1, btn_x2 = in_pad + in_w - s(88), in_pad + in_w - s(6)
            if att and active_count <= 1:
                _add_ps5_pill(btn_x1, row_y1 + s(8), btn_x2, row_y2 - s(8), s(13), "Activa", "open_hub", active=True)
            elif att:
                _add_ps5_pill(btn_x1, row_y1 + s(8), btn_x2, row_y2 - s(8), s(13), "Desconectar", "toggle_display", d.get("id"), danger=True)
            else:
                _add_ps5_pill(btn_x1, row_y1 + s(8), btn_x2, row_y2 - s(8), s(13), "Conectar", "toggle_display", d.get("id"), active=True)
            dy += s(46)
        if displays:
            dy += s(4)

        # Barra segmentada de modo de proyección
        self._gp_round_rect(gp, in_pad, dy, in_pad + in_w, dy + s(30), s(9), ARGB_SEG_BG)
        proj_modes = [("extend", "Extender"), ("internal", "Solo 1"), ("external", "Solo 2"), ("clone", "Duplicar")]
        pm_w = (in_w - s(6)) / 4.0
        for i, (pk, pl) in enumerate(proj_modes):
            px = in_pad + s(3) + i * pm_w
            _add_ps5_pill(px, dy + s(3), px + pm_w - s(1), dy + s(27), s(7), pl, "set_projection", pk, subtle=True)
        y += disp_card_h + s(8)

        # 5. Tarjeta Bento: Switches rápidos estilo PS5 (azul #1f6fe0 con círculo blanco)
        self._gp_round_rect(gp, pad, y, pad + cw, y + s(114), s(14), ARGB_CARD, ARGB_CARD_BORDER, 1.0)
        ry = y + s(6)

        def _add_switch_row(label, act, toggle, is_last=False):
            nonlocal ry
            idx = len(self._hit_regions)
            hov = (idx == self._hover_idx)
            if hov:
                self._gp_round_rect(gp, pad + s(6), ry, pad + cw - s(6), ry + s(33), s(8), ARGB_MON_ROW_HOV)
            self._draw_text(hdc, label, pad + s(14), ry, pad + cw - s(60), ry + s(33), COL_TEXT, f_item)
            sw_x1, sw_y1, sw_x2, sw_y2 = pad + cw - s(50), ry + s(6), pad + cw - s(14), ry + s(27)
            self._gp_round_rect(gp, sw_x1, sw_y1, sw_x2, sw_y2, s(10.5), argb_acc if toggle else ARGB_SW_OFF)
            dot_d = s(15)
            dot_x = (sw_x2 - dot_d - s(3)) if toggle else (sw_x1 + s(3))
            dot_y = sw_y1 + s(3)
            br_sw = ctypes.c_void_p()
            gdiplus.GdipCreateSolidFill(ARGB_PILL_WHITE if toggle else _argb(255, 180, 188, 205), ctypes.byref(br_sw))
            gdiplus.GdipFillEllipse(gp, br_sw, ctypes.c_float(dot_x), ctypes.c_float(dot_y), ctypes.c_float(dot_d), ctypes.c_float(dot_d))
            gdiplus.GdipDeleteBrush(br_sw)
            self._hit_regions.append({"rect": (pad + s(6), ry, pad + cw - s(6), ry + s(33)), "action": act, "payload": None})
            ry += s(34)
            if not is_last:
                self._gp_round_rect(gp, pad + s(14), ry, pad + cw - s(14), ry + s(1), 0, ARGB_CARD_BORDER)
                ry += s(1)

        _add_switch_row("Overlay dentro del juego", "toggle_overlay", bool(self._state.get("overlay_enabled")))
        _add_switch_row("Modo Juego automático", "toggle_gamemode", bool(self._state.get("gamemode_enabled")))
        _add_switch_row("Temperatura en icono de bandeja", "toggle_temp_icon", bool(self._state.get("temp_icon")), is_last=True)
        y += s(124)

        # 6. Fila inferior de 2 columnas: Liberar RAM + Salir (compacto y moderno)
        bw = (cw - s(8)) / 2.0
        _add_ps5_pill(pad, y, pad + bw, y + s(36), s(18), "Liberar RAM", "clean_ram")
        _add_ps5_pill(pad + bw + s(8), y, pad + cw, y + s(36), s(18), "Salir", "exit_app", danger=True)

        # Marco exterior estilo PS5
        self._gp_round_rect(gp, 0.5, 0.5, w - 1.5, h - 1.5, s(14), None, ARGB_OUTER_BORDER, 1.2)

        gdiplus.GdipDeleteGraphics(gp)
        for f in (f_title, f_sec, f_item, f_pill, f_sub):
            gdi32.DeleteObject(f)
        gdi32.BitBlt(hdc_win, 0, 0, w, h, hdc, 0, 0, 0x00CC0020)
        gdi32.SelectObject(hdc, old_bmp)
        gdi32.DeleteObject(bmp)
        gdi32.DeleteDC(hdc)
        user32.EndPaint(hwnd, ctypes.byref(ps))

    def _hit_test(self, x, y):
        for i, r in enumerate(self._hit_regions):
            x1, y1, x2, y2 = r["rect"]
            if x1 <= x <= x2 and y1 <= y <= y2:
                return i, r
        return -1, None

    def _wnd_proc(self, hwnd, msg, wparam, lparam):
        if msg == WM_MENU_SHOW:
            self._refresh_and_position()
            return 0
        elif msg == WM_ACTIVATE:
            if (wparam & 0xFFFF) == WA_INACTIVE:
                if time.monotonic() - self._last_show_ts > 0.18:
                    user32.ShowWindow(hwnd, SW_HIDE)
            return 0
        elif msg == WM_KEYDOWN and wparam == VK_ESCAPE:
            user32.ShowWindow(hwnd, SW_HIDE)
            return 0
        elif msg == WM_ERASEBKGND:
            return 1
        elif msg == WM_PAINT:
            self._paint(hwnd)
            return 0
        elif msg == WM_MOUSEMOVE:
            x = ctypes.c_short(lparam & 0xFFFF).value
            y = ctypes.c_short((lparam >> 16) & 0xFFFF).value
            idx, _ = self._hit_test(x, y)
            if idx != self._hover_idx:
                self._hover_idx = idx
                user32.InvalidateRect(hwnd, None, False)
            return 0
        elif msg == WM_LBUTTONUP:
            x = ctypes.c_short(lparam & 0xFFFF).value
            y = ctypes.c_short((lparam >> 16) & 0xFFFF).value
            _, reg = self._hit_test(x, y)
            user32.ShowWindow(hwnd, SW_HIDE)
            if reg and self.on_action_cb:
                self.on_action_cb(reg["action"], reg.get("payload"))
            return 0
        elif msg == WM_DESTROY:
            user32.PostQuitMessage(0)
            return 0
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)
