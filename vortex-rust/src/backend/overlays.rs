// overlays nativos en rust: spotify gsmtc + caratula + wasapi por app + fps presentmon
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::System;

use crate::backend::hardware::CREATE_NO_WINDOW;

#[derive(Debug, Clone)]
pub struct GameHudConfig {
    pub enabled: bool,
    pub only_in_games: bool,
    pub corner: String,
    pub opacity: i32,
    pub theme: String, // "auto", "ps5", "vortex", "tactico", "arena", "ops", "pixel", "competitivo"
    pub style: String, // "integrated", "compact", "detailed"
    pub size: String,  // "s", "m", "l"
    pub show_fps: bool,
    pub show_cpu: bool,
    pub show_gpu: bool,
    pub show_vram: bool,
    pub show_ram: bool,
    pub show_fan: bool,
    pub show_bat: bool,
    pub show_sys: bool,
}

impl Default for GameHudConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            only_in_games: true,
            corner: String::from("tr"),
            opacity: 88,
            theme: String::from("ps5"),
            style: String::from("integrated"),
            size: String::from("m"),
            show_fps: true,
            show_cpu: true,
            show_gpu: true,
            show_vram: true,
            show_ram: true,
            show_fan: true,
            show_bat: true,
            show_sys: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpotifyHudConfig {
    pub enabled: bool,
    pub only_in_games: bool,
    pub hide_when_closed: bool,
    pub click_through_in_games: bool,
    pub corner: String,
    pub opacity: i32,
    pub custom_pos: Option<(f32, f32)>,
}

impl Default for SpotifyHudConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            only_in_games: false,
            hide_when_closed: true,
            click_through_in_games: false,
            corner: String::from("tl"),
            opacity: 90,
            custom_pos: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpotifyTrackState {
    pub spotify_running: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub cover_key: String,
    pub cover_rgba: Option<(u32, u32, Vec<u8>)>,
    pub volume_pct: i32,
    pub muted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FpsSnapshot {
    pub fps: Option<u32>,
    #[allow(dead_code)]
    pub frametime_ms: Option<f32>,
    pub fg_exe: String,
    pub fg_is_game: bool,
}

const NON_GAME_EXES: &[&str] = &[
    "dwm.exe",
    "explorer.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "systemsettings.exe",
    "taskmgr.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "wt.exe",
    "conhost.exe",
    "chrome.exe",
    "msedge.exe",
    "msedgewebview2.exe",
    "brave.exe",
    "firefox.exe",
    "opera.exe",
    "vivaldi.exe",
    "discord.exe",
    "spotify.exe",
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "riotclientux.exe",
    "obs64.exe",
    "code.exe",
    "cursor.exe",
    "antigravity.exe",
    "windsurf.exe",
    "notepad.exe",
    "vortex_hub.exe",
    "vortexcorehub.exe",
];

fn app_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base).join("VortexCoreHub");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn cfg_file() -> PathBuf {
    app_data_dir().join("rust_huds.cfg")
}

pub fn load_hud_configs() -> (GameHudConfig, SpotifyHudConfig) {
    let mut g = GameHudConfig::default();
    let mut s = SpotifyHudConfig::default();
    if let Ok(txt) = fs::read_to_string(cfg_file()) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "game.enabled" => g.enabled = v == "true",
                    "game.only_in_games" => g.only_in_games = v == "true",
                    "game.corner" => g.corner = v.to_string(),
                    "game.opacity" => g.opacity = v.parse().unwrap_or(88),
                    "game.theme" => g.theme = v.to_string(),
                    "game.style" => g.style = v.to_string(),
                    "game.size" => g.size = v.to_string(),
                    "game.show_fps" => g.show_fps = v == "true",
                    "game.show_cpu" => g.show_cpu = v == "true",
                    "game.show_gpu" => g.show_gpu = v == "true",
                    "game.show_vram" => g.show_vram = v == "true",
                    "game.show_ram" => g.show_ram = v == "true",
                    "game.show_fan" => g.show_fan = v == "true",
                    "game.show_bat" => g.show_bat = v == "true",
                    "game.show_sys" => g.show_sys = v == "true",
                    "sp.enabled" => s.enabled = v == "true",
                    "sp.only_in_games" => s.only_in_games = v == "true",
                    "sp.hide_when_closed" => s.hide_when_closed = v == "true",
                    "sp.click_through" => s.click_through_in_games = v == "true",
                    "sp.corner" => s.corner = v.to_string(),
                    "sp.opacity" => s.opacity = v.parse().unwrap_or(90),
                    _ => {}
                }
            }
        }
    }
    (g, s)
}

