// audio core audio wasapi com, nombre real del dispositivo de salida, equalizer apo e inicio de windows
use std::collections::BTreeMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use sysinfo::System;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

use crate::backend::hardware::CREATE_NO_WINDOW;

#[derive(Debug, Clone)]
pub struct StartupApp {
    pub name: String,
    pub command: String,
    pub scope: String,
    pub enabled: bool,
}

fn extract_exe_from_command(cmd: &str) -> Option<String> {
    let t = cmd.trim();
    if t.is_empty() {
        return None;
    }
    let raw = if let Some(rest) = t.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else if let Some(idx) = t.to_lowercase().find(".exe") {
        &t[..idx + 4]
    } else {
        t.split_whitespace().next().unwrap_or("")
    };
    let expanded = if raw.contains('%') {
        let mut s = raw.to_string();
        for (k, v) in std::env::vars() {
            let pat = format!("%{k}%");
            if s.to_lowercase().contains(&pat.to_lowercase()) {
                let re_len = pat.len();
                if let Some(pos) = s.to_lowercase().find(&pat.to_lowercase()) {
                    s.replace_range(pos..pos + re_len, &v);
                }
            }
        }
        s
    } else {
        raw.to_string()
    };
    if Path::new(&expanded).is_file() {
        Some(expanded)
    } else {
        None
    }
}

pub fn extract_startup_icon_rgba(command: &str) -> Option<(u32, u32, Vec<u8>)> {
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let exe_path = extract_exe_from_command(command)?;
    let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut sfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut sfi,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || sfi.hIcon.is_null() {
            return None;
        }
        let hicon = sfi.hIcon;
        let mut ii: ICONINFO = zeroed();
        if GetIconInfo(hicon, &mut ii) == 0 {
            DestroyIcon(hicon);
            return None;
        }
        let hbm = if !ii.hbmColor.is_null() {
            ii.hbmColor
        } else {
            ii.hbmMask
        };
        let mut bm: BITMAP = zeroed();
        let got = windows_sys::Win32::Graphics::Gdi::GetObjectW(
            hbm as _,
            size_of::<BITMAP>() as i32,
            &mut bm as *mut BITMAP as _,
        );
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            if !ii.hbmColor.is_null() {
                DeleteObject(ii.hbmColor as _);
            }
            if !ii.hbmMask.is_null() {
                DeleteObject(ii.hbmMask as _);
            }
            DestroyIcon(hicon);
            return None;
        }

        let w = bm.bmWidth as u32;
        let h = bm.bmHeight as u32;
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w as i32;
        bmi.bmiHeader.biHeight = -(h as i32); // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut buf = vec![0u8; (w * h * 4) as usize];
        let hdc = CreateCompatibleDC(null_mut());
        let ok = if !hdc.is_null() {
            let lines = GetDIBits(
                hdc,
                hbm as _,
                0,
                h,
                buf.as_mut_ptr() as _,
                &mut bmi,
                DIB_RGB_COLORS,
            );
            DeleteDC(hdc);
            lines > 0
        } else {
            false
        };
        if !ii.hbmColor.is_null() {
            DeleteObject(ii.hbmColor as _);
        }
        if !ii.hbmMask.is_null() {
            DeleteObject(ii.hbmMask as _);
        }
        DestroyIcon(hicon);

        if !ok {
            return None;
        }
        // bgra -> rgba
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some((w, h, buf))
    }
}

#[derive(Debug, Clone)]
pub struct AudioAppSession {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
    pub volume_pct: i32,
    pub muted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub volume_pct: i32,
    pub muted: bool,
    pub apps: Vec<AudioAppSession>,
}

const KNOWN_GAMES: &[&str] = &[
    "rocketleague.exe",
    "gta5.exe",
    "gtav.exe",
    "valorant-win64-shipping.exe",
    "cs2.exe",
    "fortniteclient-win64-shipping.exe",
    "r5apex.exe",
    "overwatch.exe",
    "eldenring.exe",
    "cyberpunk2077.exe",
    "minecraft.windows.exe",
    "cod.exe",
    "league of legends.exe",
    "dota2.exe",
    "fc24.exe",
    "fc25.exe",
    "helldivers2.exe",
    "forzahorizon5.exe",
];

