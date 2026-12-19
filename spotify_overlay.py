# hud flotante interactivo de spotify: caratula real via gsmtc, controles directos de cancion/volumen y diseno unificado con el hud principal

import ctypes
import json
import os
import subprocess
import threading
import time
from ctypes import wintypes

import game_overlay as go

IS_WINDOWS = go.IS_WINDOWS
CORNERS = go.CORNERS
DEFAULT_CONFIG = {
    "enabled": False,
    "corner": "tr",
    "opacity": 88,
    "only_when_playing": False,
    "hide_when_closed": True,
    "click_through_in_games": False,
    "custom_pos": None,
}

SPOTIFY_GREEN = (0x1D, 0xB9, 0x54)
CREATE_NO_WINDOW = 0x08000000

VK_MEDIA_NEXT_TRACK = 0xB0
VK_MEDIA_PREV_TRACK = 0xB1
VK_MEDIA_PLAY_PAUSE = 0xB3
KEYEVENTF_KEYUP = 0x0002

WM_SETCURSOR = 0x0020
WM_MOUSEMOVE = 0x0200
WM_LBUTTONDOWN = 0x0201
WM_LBUTTONUP = 0x0202
WM_RBUTTONDOWN = 0x0204
WM_RBUTTONUP = 0x0205
WM_MOUSEWHEEL = 0x020A
WM_MOUSEACTIVATE = 0x0021
WM_MOUSELEAVE = 0x02A3
MA_NOACTIVATE = 3
HTCLIENT = 1
IDC_ARROW = 32512
IDC_SIZEALL = 32646
IDC_HAND = 32649
TME_LEAVE = 0x0002
GWL_EXSTYLE = -20
WS_EX_TRANSPARENT = 0x00000020

if IS_WINDOWS:
    class _TRACKMOUSEEVENT(ctypes.Structure):
        _fields_ = [
            ("cbSize", wintypes.DWORD),
            ("dwFlags", wintypes.DWORD),
            ("hwndTrack", wintypes.HWND),
            ("dwHoverTime", wintypes.DWORD),
        ]

    go._user32.LoadCursorW.argtypes = [go.VP, go.VP]
    go._user32.LoadCursorW.restype = go.VP
    go._user32.SetCursor.argtypes = [go.VP]
    go._user32.SetCursor.restype = go.VP
    go._user32.TrackMouseEvent.argtypes = [ctypes.POINTER(_TRACKMOUSEEVENT)]
    go._user32.TrackMouseEvent.restype = wintypes.BOOL
    go._user32.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
    go._user32.GetWindowLongW.restype = ctypes.c_long
    go._user32.SetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_long]
    go._user32.SetWindowLongW.restype = ctypes.c_long
    go._user32.SetCapture.argtypes = [wintypes.HWND]
    go._user32.SetCapture.restype = wintypes.HWND
    go._user32.ReleaseCapture.argtypes = []
    go._user32.ReleaseCapture.restype = wintypes.BOOL
    go._user32.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
    go._user32.GetCursorPos.restype = wintypes.BOOL

HUD_W = 348
HUD_H = 48

_GSMTC_PS_SCRIPT = r"""
[Console]::InputEncoding = [System.Text.Encoding]::UTF8
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
$asStreamM = ([System.IO.WindowsRuntimeStreamExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsStreamForRead' -and $_.GetParameters().Count -eq 1
})[0]
function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(1800) | Out-Null
    if ($netTask.IsCompleted -and -not $netTask.IsFaulted) { return $netTask.Result }
    return $null
}
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.IRandomAccessStreamWithContentType,Windows.Storage.Streams,ContentType=WindowsRuntime] | Out-Null

$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$cacheDir = Join-Path $env:LOCALAPPDATA 'VortexCoreHub'
if (-not (Test-Path $cacheDir)) { New-Item -ItemType Directory -Force -Path $cacheDir | Out-Null }
$slot = 0
$activeCover = ''
$lastKey = ''

function Get-SpotifySession() {
    if (-not $mgr) { return $null }
    if (-not (Get-Process -Name 'Spotify' -ErrorAction SilentlyContinue)) { return $null }
    foreach ($s in $mgr.GetSessions()) {
        if ($s.SourceAppUserModelId -match 'Spotify') { return $s }
    }
    return $null
}

while ($null -ne ($line = [Console]::In.ReadLine())) {
    $cmd = $line.Trim().ToUpperInvariant()
    try {
        $sess = Get-SpotifySession
        if (-not $sess) {
            [Console]::Out.WriteLine('{"ok":false}')
            [Console]::Out.Flush()
            continue
        }
        if ($cmd -eq 'PLAY') {
            $null = Await ($sess.TryTogglePlayPauseAsync()) ([bool])
            [Console]::Out.WriteLine('{"ok":true}')
            [Console]::Out.Flush()
            continue
        } elseif ($cmd -eq 'NEXT') {
            $null = Await ($sess.TrySkipNextAsync()) ([bool])
            [Console]::Out.WriteLine('{"ok":true}')
            [Console]::Out.Flush()
            continue
        } elseif ($cmd -eq 'PREV') {
            $null = Await ($sess.TrySkipPreviousAsync()) ([bool])
            [Console]::Out.WriteLine('{"ok":true}')
            [Console]::Out.Flush()
            continue
        }
        $props = Await ($sess.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
        $pb = $sess.GetPlaybackInfo()
        $playing = ($null -ne $pb -and [string]$pb.PlaybackStatus -eq 'Playing')
        $title = if ($props -and $props.Title) { [string]$props.Title } else { '' }
        $artist = if ($props -and $props.Artist) { [string]$props.Artist } else { '' }
        $key = "$artist|$title"
        if ($title -and ($key -ne $lastKey -or -not $activeCover -or -not (Test-Path $activeCover)) -and $props.Thumbnail) {
            $stream = Await ($props.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
            if ($stream) {
                $netStream = $asStreamM.Invoke($null, @($stream))
                $ms = New-Object System.IO.MemoryStream
                $netStream.CopyTo($ms)
                if ($ms.Length -gt 0) {
                    $slot = 1 - $slot
                    $targetPath = Join-Path $cacheDir ("spotify_cover_$slot.img")
                    [System.IO.File]::WriteAllBytes($targetPath, $ms.ToArray())
                    $activeCover = $targetPath
                    $lastKey = $key
                }
                $ms.Dispose()
                $netStream.Dispose()
            }
        }
        $hasCover = ($title -ne '' -and $activeCover -ne '' -and (Test-Path $activeCover))
        $out = @{
            ok = $true
            running = $true
            playing = $playing
            title = $title
            artist = $artist
            cover = if ($hasCover) { $activeCover } else { '' }
            cover_key = $lastKey
        } | ConvertTo-Json -Compress
        [Console]::Out.WriteLine($out)
        [Console]::Out.Flush()
    } catch {
        [Console]::Out.WriteLine('{"ok":false}')
        [Console]::Out.Flush()
    }
}
"""