pub fn save_hud_configs(g: &GameHudConfig, s: &SpotifyHudConfig) {
    let txt = format!(
        "game.enabled={}\ngame.only_in_games={}\ngame.corner={}\ngame.opacity={}\ngame.theme={}\ngame.style={}\ngame.size={}\ngame.show_fps={}\ngame.show_cpu={}\ngame.show_gpu={}\ngame.show_vram={}\ngame.show_ram={}\ngame.show_fan={}\ngame.show_bat={}\ngame.show_sys={}\nsp.enabled={}\nsp.only_in_games={}\nsp.hide_when_closed={}\nsp.click_through={}\nsp.corner={}\nsp.opacity={}\n",
        g.enabled,
        g.only_in_games,
        g.corner,
        g.opacity,
        g.theme,
        g.style,
        g.size,
        g.show_fps,
        g.show_cpu,
        g.show_gpu,
        g.show_vram,
        g.show_ram,
        g.show_fan,
        g.show_bat,
        g.show_sys,
        s.enabled,
        s.only_in_games,
        s.hide_when_closed,
        s.click_through_in_games,
        s.corner,
        s.opacity
    );
    let _ = fs::write(cfg_file(), txt);
}

/// Obtiene los centimetros/pixeles reales del monitor primario para anclar los HUDs a las esquinas.
pub fn primary_screen_size() -> (f32, f32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280) as f32;
        let h = GetSystemMetrics(SM_CYSCREEN).max(720) as f32;
        (w, h)
    }
}

pub fn corner_position(corner: &str, hud_w: f32, hud_h: f32, y_offset: f32) -> (f32, f32) {
    let (sw, sh) = primary_screen_size();
    let pad = 0.0;
    match corner {
        "tl" => (pad, pad + y_offset),
        "tc" => (((sw - hud_w) * 0.5).max(0.0), pad + y_offset),
        "tr" => ((sw - hud_w - pad).max(0.0), pad + y_offset),
        "bl" => (pad, (sh - hud_h - pad - y_offset).max(0.0)),
        "bc" => (((sw - hud_w) * 0.5).max(0.0), (sh - hud_h - pad - y_offset).max(0.0)),
        "br" => ((sw - hud_w - pad).max(0.0), (sh - hud_h - pad - y_offset).max(0.0)),
        _ => (pad, pad + y_offset),
    }
}

/// Detecta si el usuario pulsó Ctrl+Shift+F10 para mostrar/ocultar el HUD en juego.
pub fn poll_hud_hotkey_pressed(was_down: &mut bool) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_F10, VK_SHIFT,
    };
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
        let f10 = (GetAsyncKeyState(VK_F10.0 as i32) as u16 & 0x8000) != 0;
        let now_down = ctrl && shift && f10;
        let triggered = now_down && !*was_down;
        *was_down = now_down;
        triggered
    }
}

fn collect_spotify_pids(sys: &System) -> HashSet<u32> {
    sys.processes()
        .iter()
        .filter_map(|(pid, p)| {
            if p.name().to_string_lossy().eq_ignore_ascii_case("spotify.exe") {
                Some(pid.as_u32())
            } else {
                None
            }
        })
        .collect()
}

/// Lee o modifica el volumen exclusivo de Spotify.exe mediante sesiones WASAPI (ISimpleAudioVolume).
pub fn control_spotify_app_volume(
    spotify_pids: &HashSet<u32>,
    delta: Option<f32>,
    toggle_mute: bool,
) -> Option<(i32, bool)> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    if spotify_pids.is_empty() {
        return None;
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| -> windows::core::Result<Option<(i32, bool)>> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let list = mgr.GetSessionEnumerator()?;
            let count = list.GetCount()?;
            let mut found = None;

            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = ctrl2.GetProcessId() else { continue };
                if !spotify_pids.contains(&pid) {
                    continue;
                }
                let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
                let mut cur_v = vol.GetMasterVolume().unwrap_or(1.0);
                let mut cur_m = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                if let Some(d) = delta {
                    cur_v = (cur_v + d).clamp(0.0, 1.0);
                    let _ = vol.SetMasterVolume(cur_v, std::ptr::null());
                    if d > 0.0 && cur_m {
                        cur_m = false;
                        let _ = vol.SetMute(false, std::ptr::null());
                    }
                }
                if toggle_mute {
                    cur_m = !cur_m;
                    let _ = vol.SetMute(cur_m, std::ptr::null());
                }
                found = Some(((cur_v * 100.0).round() as i32, cur_m));
            }
            Ok(found)
        })();
        CoUninitialize();
        res.ok().flatten()
    }
}