pub fn list_startup_apps() -> Vec<StartupApp> {
    let mut list = Vec::new();
    let roots = [
        (
            "Usuario",
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            "Sistema",
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
    ];

    for (scope_lbl, hive_id, run_path, app_path) in roots {
        let hive = RegKey::predef(hive_id);
        let approved = hive.open_subkey_with_flags(app_path, KEY_READ).ok();
        if let Ok(run_key) = hive.open_subkey_with_flags(run_path, KEY_READ) {
            for item in run_key.enum_values().flatten() {
                let (name, val) = item;
                let cmd = val.to_string();
                let mut enabled = true;
                if let Some(ref ak) = approved
                    && let Ok(raw) = ak.get_raw_value(&name)
                    && let Some(&first_byte) = raw.bytes.first()
                {
                    enabled = (first_byte & 1) == 0;
                }
                list.push(StartupApp {
                    name,
                    command: cmd,
                    scope: scope_lbl.to_string(),
                    enabled,
                });
            }
        }
    }
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

pub fn toggle_startup_app(name: &str, scope: &str, enable: bool) -> bool {
    let hive_id = if scope == "Sistema" {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    let hive = RegKey::predef(hive_id);
    let app_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    if let Ok((ak, _)) = hive.create_subkey(app_path) {
        let mut bytes = [0u8; 12];
        bytes[0] = if enable { 0x02 } else { 0x03 };
        let reg_val = winreg::RegValue {
            vtype: winreg::enums::REG_BINARY,
            bytes: bytes.to_vec(),
        };
        return ak.set_raw_value(name, &reg_val).is_ok();
    }
    false
}

pub fn is_vortex_autostart_enabled() -> bool {
    if let Ok(out) = Command::new("schtasks")
        .args(["/Query", "/TN", "VortexCoreHub"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        && out.status.success()
    {
        return true;
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_READ) {
        return k.get_value::<String, _>("VortexCoreHub").is_ok();
    }
    false
}

pub fn set_vortex_autostart(enable: bool) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_WRITE) {
        let _ = k.delete_value("VortexCoreHub");
    }
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            // tarea programada con privilegios maximos para que windows no bloquee el manifiesto requireAdministrator
            let tr = format!("\"{}\" --minimized", exe.display());
            if let Ok(st) = Command::new("schtasks")
                .args(["/Create", "/TN", "VortexCoreHub", "/TR", &tr, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                && st.success()
            {
                return true;
            }
            if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_WRITE) {
                return k.set_value("VortexCoreHub", &tr).is_ok();
            }
        }
        false
    } else {
        let _ = Command::new("schtasks")
            .args(["/Delete", "/TN", "VortexCoreHub", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        true
    }
}

pub fn apo_config_path() -> &'static Path {
    Path::new(r"C:\Program Files\EqualizerAPO\config\config.txt")
}

pub fn is_apo_installed() -> bool {
    apo_config_path().exists()
}

pub fn eq_preset_gains(preset: &str) -> [f32; 10] {
    match preset {
        "FPS (Pasos)" | "fps" => [-2.0, -1.5, 0.0, 1.5, 3.0, 4.5, 5.5, 4.0, 2.5, 1.0],
        "Bass Boost" | "bass" => [7.5, 6.0, 3.5, 1.0, 0.0, 0.0, 0.5, 1.5, 2.0, 2.0],
        "Música Hi-Fi" | "music" => [4.0, 3.0, 1.5, 0.0, -0.5, 0.5, 1.5, 2.5, 3.5, 4.0],
        "Cine" | "movie" => [3.5, 2.5, 0.0, 2.0, 3.5, 4.0, 2.5, 1.0, 2.0, 3.0],
        _ => [0.0; 10],
    }
}

pub fn write_apo_eq(gains: &[f32; 10], preamp_db: f32, bypass: bool) -> Result<(), String> {
    let p = apo_config_path();
    if !p.exists() {
        return Err("Equalizer APO no está instalado en C:\\Program Files\\EqualizerAPO".into());
    }
    let content = if bypass {
        String::from("# vortexcore hub - modo bypass\nPreamp: 0.0 dB\n")
    } else {
        const FREQS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
        let pairs: Vec<String> = FREQS
            .iter()
            .zip(gains.iter())
            .map(|(f, g)| format!("{f} {g:.1}"))
            .collect();
        format!(
            "# generado por vortexcore hub rust\nPreamp: {preamp_db:.1} dB\nGraphicEQ: {}\n",
            pairs.join("; ")
        )
    };
    fs::write(p, content).map_err(|e| format!("Error escribiendo config.txt: {e}"))
}

// envia tecla multimedia nativa por user32::keybd_event sin abrir procesos externos
pub fn send_media_action(action: &str) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    };
    let vk: u8 = match action {
        "prev" => 0xB1,
        "next" => 0xB0,
        "play" => 0xB3,
        "voldown" => 0xAE,
        "volup" => 0xAF,
        "mute" => 0xAD,
        _ => return,
    };
    unsafe {
        keybd_event(vk, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
}

pub fn open_windows_sound_settings() {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:sound"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn clean_audio_device_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return String::from("Dispositivo de audio");
    }
    for (old, new) in [
        ("(HD Audio Driver for Display Audio)", "(Monitor HDMI/DP)"),
        ("(NVIDIA High Definition Audio)", "(Audio Monitor)"),
        ("(AMD High Definition Audio Device)", "(Audio Monitor)"),
        ("(Intel(R) Display Audio)", "(Audio Monitor)"),
        ("(Realtek(R) Audio)", "(Integrado)"),
        ("(Realtek High Definition Audio)", "(Integrado)"),
    ] {
        let low = s.to_lowercase();
        let pat = old.to_lowercase();
        if let Some(idx) = low.find(&pat) {
            let prefix = s[..idx].trim();
            s = format!("{prefix} {new}").trim().to_string();
        }
    }
    s
}

fn resolve_endpoint_friendly_name(full_id: &str) -> String {
    if let Some(guid_part) = full_id.rsplit('.').next() {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let sub = format!(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{guid_part}\Properties"
        );
        if let Ok(props) = hklm.open_subkey_with_flags(&sub, KEY_READ) {
            let friendly: String = props
                .get_value("{a45c254e-df1c-4efd-8020-67d146a850e0},14")
                .unwrap_or_default();
            if !friendly.trim().is_empty() {
                return clean_audio_device_name(&friendly);
            }
            let ep_name: String = props
                .get_value("{a45c254e-df1c-4efd-8020-67d146a850e0},2")
                .unwrap_or_default();
            let iface_name: String = props
                .get_value("{b3f8fa53-0004-438e-9003-51a46e139bfc},6")
                .unwrap_or_default();
            if !ep_name.is_empty() && !iface_name.is_empty() {
                return clean_audio_device_name(&format!("{ep_name} ({iface_name})"));
            } else if !iface_name.is_empty() {
                return clean_audio_device_name(&iface_name);
            } else if !ep_name.is_empty() {
                return clean_audio_device_name(&ep_name);
            }
        }
    }
    String::from("Altavoces / Auriculares")
}

// obtiene el nombre real del dispositivo de audio predeterminado (ej. Razer Barracuda X 2.4 o Altavoces Integrado)
pub fn get_default_audio_output_name() -> String {
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let id_opt: Option<String> = (|| -> windows::core::Result<String> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let pw = device.GetId()?;
            let s = pw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pw.0 as *const _));
            Ok(s)
        })()
        .ok();
        CoUninitialize();

        if let Some(full_id) = id_opt {
            return resolve_endpoint_friendly_name(&full_id);
        }
    }
    String::from("Altavoces / Auriculares")
}