class _GsmtcBridge:
    """Proceso persistente ultraligero para consultar GSMTC de Spotify y su carátula sin abrir consolas por ciclo."""

    def __init__(self):
        self._proc = None
        self._lock = threading.Lock()

    def _ensure(self) -> bool:
        if not IS_WINDOWS:
            return False
        if self._proc is not None and self._proc.poll() is None:
            return True
        try:
            self._proc = subprocess.Popen(
                ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", _GSMTC_PS_SCRIPT],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                text=True,
                encoding="utf-8",
                errors="replace",
                bufsize=1,
                creationflags=CREATE_NO_WINDOW,
            )
            return True
        except Exception:
            self._proc = None
            return False

    def request(self, cmd: str = "POLL") -> dict | None:
        with self._lock:
            if not self._ensure():
                return None
            try:
                self._proc.stdin.write(cmd + "\n")
                self._proc.stdin.flush()
                line = self._proc.stdout.readline()
                if not line:
                    self.stop()
                    return None
                return json.loads(line.strip())
            except Exception:
                self.stop()
                return None

    def stop(self):
        proc, self._proc = self._proc, None
        if proc is not None:
            try:
                proc.terminate()
            except Exception:
                pass


_GSMTC = _GsmtcBridge()


def config_path() -> str:
    base = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub")
    return os.path.join(base, "spotify_overlay.json")


def sanitize_config(data, base: dict | None = None) -> dict:
    cfg = dict(base or DEFAULT_CONFIG)
    if not isinstance(data, dict):
        return cfg
    if "enabled" in data:
        cfg["enabled"] = bool(data["enabled"])
    if data.get("corner") in CORNERS:
        cfg["corner"] = data["corner"]
        if "custom_pos" not in data:
            cfg["custom_pos"] = None
    if "custom_pos" in data:
        cp = data["custom_pos"]
        if isinstance(cp, (list, tuple)) and len(cp) == 2:
            try:
                cfg["custom_pos"] = [int(cp[0]), int(cp[1])]
            except (TypeError, ValueError):
                cfg["custom_pos"] = None
        else:
            cfg["custom_pos"] = None
    if "only_when_playing" in data:
        cfg["only_when_playing"] = bool(data["only_when_playing"])
    if "hide_when_closed" in data:
        cfg["hide_when_closed"] = bool(data["hide_when_closed"])
    if "click_through_in_games" in data:
        cfg["click_through_in_games"] = bool(data["click_through_in_games"])
    try:
        cfg["opacity"] = max(25, min(100, int(data.get("opacity", cfg["opacity"]))))
    except (TypeError, ValueError):
        pass
    return cfg


def load_config() -> dict:
    try:
        with open(config_path(), encoding="utf-8") as f:
            return sanitize_config(json.load(f))
    except (OSError, ValueError):
        return dict(DEFAULT_CONFIG)


def save_config(cfg: dict) -> None:
    try:
        os.makedirs(os.path.dirname(config_path()), exist_ok=True)
        with open(config_path(), "w", encoding="utf-8") as f:
            json.dump(cfg, f)
    except OSError:
        pass


def parse_spotify_title(title: str | None) -> dict:
    """Extrae artista y canción del título de ventana de Spotify.exe."""
    raw = (title or "").strip()
    low = raw.lower()
    if not raw or low in ("spotify", "spotify free", "spotify premium"):
        return {"running": bool(raw), "playing": False, "title": "Spotify en pausa" if raw else "Spotify cerrado", "artist": "", "cover": "", "cover_key": ""}
    if " - " in raw:
        artist, song = raw.split(" - ", 1)
        return {"running": True, "playing": True, "title": song.strip() or raw, "artist": artist.strip(), "cover": "", "cover_key": ""}
    return {"running": True, "playing": True, "title": raw, "artist": "Spotify", "cover": "", "cover_key": ""}