/// Consulta estado, canción, artista y carátula de Spotify usando WinRT GSMTC nativo en Rust (0 PowerShell).
pub fn poll_spotify_state(sys: &System, prev: &SpotifyTrackState) -> SpotifyTrackState {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::DataReader;

    let pids = collect_spotify_pids(sys);
    if pids.is_empty() {
        return SpotifyTrackState {
            spotify_running: false,
            volume_pct: 100,
            ..Default::default()
        };
    }

    let (vol_pct, muted) = control_spotify_app_volume(&pids, None, false)
        .unwrap_or((if prev.volume_pct > 0 { prev.volume_pct } else { 100 }, prev.muted));

    let winrt_res = (|| -> windows::core::Result<Option<SpotifyTrackState>> {
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let res = (|| -> windows::core::Result<Option<SpotifyTrackState>> {
            let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
            let sessions = mgr.GetSessions()?;
            let count = sessions.Size()?;

            for i in 0..count {
                let sess = sessions.GetAt(i)?;
                let app_id = sess.SourceAppUserModelId()?.to_string();
                if !app_id.to_lowercase().contains("spotify") {
                    continue;
                }
                let pb = sess.GetPlaybackInfo()?;
                let playing = pb.PlaybackStatus()?
                    == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                let props = sess.TryGetMediaPropertiesAsync()?.get()?;
                let title = props.Title()?.to_string();
                let artist = props.Artist()?.to_string();
                let key = format!("{artist}|{title}");

                let cover_rgba =
                    if !title.is_empty() && key == prev.cover_key && prev.cover_rgba.is_some() {
                        prev.cover_rgba.clone()
                    } else if !title.is_empty()
                        && let Ok(thumb_ref) = props.Thumbnail()
                        && let Ok(op) = thumb_ref.OpenReadAsync()
                        && let Ok(stream) = op.get()
                    {
                        let sz = (stream.Size().unwrap_or(0) as u32).min(4 * 1024 * 1024);
                        if sz > 32
                            && let Ok(reader) = DataReader::CreateDataReader(&stream)
                            && reader.LoadAsync(sz).and_then(|o| o.get()).is_ok()
                        {
                            let mut bytes = vec![0u8; sz as usize];
                            if reader.ReadBytes(&mut bytes).is_ok()
                                && let Ok(img) = image::load_from_memory(&bytes)
                            {
                                let thumb = img.thumbnail(96, 96).to_rgba8();
                                let (w, h) = thumb.dimensions();
                                Some((w, h, thumb.into_raw()))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                return Ok(Some(SpotifyTrackState {
                    spotify_running: true,
                    playing,
                    title,
                    artist,
                    cover_key: key,
                    cover_rgba,
                    volume_pct: vol_pct,
                    muted,
                }));
            }
            Ok(None)
        })();
        unsafe {
            CoUninitialize();
        }
        res
    })();

    if let Ok(Some(st)) = winrt_res {
        return st;
    }

    // si spotify esta abierto pero aun no registro sesion gsmtc
    SpotifyTrackState {
        spotify_running: true,
        playing: false,
        title: String::from("Spotify abierto"),
        artist: String::from("Reproduce una canción"),
        cover_key: String::new(),
        cover_rgba: None,
        volume_pct: vol_pct,
        muted,
    }
}

/// Controla Play/Pausa, Siguiente o Anterior directamente sobre la sesión GSMTC de Spotify.
pub fn spotify_transport_native(cmd: &str) -> bool {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let res = (|| -> windows::core::Result<bool> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let sessions = mgr.GetSessions()?;
        for i in 0..sessions.Size()? {
            let sess = sessions.GetAt(i)?;
            if !sess.SourceAppUserModelId()?.to_string().to_lowercase().contains("spotify") {
                continue;
            }
            let ok = match cmd {
                "play" => sess.TryTogglePlayPauseAsync()?.get()?,
                "next" => sess.TrySkipNextAsync()?.get()?,
                "prev" => sess.TrySkipPreviousAsync()?.get()?,
                _ => false,
            };
            return Ok(ok);
        }
        Ok(false)
    })();
    res.unwrap_or(false)
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                let _ = chars.next();
                for nc in chars.by_ref() {
                    if ('@'..='~').contains(&nc) {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                let _ = chars.next();
                for nc in chars.by_ref() {
                    if nc == '\x07' {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Medidor de FPS real en segundo plano usando PresentMon.exe embebido (soporta stdout UTF-16LE y UTF-8).
pub struct FpsMonitor {
    frames: Arc<Mutex<HashMap<u32, VecDeque<(Instant, f32)>>>>,
    app_frames: Arc<Mutex<HashMap<String, VecDeque<(Instant, f32)>>>>,
    child: Mutex<Option<Child>>,
    wanted: AtomicBool,
    last_start: Mutex<Option<Instant>>,
}

struct PmColumns {
    app_col: Option<usize>,
    pid_col: usize,
    ms_col: usize,
}

fn decode_presentmon_chunk(raw: &[u8], utf16_mode: &mut Option<bool>, carry: &mut Vec<u8>) -> String {
    carry.extend_from_slice(raw);
    if utf16_mode.is_none() {
        if carry.len() < 4 {
            return String::new();
        }
        if carry[0] == 0xFF && carry[1] == 0xFE {
            *utf16_mode = Some(true);
            carry.drain(..2);
        } else if carry[0] == 0xEF && carry[1] == 0xBB && carry[2] == 0xBF {
            *utf16_mode = Some(false);
            carry.drain(..3);
        } else {
            let nulls_odd = carry.iter().skip(1).step_by(2).take(8).filter(|&&b| b == 0).count();
            *utf16_mode = Some(nulls_odd >= 2);
        }
    }

    if *utf16_mode == Some(true) {
        let even_len = carry.len() & !1;
        if even_len == 0 {
            return String::new();
        }
        let u16s: Vec<u16> = carry[..even_len]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        carry.drain(..even_len);
        String::from_utf16_lossy(&u16s)
    } else {
        let s = String::from_utf8_lossy(carry).into_owned();
        carry.clear();
        s
    }
}

fn parse_presentmon_header(line: &str) -> Option<PmColumns> {
    let mut app_col = None;
    let mut pid_col = None;
    let mut ms_col = None;
    for (idx, col) in line.split(',').enumerate() {
        let low = col.trim().trim_start_matches('\u{feff}').to_lowercase();
        match low.as_str() {
            "application" => app_col = Some(idx),
            "processid" => pid_col = Some(idx),
            "msbetweenpresents" | "frametime" => ms_col = Some(idx),
            _ => {}
        }
    }
    Some(PmColumns {
        app_col,
        pid_col: pid_col?,
        ms_col: ms_col?,
    })
}

fn stop_leaked_vortex_etw_sessions() {
    if let Ok(out) = Command::new("logman")
        .args(["query", "-ets"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let name = line.split_whitespace().next().unwrap_or("");
            if name.starts_with("VortexRustFps") {
                let _ = Command::new("logman")
                    .args(["stop", name, "-ets"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
        }
    }
}

impl FpsMonitor {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            frames: Arc::new(Mutex::new(HashMap::new())),
            app_frames: Arc::new(Mutex::new(HashMap::new())),
            child: Mutex::new(None),
            wanted: AtomicBool::new(false),
            last_start: Mutex::new(None),
        })
    }

    fn ensure_presentmon_exe() -> Option<PathBuf> {
        let bytes = include_bytes!("../../../tools/PresentMon.exe");
        let target = app_data_dir().join("PresentMon.exe");
        let needs_write = match fs::metadata(&target) {
            Ok(m) => m.len() as usize != bytes.len(),
            Err(_) => true,
        };
        if needs_write && fs::write(&target, bytes).is_err() {
            return None;
        }
        Some(target)
    }

    pub fn set_wanted(self: &Arc<Self>, wanted: bool) {
        self.wanted.store(wanted, Ordering::Relaxed);
        let mut guard = match self.child.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if !wanted {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            stop_leaked_vortex_etw_sessions();
            if let Ok(mut f) = self.frames.lock() {
                f.clear();
            }
            if let Ok(mut af) = self.app_frames.lock() {
                af.clear();
            }
            return;
        }
        if let Some(ref mut c) = *guard
            && c.try_wait().ok().flatten().is_none()
        {
            return;
        }

        if let Ok(mut ls) = self.last_start.lock() {
            if let Some(prev) = *ls
                && prev.elapsed() < Duration::from_secs(8)
            {
                return;
            }
            *ls = Some(Instant::now());
        }

        let Some(exe) = Self::ensure_presentmon_exe() else {
            return;
        };
        stop_leaked_vortex_etw_sessions();
        let args_list = [
            "--output_stdout",
            "--no_console_stats",
            "--v1_metrics",
            "--stop_existing_session",
        ];

        if let Ok(mut child) = Command::new(&exe)
            .args(args_list)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            if let Some(mut stdout) = child.stdout.take() {
                let frames_ref = Arc::clone(&self.frames);
                let app_frames_ref = Arc::clone(&self.app_frames);
                thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    let mut carry = Vec::new();
                    let mut utf16_mode: Option<bool> = None;
                    let mut line_buf = String::new();
                    let mut header: Option<PmColumns> = None;

                    loop {
                        let Ok(n) = stdout.read(&mut buf) else { break };
                        if n == 0 {
                            break;
                        }
                        let chunk = decode_presentmon_chunk(&buf[..n], &mut utf16_mode, &mut carry);
                        line_buf.push_str(&chunk);
                        while let Some(nl) = line_buf.find('\n') {
                            let raw_line = line_buf[..nl].trim_end_matches('\r').to_string();
                            line_buf.drain(..=nl);
                            let line = strip_ansi(&raw_line);
                            if line.trim().is_empty() {
                                continue;
                            }
                            if header.is_none() {
                                header = parse_presentmon_header(&line);
                                continue;
                            }
                            let Some(ref cols_info) = header else { continue };
                            let cols: Vec<&str> = line.split(',').collect();
                            let Some(pid_s) = cols.get(cols_info.pid_col) else { continue };
                            let Some(ms_s) = cols.get(cols_info.ms_col) else { continue };
                            let (Ok(pid), Ok(ms)) =
                                (pid_s.trim().parse::<u32>(), ms_s.trim().parse::<f32>())
                            else {
                                continue;
                            };
                            if !(0.2..=500.0).contains(&ms) {
                                continue;
                            }
                            let app_key = cols_info
                                .app_col
                                .and_then(|ai| cols.get(ai))
                                .map(|s| s.trim().to_lowercase())
                                .filter(|s| !s.is_empty());

                            let now = Instant::now();
                            if let Ok(mut map) = frames_ref.lock() {
                                let q = map.entry(pid).or_default();
                                q.push_back((now, ms));
                                while q
                                    .front()
                                    .map(|(t, _)| {
                                        now.duration_since(*t) > Duration::from_millis(1200)
                                    })
                                    .unwrap_or(false)
                                {
                                    q.pop_front();
                                }
                            }
                            if let Some(ak) = app_key
                                && let Ok(mut amap) = app_frames_ref.lock()
                            {
                                let q = amap.entry(ak).or_default();
                                q.push_back((now, ms));
                                while q
                                    .front()
                                    .map(|(t, _)| {
                                        now.duration_since(*t) > Duration::from_millis(1200)
                                    })
                                    .unwrap_or(false)
                                {
                                    q.pop_front();
                                }
                            }
                        }
                    }
                });
            }
            *guard = Some(child);
        }
    }

    pub fn snapshot(
        self: &Arc<Self>,
        sys: &System,
        active_game_exe: Option<&str>,
    ) -> FpsSnapshot {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };

        if self.wanted.load(Ordering::Relaxed) {
            let needs_restart = self
                .child
                .lock()
                .ok()
                .map(|mut g| {
                    g.as_mut()
                        .map(|c| c.try_wait().ok().flatten().is_some())
                        .unwrap_or(true)
                })
                .unwrap_or(false);
            if needs_restart {
                self.set_wanted(true);
            }
        }

        let mut fg_pid = 0u32;
        let mut fg_fullscreen = false;
        unsafe {
            use windows_sys::Win32::Foundation::RECT;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetSystemMetrics, GetWindowRect, SM_CXSCREEN, SM_CYSCREEN,
            };
            let hwnd = GetForegroundWindow();
            if !hwnd.is_null() {
                GetWindowThreadProcessId(hwnd, &mut fg_pid);
                let mut rc: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut rc) != 0 {
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    let sw = GetSystemMetrics(SM_CXSCREEN).max(1280);
                    let sh = GetSystemMetrics(SM_CYSCREEN).max(720);
                    if w >= sw - 8 && h >= sh - 8 {
                        fg_fullscreen = true;
                    }
                }
            }
        }

        let fg_exe = sys
            .processes()
            .iter()
            .find(|(p, _)| p.as_u32() == fg_pid)
            .map(|(_, pr)| pr.name().to_string_lossy().to_string())
            .unwrap_or_default();
        let low = fg_exe.to_lowercase();
        let is_non_game = low.is_empty()
            || NON_GAME_EXES.contains(&low.as_str())
            || low.contains("webview")
            || low.contains("electron")
            || low.contains("vscode")
            || low.contains("cursor");

        let mut fps = None;
        let mut frametime_ms = None;
        let now = Instant::now();

        let calc_avg = |q: &mut VecDeque<(Instant, f32)>| -> Option<(u32, f32)> {
            while q
                .front()
                .map(|(t, _)| now.duration_since(*t) > Duration::from_millis(1800))
                .unwrap_or(false)
            {
                q.pop_front();
            }
            if !q.is_empty() {
                let sum: f32 = q.iter().map(|(_, ms)| *ms).sum();
                let avg = sum / (q.len() as f32);
                if avg > 0.1 {
                    return Some((
                        (1000.0 / avg).round() as u32,
                        (avg * 10.0).round() / 10.0,
                    ));
                }
            }
            None
        };

        if fg_pid > 0
            && let Ok(mut map) = self.frames.lock()
            && let Some(q) = map.get_mut(&fg_pid)
            && let Some((f, ms)) = calc_avg(q)
        {
            fps = Some(f);
            frametime_ms = Some(ms);
        }

        if fps.is_none()
            && !low.is_empty()
            && let Ok(mut amap) = self.app_frames.lock()
        {
            let res = if let Some(q) = amap.get_mut(&low) {
                calc_avg(q)
            } else if let Some(q) = amap.get_mut(low.trim_end_matches(".exe")) {
                calc_avg(q)
            } else {
                None
            };
            if let Some((f, ms)) = res {
                fps = Some(f);
                frametime_ms = Some(ms);
            }
        }

        // si estamos en otro monitor o usando recortes mientras hay un juego activo, tomar sus fps reales
        if fps.is_none()
            && let Some(ag) = active_game_exe
            && let Ok(mut amap) = self.app_frames.lock()
        {
            let ag_low = ag.to_lowercase();
            let res = if let Some(q) = amap.get_mut(&ag_low) {
                calc_avg(q)
            } else if let Some(q) = amap.get_mut(ag_low.trim_end_matches(".exe")) {
                calc_avg(q)
            } else {
                None
            };
            if let Some((f, ms)) = res {
                fps = Some(f);
                frametime_ms = Some(ms);
            }
        }

        let fg_is_game = !is_non_game
            && (active_game_exe.is_some() || fg_fullscreen || fps.unwrap_or(0) >= 10);
        FpsSnapshot {
            fps,
            frametime_ms,
            fg_exe,
            fg_is_game,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_corner_position_stays_within_bounds() {
        for c in ["tl", "tc", "tr", "bl", "bc", "br"] {
            let (x, y) = corner_position(c, 520.0, 36.0, 0.0);
            assert!(x >= 0.0 && y >= 0.0);
        }
    }

    #[test]
    fn test_presentmon_utf16le_and_utf8_decoding() {
        let csv = "Application,ProcessID,TimeInSeconds,MsBetweenPresents\r\nRocketLeague.exe,1234,1.0,8.33\r\n";
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for u in csv.encode_utf16() {
            utf16_bytes.extend_from_slice(&u.to_le_bytes());
        }
        let mut mode = None;
        let mut carry = Vec::new();
        let decoded = decode_presentmon_chunk(&utf16_bytes, &mut mode, &mut carry);
        assert_eq!(mode, Some(true));
        let first_line = decoded.lines().next().unwrap();
        let cols = parse_presentmon_header(first_line).unwrap();
        assert_eq!(cols.pid_col, 1);
        assert_eq!(cols.ms_col, 3);
    }
}