unsafe fn collect_device_sessions(
    device: &windows::Win32::Media::Audio::IMMDevice,
    sys: &System,
) -> Vec<AudioAppSession> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume,
    };
    use windows::Win32::System::Com::CLSCTX_ALL;

    unsafe {
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return Vec::new();
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return Vec::new();
        };
        let count = list.GetCount().unwrap_or(0);
        let mut by_pid: BTreeMap<u32, AudioAppSession> = BTreeMap::new();
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            // descartar sesiones expiradas (AudioSessionStateExpired == 2)
            if let Ok(state) = ctrl.GetState()
                && state.0 == 2
            {
                continue;
            }
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
            let Ok(pid) = ctrl2.GetProcessId() else { continue };
            if pid == 0 {
                continue;
            }
            let Some(proc_info) = sys.processes().get(&sysinfo::Pid::from_u32(pid)) else {
                continue;
            };
            let raw_name = proc_info.name().to_string_lossy().to_string();
            let clean = raw_name
                .strip_suffix(".exe")
                .or_else(|| raw_name.strip_suffix(".EXE"))
                .unwrap_or(&raw_name);
            let mut pretty = clean.to_string();
            if let Some(first) = pretty.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            let exe_path = proc_info
                .exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
            let v = (vol.GetMasterVolume().unwrap_or(1.0) * 100.0).round() as i32;
            let m = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);

            by_pid.entry(pid).or_insert(AudioAppSession {
                pid,
                name: pretty,
                exe_path,
                volume_pct: v,
                muted: m,
            });
        }
        by_pid.into_values().collect()
    }
}