def _read_spotify_window_fallback() -> dict:
    if not IS_WINDOWS:
        return parse_spotify_title("")
    try:
        import psutil
        sp_pids = {
            p.info["pid"]
            for p in psutil.process_iter(["pid", "name"])
            if (p.info.get("name") or "").lower() == "spotify.exe"
        }
    except Exception:
        sp_pids = set()

    if not sp_pids:
        return parse_spotify_title("")

    titles = []
    u32 = ctypes.windll.user32
    enum_proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def _cb(hwnd, _lparam):
        if not u32.IsWindowVisible(hwnd):
            return True
        pid = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value not in sp_pids:
            return True
        ln = u32.GetWindowTextLengthW(hwnd)
        if ln > 0:
            buf = ctypes.create_unicode_buffer(ln + 1)
            u32.GetWindowTextW(hwnd, buf, ln + 1)
            txt = buf.value.strip()
            if txt:
                titles.append(txt)
        return True

    u32.EnumWindows(enum_proc(_cb), 0)
    if not titles:
        return parse_spotify_title("")
    best = next((t for t in titles if " - " in t), titles[0])
    return parse_spotify_title(best)


def read_spotify_state(use_gsmtc: bool = True) -> dict:
    """Obtiene canción, artista, estado y ruta de carátula vía GSMTC con fallback a título de ventana."""
    if IS_WINDOWS and use_gsmtc:
        res = _GSMTC.request("POLL")
        if isinstance(res, dict) and res.get("ok") and res.get("title"):
            return {
                "running": True,
                "playing": bool(res.get("playing")),
                "title": str(res.get("title") or "Spotify"),
                "artist": str(res.get("artist") or ""),
                "cover": str(res.get("cover") or ""),
                "cover_key": str(res.get("cover_key") or ""),
            }
    return _read_spotify_window_fallback()


def control_spotify_transport(action: str) -> None:
    """Envía comando directo a la sesión GSMTC de Spotify (sin afectar YouTube/navegador), con fallback a tecla multimedia."""
    cmd_map = {"play": ("PLAY", VK_MEDIA_PLAY_PAUSE), "next": ("NEXT", VK_MEDIA_NEXT_TRACK), "prev": ("PREV", VK_MEDIA_PREV_TRACK)}
    pair = cmd_map.get(action)
    if not pair:
        return
    if IS_WINDOWS:
        res = _GSMTC.request(pair[0])
        if isinstance(res, dict) and res.get("ok"):
            return
    send_media_key(pair[1])


def _spotify_audio_session():
    if not IS_WINDOWS:
        return None
    try:
        from pycaw.pycaw import AudioUtilities, ISimpleAudioVolume
        for s in AudioUtilities.GetAllSessions():
            if s.Process and s.Process.name().lower() == "spotify.exe":
                return s._ctl.QueryInterface(ISimpleAudioVolume)
    except Exception:
        pass
    return None


def _master_audio_endpoint():
    if not IS_WINDOWS:
        return None
    try:
        from ctypes import POINTER, cast
        from comtypes import CLSCTX_ALL
        from pycaw.pycaw import AudioUtilities, IAudioEndpointVolume
        dev = AudioUtilities.GetSpeakers()
        iface = dev.Activate(IAudioEndpointVolume._iid_, CLSCTX_ALL, None)
        return cast(iface, POINTER(IAudioEndpointVolume))
    except Exception:
        return None


def get_spotify_audio_state() -> tuple[int | None, bool, bool]:
    """Lee volumen (0-100), si pertenece a Spotify y estado mute en una sola consulta COM."""
    vol_iface = _spotify_audio_session()
    if vol_iface is not None:
        try:
            return int(round(vol_iface.GetMasterVolume() * 100)), True, bool(vol_iface.GetMute())
        except Exception:
            pass
    ep = _master_audio_endpoint()
    if ep is not None:
        try:
            return int(round(ep.GetMasterVolumeLevelScalar() * 100)), False, bool(ep.GetMute())
        except Exception:
            pass
    return None, False, False


def get_spotify_volume() -> tuple[int | None, bool]:
    vol, is_sp, _ = get_spotify_audio_state()
    return vol, is_sp


def get_spotify_mute() -> bool:
    _, _, muted = get_spotify_audio_state()
    return muted


def toggle_spotify_mute() -> bool | None:
    vol_iface = _spotify_audio_session()
    if vol_iface is not None:
        try:
            nxt = not bool(vol_iface.GetMute())
            vol_iface.SetMute(int(nxt), None)
            return nxt
        except Exception:
            pass
    ep = _master_audio_endpoint()
    if ep is not None:
        try:
            nxt = not bool(ep.GetMute())
            ep.SetMute(int(nxt), None)
            return nxt
        except Exception:
            pass
    return None


def adjust_spotify_volume(delta: float) -> int | None:
    vol_iface = _spotify_audio_session()
    if vol_iface is not None:
        try:
            cur = float(vol_iface.GetMasterVolume())
            nxt = max(0.0, min(1.0, cur + delta))
            vol_iface.SetMasterVolume(nxt, None)
            return int(round(nxt * 100))
        except Exception:
            pass
    ep = _master_audio_endpoint()
    if ep is not None:
        try:
            cur = float(ep.GetMasterVolumeLevelScalar())
            nxt = max(0.0, min(1.0, cur + delta))
            ep.SetMasterVolumeLevelScalar(nxt, None)
            return int(round(nxt * 100))
        except Exception:
            pass
    return None