// enumera todas las salidas de audio activas en windows con su volumen individual, apps y marca predeterminada
pub fn list_audio_output_devices(sys: &System) -> Vec<AudioOutputDevice> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eConsole, eMultimedia, eRender, DEVICE_STATE, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    const ACTIVE_MASK: DEVICE_STATE = DEVICE_STATE(1);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| -> windows::core::Result<Vec<AudioOutputDevice>> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let default_id = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia))
                .ok()
                .and_then(|d| {
                    let pw = d.GetId().ok()?;
                    let s = pw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    Some(s)
                })
                .unwrap_or_default();

            let col = enumerator.EnumAudioEndpoints(eRender, ACTIVE_MASK)?;
            let count = col.GetCount().unwrap_or(0);
            let mut out = Vec::with_capacity(count as usize);

            for i in 0..count {
                let Ok(dev) = col.Item(i) else { continue };
                let Ok(pw) = dev.GetId() else { continue };
                let did = pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw.0 as *const _));
                if did.is_empty() {
                    continue;
                }

                let name = resolve_endpoint_friendly_name(&did);
                let is_default = !default_id.is_empty() && did.eq_ignore_ascii_case(&default_id);

                let (volume_pct, muted) = dev
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .ok()
                    .and_then(|ep| {
                        let v = ep.GetMasterVolumeLevelScalar().ok()?;
                        let m = ep.GetMute().ok()?.as_bool();
                        Some(((v * 100.0).round() as i32, m))
                    })
                    .unwrap_or((100, false));

                let apps = collect_device_sessions(&dev, sys);
                out.push(AudioOutputDevice {
                    id: did,
                    name,
                    is_default,
                    volume_pct,
                    muted,
                    apps,
                });
            }

            out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(out)
        })();
        CoUninitialize();
        res.unwrap_or_default()
    }
}

// cambia la salida de audio predeterminada de windows (consola, multimedia y comunicaciones) via IPolicyConfig COM
pub fn set_default_audio_output_com(device_id: &str) -> bool {
    use windows::core::GUID;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    if device_id.trim().is_empty() {
        return false;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoCreateInstance(
            rclsid: *const GUID,
            punkouter: *mut core::ffi::c_void,
            dwclscontext: u32,
            riid: *const GUID,
            ppv: *mut *mut core::ffi::c_void,
        ) -> i32;
    }

    // CLSID_PolicyConfigClient = {870af99c-171d-4f9e-af0d-e63df40c2bc9}
    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    // IID_IPolicyConfig (Win10/Win11) = {f8679f50-850a-41cf-9c72-430f290290c8}
    const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    // IID_IPolicyConfigVista (fallback) = {568b9108-44bf-40b4-9006-86afe5b5a620}
    const IID_IPOLICY_CONFIG_VISTA: GUID = GUID::from_u128(0x568b9108_44bf_40b4_9006_86afe5b5a620);

    let wide_id: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut obj: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut hr = CoCreateInstance(
            &CLSID_POLICY_CONFIG,
            std::ptr::null_mut(),
            CLSCTX_ALL.0,
            &IID_IPOLICY_CONFIG,
            &mut obj,
        );
        if hr < 0 || obj.is_null() {
            hr = CoCreateInstance(
                &CLSID_POLICY_CONFIG,
                std::ptr::null_mut(),
                CLSCTX_ALL.0,
                &IID_IPOLICY_CONFIG_VISTA,
                &mut obj,
            );
        }

        let mut ok = false;
        if hr >= 0 && !obj.is_null() {
            let vtbl = *(obj as *const *const usize);
            // slot 2 = IUnknown::Release, slot 13 = IPolicyConfig::SetDefaultEndpoint(this, LPCWSTR, ERole)
            let release_fn: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));
            let set_default_fn: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                *const u16,
                i32,
            ) -> i32 = std::mem::transmute(*vtbl.add(13));

            ok = true;
            for role in [0i32, 1, 2] {
                if set_default_fn(obj, wide_id.as_ptr(), role) < 0 {
                    ok = false;
                }
            }
            let _ = release_fn(obj);
        }
        CoUninitialize();
        ok
    }
}

// ajusta el volumen o silencio de una salida de audio especifica por su endpoint id
pub fn set_device_volume_com(device_id: &str, pct: i32, mute: Option<bool>) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    if device_id.trim().is_empty() {
        return set_master_volume_com(pct, mute);
    }
    let scalar = (pct.clamp(0, 100) as f32) / 100.0;
    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| -> windows::core::Result<()> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDevice(PCWSTR(wide.as_ptr()))?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())?;
            if let Some(m) = mute {
                ep.SetMute(m, std::ptr::null())?;
            }
            Ok(())
        })();
        CoUninitialize();
        res.is_ok()
    }
}

pub fn get_master_volume_com() -> Option<(i32, bool)> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<(i32, bool)> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let vol = ep.GetMasterVolumeLevelScalar()?;
            let muted = ep.GetMute()?.as_bool();
            Ok(((vol * 100.0).round() as i32, muted))
        })();
        CoUninitialize();
        res.ok()
    }
}

pub fn set_master_volume_com(pct: i32, mute: Option<bool>) -> bool {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };

    let scalar = (pct.clamp(0, 100) as f32) / 100.0;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<()> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())?;
            if let Some(m) = mute {
                ep.SetMute(m, std::ptr::null())?;
            }
            Ok(())
        })();
        CoUninitialize();
        res.is_ok()
    }
}

pub fn list_audio_app_sessions(sys: &System) -> Vec<AudioAppSession> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| -> windows::core::Result<Vec<AudioAppSession>> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let list = mgr.GetSessionEnumerator()?;
            let count = list.GetCount()?;

            let mut by_pid: BTreeMap<u32, AudioAppSession> = BTreeMap::new();
            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = ctrl2.GetProcessId() else { continue };
                if pid == 0 {
                    continue;
                }
                let Some(proc_info) = sys.processes().get(&sysinfo::Pid::from_u32(pid)) else {
                    continue;
                };
                let raw_name = proc_info.name().to_string_lossy().to_string();
                let clean = raw_name
                    .strip_suffix(".exe")
                    .or_else(|| raw_name.strip_suffix(".EXE"))
                    .unwrap_or(&raw_name);
                let mut pretty = clean.to_string();
                if let Some(first) = pretty.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                let exe_path = proc_info
                    .exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();

                let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
                let v = (vol.GetMasterVolume().unwrap_or(1.0) * 100.0).round() as i32;
                let m = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                by_pid.entry(pid).or_insert(AudioAppSession {
                    pid,
                    name: pretty,
                    exe_path,
                    volume_pct: v,
                    muted: m,
                });
            }
            Ok(by_pid.into_values().collect())
        })();
        CoUninitialize();
        res.unwrap_or_default()
    }
}