def send_media_key(vk: int) -> None:
    if not IS_WINDOWS:
        return
    try:
        u32 = ctypes.windll.user32
        u32.keybd_event(vk, 0, 0, 0)
        u32.keybd_event(vk, 0, KEYEVENTF_KEYUP, 0)
    except Exception:
        pass


def spotify_button_rects(width: float, height: float, s: float) -> dict[str, tuple[float, float, float, float]]:
    """Calcula las áreas clicables dentro de las dos micro-cápsulas (transporte y volumen)."""
    bh = 26 * s
    by = (height - bh) / 2
    vol_up_x = width - 9 * s - 18 * s
    vol_dn_x = vol_up_x - 30 * s - 18 * s
    next_x = vol_dn_x - 9 * s - 20 * s
    play_x = next_x - 2 * s - 24 * s
    prev_x = play_x - 2 * s - 20 * s
    return {
        "prev": (prev_x, by, 20 * s, bh),
        "play": (play_x, by, 24 * s, bh),
        "next": (next_x, by, 20 * s, bh),
        "voldown": (vol_dn_x, by, 18 * s, bh),
        "volmute": (vol_dn_x + 18 * s, by, 30 * s, bh),
        "volup": (vol_up_x, by, 18 * s, bh),
    }


def hit_test_button(rects: dict, x: float, y: float) -> str | None:
    for name, (rx, ry, rw, rh) in rects.items():
        if rx <= x <= rx + rw and ry <= y <= ry + rh:
            return name
    return None


def _truncate_text(p, text: str, font, max_w: float) -> str:
    if p.measure(text, font)[0] <= max_w:
        return text
    t = text
    while len(t) > 1 and p.measure(t + "…", font)[0] > max_w:
        t = t[:-1]
    return t + "…"