pub fn set_audio_app_volume(target_pid: u32, pct: i32, mute: Option<bool>) -> bool {
    set_device_app_volume(None, target_pid, pct, mute)
}

pub fn set_device_app_volume(
    device_id: Option<&str>,
    target_pid: u32,
    pct: i32,
    mute: Option<bool>,
) -> bool {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, DEVICE_STATE, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    let scalar = (pct.clamp(0, 100) as f32) / 100.0;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| -> windows::core::Result<bool> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;

            let mut devices = Vec::new();
            if let Some(did) = device_id
                && !did.trim().is_empty()
            {
                let wide: Vec<u16> = did.encode_utf16().chain(std::iter::once(0)).collect();
                if let Ok(d) = enumerator.GetDevice(PCWSTR(wide.as_ptr())) {
                    devices.push(d);
                }
            }
            if devices.is_empty() {
                if let Ok(col) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE(1)) {
                    for i in 0..col.GetCount().unwrap_or(0) {
                        if let Ok(d) = col.Item(i) {
                            devices.push(d);
                        }
                    }
                } else if let Ok(d) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    devices.push(d);
                }
            }

            let mut hit = false;
            for device in devices {
                let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    continue;
                };
                let Ok(list) = mgr.GetSessionEnumerator() else {
                    continue;
                };
                let count = list.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctrl) = list.GetSession(i) else { continue };
                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                    let Ok(pid) = ctrl2.GetProcessId() else { continue };
                    if pid != target_pid {
                        continue;
                    }
                    if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                        let _ = vol.SetMasterVolume(scalar, std::ptr::null());
                        if let Some(m) = mute {
                            let _ = vol.SetMute(m, std::ptr::null());
                        }
                        hit = true;
                    }
                }
            }
            Ok(hit)
        })();
        CoUninitialize();
        res.unwrap_or(false)
    }
}

pub fn detect_steam_and_active_game(sys: &System) -> (bool, Option<String>) {
    let mut steam = false;
    let mut fg_pid = 0u32;
    unsafe {
        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            GetWindowThreadProcessId(hwnd, &mut fg_pid);
        }
    }

    let mut active_game = None;
    for (pid, proc_info) in sys.processes() {
        let nm = proc_info.name().to_string_lossy().to_lowercase();
        if nm == "steam.exe" {
            steam = true;
        }
        if pid.as_u32() == fg_pid && KNOWN_GAMES.contains(&nm.as_str()) {
            active_game = Some(proc_info.name().to_string_lossy().to_string());
        }
    }
    if active_game.is_none() {
        for (_, proc_info) in sys.processes() {
            let nm = proc_info.name().to_string_lossy().to_lowercase();
            if KNOWN_GAMES.contains(&nm.as_str()) {
                active_game = Some(proc_info.name().to_string_lossy().to_string());
                break;
            }
        }
    }
    (steam, active_game)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_audio_names_and_live_enumerate_outputs() {
        assert_eq!(
            clean_audio_device_name("Altavoces (Realtek(R) Audio)"),
            "Altavoces (Integrado)"
        );
        let sys = System::new_all();
        let devs = list_audio_output_devices(&sys);
        println!("LIVE_AUDIO_OUTPUTS_COUNT={}", devs.len());
        for d in &devs {
            println!(
                "  -> [{}] {} (vol={}% muted={} apps={})",
                if d.is_default { "ACTIVO" } else { "      " },
                d.name,
                d.volume_pct,
                d.muted,
                d.apps.len()
            );
        }
        if std::env::var_os("CI").is_none()
            && let Some(def) = devs.iter().find(|d| d.is_default)
        {
            assert!(
                set_default_audio_output_com(&def.id),
                "IPolicyConfig::SetDefaultEndpoint fallo en Windows 11"
            );
        }
    }
}