def paint_spotify_hud(p, state: dict, volume: int | None, width: int, height: int,
                      opacity: int, corner: str | None = None, hover: str | None = None,
                      cover_img=None, muted: bool = False, theme: str = "vortex"):
    s = p.s
    # hereda el tema visual del hud principal (vortex, arena, tactico, ops, pixel)
    go.apply_theme(theme or "vortex")
    go._paint_frame(p, width, height, opacity, (height - 1) / 2, corner=corner)

    # caratula real redondeada a la izquierda (o mosaico vectorial si no hay imagen)
    art_sz = 36 * s
    art_x = 6 * s
    art_y = (height - art_sz) / 2
    art_r = 8 * s
    if cover_img:
        p.image_rounded(cover_img, art_x, art_y, art_sz, art_sz, art_r,
                        stroke=go._argb((255, 255, 255), 42), stroke_w=max(0.8, 0.85 * s))
    else:
        p.round_rect(art_x, art_y, art_sz, art_sz, art_r,
                     fill=go._argb(SPOTIFY_GREEN, 28),
                     stroke=go._argb(SPOTIFY_GREEN, 95), stroke_w=max(0.85, 0.9 * s))
        ic_cx, ic_cy = art_x + art_sz / 2, art_y + art_sz / 2
        p.arc(ic_cx - 6 * s, ic_cy - 5 * s, 12 * s, 6 * s, 210, 120, go._argb(SPOTIFY_GREEN, 240), max(1.3, 1.4 * s))
        p.arc(ic_cx - 5 * s, ic_cy - 1.5 * s, 10 * s, 4.5 * s, 210, 120, go._argb(SPOTIFY_GREEN, 240), max(1.2, 1.2 * s))
        p.arc(ic_cx - 4 * s, ic_cy + 1.8 * s, 8 * s, 3.5 * s, 210, 120, go._argb(SPOTIFY_GREEN, 240), max(1.0, 1.1 * s))

    rects = spotify_button_rects(width, height, s)
    chip_y = 6 * s
    chip_h = height - 12 * s
    chip_r = 8 * s

    # micro-capsula 1: transporte (anterior, play/pausa, siguiente)
    tr_x = rects["prev"][0] - 3 * s
    tr_w = (rects["next"][0] + rects["next"][2]) - rects["prev"][0] + 6 * s
    p.round_rect(tr_x, chip_y, tr_w, chip_h, chip_r,
                 fill=go._argb((255, 255, 255), 12), stroke=go._argb((255, 255, 255), 22), stroke_w=max(0.75, 0.8 * s))

    # micro-capsula 2: volumen (- % + con micro-barra inferior igual a VRAM/RAM del hud principal)
    vl_x = rects["voldown"][0] - 2 * s
    vl_w = (rects["volup"][0] + rects["volup"][2]) - rects["voldown"][0] + 4 * s
    p.round_rect(vl_x, chip_y, vl_w, chip_h, chip_r,
                 fill=go._argb((255, 255, 255), 12), stroke=go._argb((255, 255, 255), 22), stroke_w=max(0.75, 0.8 * s))
    if volume is not None:
        frac = 0.0 if muted else max(0.0, min(1.0, volume / 100.0))
        bx = vl_x + 6 * s
        bw = max(8 * s, vl_w - 12 * s)
        bh = max(1.5, 1.5 * s)
        by = chip_y + chip_h - 3.4 * s
        p.round_rect(bx, by, bw, bh, bh / 2, fill=go._argb((255, 255, 255), 24))
        if frac > 0.02:
            p.round_rect(bx, by, max(bh, bw * frac), bh, bh / 2, fill=go._argb(SPOTIFY_GREEN, 230))

    # titulo y artista con punto luminoso de estado
    tx = art_x + art_sz + 9 * s
    max_txt_w = max(36 * s, tr_x - tx - 8 * s)
    f_title = p.font(10.5, True, "Segoe UI Semibold")
    f_sub = p.font(8.8, False, "Segoe UI")
    title = _truncate_text(p, state.get("title") or "Spotify", f_title, max_txt_w)
    playing = bool(state.get("playing"))
    artist_raw = state.get("artist") or ("Reproduciendo" if playing else "En pausa")
    dot_off = 9 * s
    artist = _truncate_text(p, artist_raw, f_sub, max(20 * s, max_txt_w - dot_off))

    p.text(title, f_title, go._argb((244, 246, 250)), tx, 8 * s)
    dot_col = SPOTIFY_GREEN if playing else (139, 149, 168)
    if playing:
        p.round_rect(tx - 1 * s, 26.5 * s, 6.5 * s, 6.5 * s, 3.25 * s, fill=go._argb(SPOTIFY_GREEN, 55))
    p.round_rect(tx, 27.5 * s, 4.5 * s, 4.5 * s, 2.25 * s, fill=go._argb(dot_col, 245))
    p.text(artist, f_sub, go._argb((180, 192, 210) if playing else (139, 149, 168)), tx + dot_off, 23.5 * s)

    def _btn_hover(name, accent=False):
        rx, ry, rw, rh = rects[name]
        if hover == name:
            p.round_rect(rx, ry + 2 * s, rw, rh - 4 * s, 6 * s,
                         fill=go._argb(SPOTIFY_GREEN if accent else (255, 255, 255), 65 if accent else 32))
        elif accent:
            p.round_rect(rx, ry + 2 * s, rw, rh - 4 * s, 6 * s,
                         fill=go._argb(SPOTIFY_GREEN, 28), stroke=go._argb(SPOTIFY_GREEN, 95), stroke_w=max(0.8, 0.8 * s))

    col_ic = go._argb((244, 246, 250), 235)

    # anterior (<<)
    _btn_hover("prev")
    px, py, pw, ph = rects["prev"]
    pcx, pcy = px + pw / 2, py + ph / 2
    p.rect(pcx - 4.0 * s, pcy - 3.3 * s, max(1.2, 1.3 * s), 6.6 * s, col_ic)
    p.poly([(pcx + 3.4 * s, pcy - 3.3 * s), (pcx - 1.6 * s, pcy), (pcx + 3.4 * s, pcy + 3.3 * s)], fill=col_ic, closed=True)

    # play / pausa
    _btn_hover("play", accent=True)
    plx, ply, plw, plh = rects["play"]
    plcx, plcy = plx + plw / 2, ply + plh / 2
    col_pl = go._argb(SPOTIFY_GREEN, 255)
    if playing:
        p.rect(plcx - 3.0 * s, plcy - 3.8 * s, 2.0 * s, 7.6 * s, col_pl)
        p.rect(plcx + 1.0 * s, plcy - 3.8 * s, 2.0 * s, 7.6 * s, col_pl)
    else:
        p.poly([(plcx - 2.4 * s, plcy - 4.0 * s), (plcx + 3.8 * s, plcy), (plcx - 2.4 * s, plcy + 4.0 * s)], fill=col_pl, closed=True)

    # siguiente (>>)
    _btn_hover("next")
    nx, ny, nw, nh = rects["next"]
    ncx, ncy = nx + nw / 2, ny + nh / 2
    p.poly([(ncx - 3.4 * s, ncy - 3.3 * s), (ncx + 1.6 * s, ncy), (ncx - 3.4 * s, ncy + 3.3 * s)], fill=col_ic, closed=True)
    p.rect(ncx + 2.7 * s, ncy - 3.3 * s, max(1.2, 1.3 * s), 6.6 * s, col_ic)

    # volumen - / % / +
    _btn_hover("voldown")
    vx, vy, vw, vh = rects["voldown"]
    p.rect(vx + vw / 2 - 3.2 * s, vy + vh / 2 - 1.2 * s, 6.4 * s, max(1.2, 1.3 * s), col_ic)

    _btn_hover("volmute")
    vol_txt = "MUTE" if muted else (f"{volume}%" if volume is not None else "--")
    f_vol = p.font(8.2 if muted else 9.0, True, "Segoe UI Semibold")
    vw_txt, vh_txt = p.measure(vol_txt, f_vol)
    mid_x = rects["voldown"][0] + rects["voldown"][2] + (rects["volup"][0] - (rects["voldown"][0] + rects["voldown"][2])) / 2
    vol_col = go._argb((248, 113, 113)) if muted else go._argb((244, 246, 250))
    p.text(vol_txt, f_vol, vol_col, mid_x - vw_txt / 2, (height - vh_txt) / 2 - 0.8 * s)

    _btn_hover("volup")
    ux, uy, uw, uh = rects["volup"]
    ucx, ucy = ux + uw / 2, uy + uh / 2 - 0.5 * s
    p.rect(ucx - 3.2 * s, ucy - 0.6 * s, 6.4 * s, max(1.2, 1.3 * s), col_ic)
    p.rect(ucx - 0.6 * s, ucy - 3.2 * s, max(1.2, 1.3 * s), 6.4 * s, col_ic)


def resolve_spotify_position(corner: str, monitor_rect, width: int, height: int,
                             s: float, game_rect=None, custom_pos=None) -> tuple[int, int, bool]:
    """Calcula (x, y, flotante) respetando posición libre o evitando solapamiento con el HUD de juego."""
    left, top, right, bottom = monitor_rect
    if isinstance(custom_pos, (list, tuple)) and len(custom_pos) == 2:
        cx = max(left, min(int(custom_pos[0]), right - width))
        cy = max(top, min(int(custom_pos[1]), bottom - height))
        return cx, cy, True
    x, y = go.overlay_position(corner, monitor_rect, width, height, 0)
    if not game_rect or game_rect[0] != corner:
        return x, y, False
    gap = int(round(6 * s))
    gh = int(game_rect[2])
    if corner in ("tl", "tc", "tr"):
        y += gh + gap
    else:
        y -= gh + gap
    return x, y, True


class SpotifyOverlay:
    """Ventana interactiva siempre encima con carátula real de Spotify, controles y transparencia ajustable."""

    def __init__(self, fps_monitor=None, on_change=None, get_theme=None, get_game_hud_rect=None):
        self.fps = fps_monitor
        self.on_change = on_change
        self.get_theme = get_theme
        self.get_game_hud_rect = get_game_hud_rect
        self.config = load_config()
        self.hwnd = None
        self._lock = threading.Lock()
        self._hover = None
        self._tracking_mouse = False
        self._is_click_through = False
        self._dragging = False
        self._drag_offset = (0, 0)
        self._last_pos = (0, 0)
        self._last_mon = (0, 0, 1920, 1080)
        self._cur_arrow = None
        self._cur_move = None
        self._cur_hand = None
        self._poll_wake = threading.Event()
        self._state = parse_spotify_title("")
        self._volume = None
        self._muted = False
        self._rects = {}
        self._last_size = (HUD_W, HUD_H)
        self._wndproc_ref = None
        self._cover_img = None
        self._cover_loaded_sig = None

    def _free_cover(self):
        if self._cover_img and go._gdip is not None:
            try:
                go._gdip.GdipDisposeImage(self._cover_img)
            except Exception:
                pass
        self._cover_img = None
        self._cover_loaded_sig = None

    def _sync_cover_image(self):
        cpath = self._state.get("cover") or ""
        ckey = self._state.get("cover_key") or ""
        if not cpath or not os.path.isfile(cpath):
            return
        try:
            sig = (ckey, os.path.getmtime(cpath), os.path.getsize(cpath))
        except OSError:
            return
        if sig == self._cover_loaded_sig and self._cover_img:
            return
        self._free_cover()
        img = go.VP()
        if go._gdip.GdipLoadImageFromFile(cpath, ctypes.byref(img)) == 0 and img.value:
            self._cover_img = img
            self._cover_loaded_sig = sig

    def get_config(self) -> dict:
        with self._lock:
            return dict(self.config)

    def update_config(self, data: dict) -> dict:
        with self._lock:
            self.config = sanitize_config(data, self.config)
            save_config(self.config)
            cfg = dict(self.config)
        if not cfg["enabled"]:
            _GSMTC.stop()
        else:
            self._poll_wake.set()
        self._poke()
        if self.on_change:
            self.on_change(cfg)
        return cfg

    def _poke(self):
        if IS_WINDOWS and self.hwnd:
            go._user32.PostMessageW(self.hwnd, go.WM_APP_REFRESH, 0, 0)

    def start(self):
        if IS_WINDOWS and go._gdip is not None:
            threading.Thread(target=self._poll_loop, daemon=True, name="vch-spotify-poll").start()
            threading.Thread(target=self._run, daemon=True, name="vch-spotify-hud").start()

    def _poll_loop(self):
        # consulta gsmtc y volumen fuera del hilo win32 para nunca congelar el cursor
        while True:
            if self._should_poll():
                try:
                    st = read_spotify_state(use_gsmtc=True)
                    vol, _, muted = get_spotify_audio_state()
                    self._state = st
                    self._volume = vol
                    self._muted = muted
                    self._poke()
                except Exception:
                    pass
            self._poll_wake.wait(1.0)
            self._poll_wake.clear()

    def _run(self):
        try:
            go._user32.SetThreadDpiAwarenessContext(go.VP(-4))
        except Exception:
            pass
        token = ctypes.c_size_t()
        inp = go.GdiplusStartupInput(1, None, False, False)
        if go._gdip.GdiplusStartup(ctypes.byref(token), ctypes.byref(inp), None) != 0:
            return
        self._gdip_token = token
        self._cur_arrow = go._user32.LoadCursorW(None, go.VP(IDC_ARROW))
        self._cur_move = go._user32.LoadCursorW(None, go.VP(IDC_SIZEALL))
        self._cur_hand = go._user32.LoadCursorW(None, go.VP(IDC_HAND))
        hinst = go._kernel32.GetModuleHandleW(None)
        self._wndproc_ref = go.WNDPROC(self._wnd_proc)
        wc = go.WNDCLASSEXW()
        wc.cbSize = ctypes.sizeof(go.WNDCLASSEXW)
        wc.lpfnWndProc = self._wndproc_ref
        wc.hInstance = hinst
        wc.hCursor = self._cur_arrow
        wc.lpszClassName = "VCH_SpotifyOverlay"
        go._user32.RegisterClassExW(ctypes.byref(wc))
        ex = go.WS_EX_TOPMOST | go.WS_EX_TOOLWINDOW | go.WS_EX_LAYERED | go.WS_EX_NOACTIVATE
        self.hwnd = go._user32.CreateWindowExW(ex, "VCH_SpotifyOverlay", "VortexCore Spotify", go.WS_POPUP,
                                               0, 0, 10, 10, None, None, hinst, None)
        if not self.hwnd:
            return
        go._user32.SetTimer(self.hwnd, go.TIMER_ID, 1000, None)
        self._poll_wake.set()
        self._tick()
        msg = wintypes.MSG()
        while go._user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            go._user32.TranslateMessage(ctypes.byref(msg))
            go._user32.DispatchMessageW(ctypes.byref(msg))

    def _in_game_now(self) -> bool:
        snap = self.fps.snapshot() if self.fps else None
        return go.is_game(snap)

    def _should_poll(self) -> bool:
        if not self.config["enabled"]:
            return False
        if self.config.get("only_when_playing") and not self._in_game_now():
            return False
        return True

    def _visible_wanted(self) -> bool:
        if not self._should_poll():
            return False
        if self.config.get("hide_when_closed") and not self._state.get("running"):
            return False
        return True

    def _sync_click_through(self):
        if not self.hwnd:
            return
        want = bool(self.config.get("click_through_in_games") and self._in_game_now())
        if want == self._is_click_through:
            return
        ex = go._user32.GetWindowLongW(self.hwnd, GWL_EXSTYLE)
        new_ex = (ex | WS_EX_TRANSPARENT) if want else (ex & ~WS_EX_TRANSPARENT)
        go._user32.SetWindowLongW(self.hwnd, GWL_EXSTYLE, new_ex)
        self._is_click_through = want
        if want:
            self._hover = None

    def _tick(self):
        if not self._visible_wanted():
            if go._user32.IsWindowVisible(self.hwnd):
                go._user32.ShowWindow(self.hwnd, go.SW_HIDE)
            return
        self._sync_cover_image()
        self._paint_now()

    def _paint_now(self):
        if not self.hwnd:
            return
        self._sync_click_through()
        theme_key = self.get_theme() if self.get_theme else "vortex"
        fg = go._user32.GetForegroundWindow()
        mon = go._user32.MonitorFromWindow(fg or self.hwnd, go.MONITOR_DEFAULTTOPRIMARY)
        mi = go.MONITORINFO()
        mi.cbSize = ctypes.sizeof(go.MONITORINFO)
        go._user32.GetMonitorInfoW(mon, ctypes.byref(mi))
        try:
            dpi = go._user32.GetDpiForWindow(self.hwnd) or 96
        except Exception:
            dpi = 96
        s = dpi / 96.0
        width = int(round(HUD_W * s))
        height = int(round(HUD_H * s))
        self._last_size = (width, height)
        self._rects = spotify_button_rects(width, height, s)
        r = mi.rcMonitor
        self._last_mon = (r.left, r.top, r.right, r.bottom)
        game_rect = self.get_game_hud_rect() if self.get_game_hud_rect else None
        x, y, stacked = resolve_spotify_position(
            self.config["corner"], self._last_mon, width, height, s,
            game_rect=game_rect, custom_pos=self.config.get("custom_pos"),
        )
        self._last_pos = (x, y)

        screen = go._user32.GetDC(None)
        mdc = go._gdi32.CreateCompatibleDC(screen)
        bih = go.BITMAPINFOHEADER()
        bih.biSize = ctypes.sizeof(go.BITMAPINFOHEADER)
        bih.biWidth = width
        bih.biHeight = -height
        bih.biPlanes = 1
        bih.biBitCount = 32
        bits = go.VP()
        dib = go._gdi32.CreateDIBSection(mdc, ctypes.byref(bih), 0, ctypes.byref(bits), None, 0)
        old = go._gdi32.SelectObject(mdc, dib)
        bmp, g = go.VP(), go.VP()
        try:
            go._gdip.GdipCreateBitmapFromScan0(width, height, width * 4, go.PIXEL_FORMAT_32BPP_PARGB, bits, ctypes.byref(bmp))
            go._gdip.GdipGetImageGraphicsContext(bmp, ctypes.byref(g))
            go._gdip.GdipSetSmoothingMode(g, 4)
            go._gdip.GdipSetTextRenderingHint(g, 4)
            go._gdip.GdipGraphicsClear(g, 0)
            painter = go._Painter(g, s)
            try:
                paint_spotify_hud(painter, self._state, self._volume, width, height,
                                  self.config["opacity"], corner=None if stacked else self.config["corner"],
                                  hover=self._hover, cover_img=self._cover_img,
                                  muted=self._muted, theme=theme_key)
            finally:
                painter.close()
            go._gdip.GdipDeleteGraphics(g)
            g = None
            blend = go.BLENDFUNCTION(0, 0, 255, 1)
            go._user32.UpdateLayeredWindow(self.hwnd, screen, ctypes.byref(wintypes.POINT(x, y)),
                                           ctypes.byref(go.SIZE(width, height)), mdc, ctypes.byref(wintypes.POINT(0, 0)),
                                           0, ctypes.byref(blend), go.ULW_ALPHA)
            go._user32.SetWindowPos(self.hwnd, go.HWND_TOPMOST, 0, 0, 0, 0,
                                    go.SWP_NOMOVE | go.SWP_NOSIZE | go.SWP_NOACTIVATE | go.SWP_SHOWWINDOW)
        finally:
            if g:
                go._gdip.GdipDeleteGraphics(g)
            if bmp:
                go._gdip.GdipDisposeImage(bmp)
            go._gdi32.SelectObject(mdc, old)
            go._gdi32.DeleteObject(dib)
            go._gdi32.DeleteDC(mdc)
            go._user32.ReleaseDC(None, screen)

    def _run_action(self, fn):
        def _job():
            try:
                fn()
            finally:
                self._poll_wake.set()
        threading.Thread(target=_job, daemon=True).start()

    def _on_click(self, mx: float, my: float):
        btn = hit_test_button(self._rects, mx, my)
        if not btn:
            return
        if btn in ("prev", "play", "next"):
            self._run_action(lambda: control_spotify_transport(btn))
        elif btn == "volmute":
            self._muted = not self._muted
            self._paint_now()
            self._run_action(toggle_spotify_mute)
        elif btn in ("voldown", "volup"):
            delta = -0.05 if btn == "voldown" else 0.05
            if self._volume is not None:
                self._volume = max(0, min(100, self._volume + (-5 if delta < 0 else 5)))
                self._paint_now()
            self._run_action(lambda: adjust_spotify_volume(delta))

    def _start_drag(self, hwnd):
        pt = wintypes.POINT()
        if not go._user32.GetCursorPos(ctypes.byref(pt)):
            return
        self._dragging = True
        self._drag_offset = (pt.x - self._last_pos[0], pt.y - self._last_pos[1])
        go._user32.SetCapture(hwnd)
        if self._cur_move:
            go._user32.SetCursor(self._cur_move)

    def _finish_drag(self):
        if not self._dragging:
            return
        self._dragging = False
        go._user32.ReleaseCapture()
        with self._lock:
            save_config(self.config)
        self._paint_now()

    def _wnd_proc(self, hwnd, msg, wparam, lparam):
        if msg == WM_MOUSEACTIVATE:
            return MA_NOACTIVATE
        if msg == WM_SETCURSOR:
            if (lparam & 0xFFFF) == HTCLIENT:
                cur = self._cur_move if self._dragging else (self._cur_hand if self._hover else self._cur_arrow)
                if cur:
                    go._user32.SetCursor(cur)
                return 1
        if msg == go.WM_TIMER or msg == go.WM_APP_REFRESH:
            if not self._dragging:
                self._tick()
            return 0
        if msg == WM_MOUSEMOVE:
            if self._dragging:
                pt = wintypes.POINT()
                if go._user32.GetCursorPos(ctypes.byref(pt)):
                    w, h = self._last_size
                    left, top, right, bottom = self._last_mon
                    nx = max(left, min(pt.x - self._drag_offset[0], right - w))
                    ny = max(top, min(pt.y - self._drag_offset[1], bottom - h))
                    self._last_pos = (nx, ny)
                    with self._lock:
                        self.config["custom_pos"] = [nx, ny]
                    go._user32.SetWindowPos(hwnd, go.HWND_TOPMOST, nx, ny, 0, 0,
                                            go.SWP_NOSIZE | go.SWP_NOACTIVATE)
                return 0
            if not self._tracking_mouse:
                tme = _TRACKMOUSEEVENT(ctypes.sizeof(_TRACKMOUSEEVENT), TME_LEAVE, hwnd, 0)
                if go._user32.TrackMouseEvent(ctypes.byref(tme)):
                    self._tracking_mouse = True
            mx = ctypes.c_short(lparam & 0xFFFF).value
            my = ctypes.c_short((lparam >> 16) & 0xFFFF).value
            hv = hit_test_button(self._rects, mx, my)
            if hv != self._hover:
                self._hover = hv
                cur = self._cur_hand if hv else self._cur_arrow
                if cur:
                    go._user32.SetCursor(cur)
                self._paint_now()
            return 0
        if msg == WM_MOUSELEAVE:
            self._tracking_mouse = False
            if self._hover is not None and not self._dragging:
                self._hover = None
                if self._cur_arrow:
                    go._user32.SetCursor(self._cur_arrow)
                self._paint_now()
            return 0
        if msg == WM_LBUTTONDOWN:
            mx = ctypes.c_short(lparam & 0xFFFF).value
            my = ctypes.c_short((lparam >> 16) & 0xFFFF).value
            if hit_test_button(self._rects, mx, my):
                self._on_click(mx, my)
            else:
                self._start_drag(hwnd)
            return 0
        if msg == WM_LBUTTONUP:
            self._finish_drag()
            return 0
        if msg == WM_RBUTTONDOWN:
            self._start_drag(hwnd)
            return 0
        if msg == WM_RBUTTONUP:
            self._finish_drag()
            return 0
        if msg == WM_MOUSEWHEEL:
            delta = ctypes.c_short((wparam >> 16) & 0xFFFF).value
            step = 0.05 if delta > 0 else -0.05
            if self._volume is not None:
                self._volume = max(0, min(100, self._volume + (5 if delta > 0 else -5)))
                self._paint_now()
            self._run_action(lambda: adjust_spotify_volume(step))
            return 0
        return go._user32.DefWindowProcW(hwnd, msg, wparam, lparam)
