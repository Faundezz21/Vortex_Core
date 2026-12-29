// puente completo dualsense ps5 en rust (bluetooth 0x31 + cable usb 0x01 + emulacion vigem ds4/xbox360 + bateria y test en vivo)
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};

use crate::backend::hardware::CREATE_NO_WINDOW;

const EMBEDDED_VIGEM_DLL: &[u8] = include_bytes!("../../../tools/ViGEmClient.dll");
const VIGEM_SUCCESS: u32 = 0x2000_0000;
const HID_GUID_BYTES: [u8; 16] = [
    0xb2, 0x55, 0x1e, 0x4d, 0x6f, 0xf1, 0xcf, 0x11, 0x88, 0xcb, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30,
];
const VIGEM_BUS_GUID_BYTES: [u8; 16] = [
    0x22, 0x2b, 0xe4, 0x96, 0xe9, 0xf5, 0xf8, 0x42, 0xb0, 0x43, 0xed, 0x0f, 0x93, 0x2f, 0x01, 0x4f,
];

static BT_SEQ: AtomicU8 = AtomicU8::new(0);

#[derive(Debug, Clone)]
pub struct DualSenseConfig {
    pub mode: String, // "ds4" (PlayStation), "xbox" (XInput Xbox 360), "native" (Directo sin puente)
    pub rgb: [u8; 3],
    pub color_name: String,
    pub brightness: i32,
    pub player_leds: String,  // "center", "three", "all", "off"
    pub trigger_mode: String, // "auto", "off", "continuous", "weapon", "bow", "machine", "hard"
    pub trigger_force: i32,
    pub deadzone: i32,
    pub curve: String, // "linear", "precision", "fast"
    pub hair_triggers: bool,
    pub invert_y: bool,
    pub rumble_intensity: i32,
    pub idle_timeout_min: i32, // 0, 5, 15, 30
    pub power_save: bool,
    pub yield_to_steam: bool,
}

impl Default for DualSenseConfig {
    fn default() -> Self {
        Self {
            mode: String::from("ds4"),
            rgb: [147, 83, 255],
            color_name: String::from("Morado"),
            brightness: 100,
            player_leds: String::from("all"),
            trigger_mode: String::from("auto"),
            trigger_force: 80,
            deadzone: 5,
            curve: String::from("linear"),
            hair_triggers: false,
            invert_y: false,
            rumble_intensity: 85,
            idle_timeout_min: 15,
            power_save: true,
            yield_to_steam: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DualSenseLiveInput {
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub l2: f32,
    pub r2: f32,
    pub cross: bool,
    pub circle: bool,
    pub square: bool,
    pub triangle: bool,
    pub l1: bool,
    pub r1: bool,
    pub l3: bool,
    pub r3: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub share: bool,
    pub options: bool,
    pub ps: bool,
    pub touchpad: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GamepadStatus {
    pub dualsense_connected: bool,
    pub connection_type: String, // "Bluetooth", "USB", "Desconectado"
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub vigem_installed: bool,
    pub bridge_active: bool,
    pub emulated_as: String, // "DualShock 4 (PS)", "Xbox 360 (XInput)", "Cedido a Steam", "Nativo"
    pub steam_running: bool,
    pub active_game: Option<String>,
    pub auto_trigger_label: String,
    pub live: DualSenseLiveInput,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct XusbReport {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Ds4Report {
    thumb_lx: u8,
    thumb_ly: u8,
    thumb_rx: u8,
    thumb_ry: u8,
    buttons: u16,
    special: u8,
    trigger_l: u8,
    trigger_r: u8,
}

#[repr(C)]
struct HidpCaps {
    usage: u16,
    usage_page: u16,
    input_len: u16,
    output_len: u16,
    feature_len: u16,
    reserved: [u16; 17],
    rest: [u16; 10],
}

fn ds_config_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("VortexCoreHub");
    let _ = fs::create_dir_all(&base);
    base.join("dualsense_rust.cfg")
}

pub fn load_ds_config() -> DualSenseConfig {
    let mut cfg = DualSenseConfig::default();
    let Ok(txt) = fs::read_to_string(ds_config_path()) else {
        return cfg;
    };
    for line in txt.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "mode" if matches!(v, "ds4" | "xbox" | "native") => cfg.mode = v.to_string(),
            "rgb" => {
                let nums: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if nums.len() == 3 {
                    cfg.rgb = [nums[0], nums[1], nums[2]];
                }
            }
            "color_name" if !v.is_empty() => cfg.color_name = v.to_string(),
            "brightness" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.brightness = n.clamp(0, 100);
                }
            }
            "player_leds" if matches!(v, "off" | "center" | "three" | "all") => {
                cfg.player_leds = v.to_string()
            }
            "trigger_mode"
                if matches!(
                    v,
                    "auto" | "off" | "continuous" | "weapon" | "bow" | "machine" | "hard"
                ) =>
            {
                cfg.trigger_mode = v.to_string()
            }
            "trigger_force" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.trigger_force = n.clamp(10, 100);
                }
            }
            "deadzone" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.deadzone = n.clamp(0, 25);
                }
            }
            "curve" if matches!(v, "linear" | "precision" | "fast") => cfg.curve = v.to_string(),
            "hair_triggers" => cfg.hair_triggers = v == "1" || v == "true",
            "invert_y" => cfg.invert_y = v == "1" || v == "true",
            "rumble_intensity" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.rumble_intensity = n.clamp(0, 100);
                }
            }
            "idle_timeout_min" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.idle_timeout_min = n.clamp(0, 60);
                }
            }
            "power_save" => cfg.power_save = v == "1" || v == "true",
            "yield_to_steam" => cfg.yield_to_steam = v == "1" || v == "true",
            _ => {}
        }
    }
    cfg
}

pub fn save_ds_config(cfg: &DualSenseConfig) {
    let body = format!(
        "mode={}\nrgb={},{},{}\ncolor_name={}\nbrightness={}\nplayer_leds={}\ntrigger_mode={}\ntrigger_force={}\ndeadzone={}\ncurve={}\nhair_triggers={}\ninvert_y={}\nrumble_intensity={}\nidle_timeout_min={}\npower_save={}\nyield_to_steam={}\n",
        cfg.mode,
        cfg.rgb[0],
        cfg.rgb[1],
        cfg.rgb[2],
        cfg.color_name,
        cfg.brightness,
        cfg.player_leds,
        cfg.trigger_mode,
        cfg.trigger_force,
        cfg.deadzone,
        cfg.curve,
        cfg.hair_triggers,
        cfg.invert_y,
        cfg.rumble_intensity,
        cfg.idle_timeout_min,
        cfg.power_save,
        cfg.yield_to_steam,
    );
    let _ = fs::write(ds_config_path(), body);
}

fn ensure_vigem_dll_path() -> Option<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("VortexCoreHub")
        .join("bin");
    let _ = fs::create_dir_all(&dir);
    let dll = dir.join("ViGEmClient.dll");
    let needs_write = match fs::metadata(&dll) {
        Ok(m) => m.len() != EMBEDDED_VIGEM_DLL.len() as u64,
        Err(_) => true,
    };
    if needs_write {
        let _ = fs::write(&dll, EMBEDDED_VIGEM_DLL);
    }
    if dll.exists() { Some(dll) } else { None }
}

// comprueba si el bus virtual vigembus esta activo en el kernel mediante cfgmgr32
pub fn is_vigembus_installed() -> bool {
    unsafe {
        let Ok(lib) = libloading::Library::new("cfgmgr32.dll") else {
            return false;
        };
        let Ok(get_sz) = lib.get::<unsafe extern "system" fn(*mut u32, *const u8, *const u16, u32) -> u32>(
            b"CM_Get_Device_Interface_List_SizeW\0",
        ) else {
            return false;
        };
        let mut sz: u32 = 0;
        let rc = get_sz(&mut sz, VIGEM_BUS_GUID_BYTES.as_ptr(), null(), 0);
        rc == 0 && sz > 2
    }
}

pub fn install_vigembus_driver() -> Result<(), String> {
    if is_vigembus_installed() {
        return Ok(());
    }
    let ps = r#"
$ErrorActionPreference = 'Stop'
$u = 'https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0/ViGEmBus_1.22.0_x64_x86_arm64.exe'
$p = Join-Path $env:TEMP 'ViGEmBusSetup.exe'
Invoke-WebRequest -Uri $u -OutFile $p -UseBasicParsing
$proc = Start-Process -FilePath $p -ArgumentList '/quiet','/norestart' -Wait -PassThru
Remove-Item $p -Force -ErrorAction SilentlyContinue
if ($proc.ExitCode -ne 0 -and $proc.ExitCode -ne 3010) { exit 1 }
"#;
    let status = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Error lanzando instalador ViGEmBus: {e}"))?;
    if status.success() && is_vigembus_installed() {
        Ok(())
    } else {
        Err("No se pudo completar la instalación automática de ViGEmBus.".into())
    }
}

// despierta el servicio bluetooth de windows y abre el panel de emparejamiento rapido
pub fn open_bluetooth_pairing_panel() {
    let _ = Command::new("sc.exe")
        .args(["start", "bthserv"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let _ = Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:bluetooth"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn open_hid_handle(path: &str, access: u32, flags: u32) -> Option<HANDLE> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateFileW(
            wide.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            None
        } else {
            Some(h)
        }
    }
}

fn query_hid_caps(h: HANDLE) -> Option<(u16, u16, usize, usize)> {
    unsafe {
        let lib = libloading::Library::new("hid.dll").ok()?;
        let get_pp = lib
            .get::<unsafe extern "system" fn(HANDLE, *mut usize) -> u8>(b"HidD_GetPreparsedData\0")
            .ok()?;
        let free_pp = lib
            .get::<unsafe extern "system" fn(usize) -> u8>(b"HidD_FreePreparsedData\0")
            .ok()?;
        let get_caps = lib
            .get::<unsafe extern "system" fn(usize, *mut HidpCaps) -> i32>(b"HidP_GetCaps\0")
            .ok()?;
        let mut pp: usize = 0;
        if get_pp(h, &mut pp) == 0 || pp == 0 {
            return None;
        }
        let mut caps: HidpCaps = std::mem::zeroed();
        let rc = get_caps(pp, &mut caps);
        let _ = free_pp(pp);
        if rc == 0x0011_0000 {
            Some((
                caps.usage_page,
                caps.usage,
                caps.input_len as usize,
                caps.output_len as usize,
            ))
        } else {
            None
        }
    }
}

// enumera en vivo todas las interfaces hid activas de dualsense (bluetooth primero, luego cable usb)
pub fn find_live_dualsense_devices() -> Vec<(String, bool, usize)> {
    let mut bt_list = Vec::new();
    let mut usb_list = Vec::new();
    unsafe {
        let Ok(lib) = libloading::Library::new("cfgmgr32.dll") else {
            return Vec::new();
        };
        let Ok(get_sz) = lib.get::<unsafe extern "system" fn(*mut u32, *const u8, *const u16, u32) -> u32>(
            b"CM_Get_Device_Interface_List_SizeW\0",
        ) else {
            return Vec::new();
        };
        let Ok(get_list) = lib.get::<unsafe extern "system" fn(*const u8, *const u16, *mut u16, u32, u32) -> u32>(
            b"CM_Get_Device_Interface_ListW\0",
        ) else {
            return Vec::new();
        };

        let mut sz: u32 = 0;
        if get_sz(&mut sz, HID_GUID_BYTES.as_ptr(), null(), 0) != 0 || sz == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u16; sz as usize];
        if get_list(HID_GUID_BYTES.as_ptr(), null(), buf.as_mut_ptr(), sz, 0) != 0 {
            return Vec::new();
        }

        for slice in buf.split(|&c| c == 0) {
            if slice.is_empty() {
                continue;
            }
            let path = String::from_utf16_lossy(slice);
            let low = path.to_lowercase();
            if !low.contains("054c") || !(low.contains("0ce6") || low.contains("0df2")) {
                continue;
            }
            let Some(h) = open_hid_handle(&path, GENERIC_READ, 0) else {
                continue;
            };
            let caps = query_hid_caps(h);
            let _ = CloseHandle(h);
            let Some((up, u, _in_len, out_len)) = caps else {
                continue;
            };
            // filtrar exclusivamente la coleccion gamepad (usage_page 0x01, usage 0x05)
            if up != 0x01 || u != 0x05 {
                continue;
            }
            let is_bt = low.contains("{00001124") || low.contains("bth");
            if is_bt {
                bt_list.push((path, true, out_len));
            } else {
                usb_list.push((path, false, out_len));
            }
        }
    }
    bt_list.extend(usb_list);
    bt_list
}

// pide feature report 0x05 (calibracion) para que el dualsense por bluetooth pase a modo completo 0x31
pub fn unlock_bluetooth_full_mode(path: &str) -> bool {
    let Some(h) = open_hid_handle(path, GENERIC_READ | GENERIC_WRITE, 0)
        .or_else(|| open_hid_handle(path, GENERIC_READ, 0))
    else {
        return false;
    };
    let ok = unsafe {
        if let Ok(lib) = libloading::Library::new("hid.dll")
            && let Ok(get_feat) =
                lib.get::<unsafe extern "system" fn(HANDLE, *mut u8, u32) -> u8>(b"HidD_GetFeature\0")
        {
            let mut buf = [0u8; 64];
            buf[0] = 0x05;
            get_feat(h, buf.as_mut_ptr(), 64) != 0
        } else {
            false
        }
    };
    unsafe {
        let _ = CloseHandle(h);
    }
    ok
}

pub fn resolve_auto_triggers(active_game: Option<&str>) -> (&'static str, &'static str, String) {
    let Some(exe) = active_game else {
        return ("off", "off", "Auto · Libre en escritorio".into());
    };
    let low = exe.to_lowercase();
    let clean = low.trim_end_matches(".exe");
    if ["rocketleague", "trackmania", "kart"].iter().any(|k| low.contains(k)) {
        return ("off", "off", format!("Auto · Competitivo libre ({clean})"));
    }
    if [
        "valorant", "cs2", "r5apex", "apex", "fortnite", "cod", "overwatch", "helldivers",
        "cyberpunk", "pubg", "rainbowsix",
    ]
    .iter()
    .any(|k| low.contains(k))
    {
        return ("bow", "weapon", format!("Auto · Shooter ({clean})"));
    }
    if ["forza", "f1_", "assettocorsa", "nfs", "gta5", "gtav", "beamng", "dirt"]
        .iter()
        .any(|k| low.contains(k))
    {
        return ("continuous", "continuous", format!("Auto · Conducción ({clean})"));
    }
    ("bow", "weapon", format!("Auto · Acción ({clean})"))
}

pub fn encode_adaptive_trigger(mode: &str, force_pct: i32) -> [u8; 11] {
    let f = ((255.0 * (force_pct.clamp(10, 100) as f32) / 100.0).round() as i32).clamp(25, 255) as u8;
    match mode {
        "continuous" => {
            let sf = ((175.0 * (force_pct.clamp(10, 100) as f32) / 100.0).round() as i32)
                .clamp(20, 175) as u8;
            [0x01, 0x18, sf, 0, 0, 0, 0, 0, 0, 0, 0]
        }
        "weapon" => [0x02, 0x15, 0x68, f, 0, 0, 0, 0, 0, 0, 0],
        "bow" => [0x02, 0x10, 0xC0, f, 0, 0, 0, 0, 0, 0, 0],
        "machine" => {
            let amp = ((63.0 * (force_pct.clamp(10, 100) as f32) / 100.0).round() as i32)
                .clamp(16, 63) as u8;
            [0x06, 26, amp, 0x10, 0, 0, 0, 0, 0, 0, 0]
        }
        "hard" => [0x01, 0x04, 255, 0, 0, 0, 0, 0, 0, 0, 0],
        _ => [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    }
}

fn build_output_packet(
    is_bt: bool,
    report_len: usize,
    cfg: &DualSenseConfig,
    active_game: Option<&str>,
    light_out: bool,
    motor_left: u8,
    motor_right: u8,
) -> Vec<u8> {
    let scale = (cfg.brightness.clamp(0, 100) as f32) / 100.0;
    let r = ((cfg.rgb[0] as f32) * scale).round() as u8;
    let g = ((cfg.rgb[1] as f32) * scale).round() as u8;
    let b = ((cfg.rgb[2] as f32) * scale).round() as u8;
    let pmask: u8 = match cfg.player_leds.as_str() {
        "off" => 0x00,
        "center" => 0x04,
        "three" => 0x0E,
        _ => 0x1F,
    };

    let (l2_m, r2_m) = if cfg.trigger_mode == "auto" {
        let (a_l2, a_r2, _) = resolve_auto_triggers(active_game);
        (a_l2, a_r2)
    } else {
        (cfg.trigger_mode.as_str(), cfg.trigger_mode.as_str())
    };
    let l2_eff = encode_adaptive_trigger(l2_m, cfg.trigger_force);
    let r2_eff = encode_adaptive_trigger(r2_m, cfg.trigger_force);
    let rumble = motor_left > 0 || motor_right > 0;

    let fill_common = |buf: &mut [u8], base: usize| {
        let mut flag0 = 0u8;
        if rumble {
            flag0 |= 0x03;
            buf[base + 2] = motor_right;
            buf[base + 3] = motor_left;
        }
        if !light_out {
            flag0 |= 0x04 | 0x08;
            buf[base + 10..base + 21].copy_from_slice(&r2_eff);
            buf[base + 21..base + 32].copy_from_slice(&l2_eff);
        }
        buf[base] = flag0;

        if light_out {
            buf[base + 1] = 0x00;
            buf[base + 38] = 0x02;
            buf[base + 41] = 0x02;
        } else {
            buf[base + 1] = 0x01 | 0x04 | 0x10;
            buf[base + 38] = 0x01;
            buf[base + 41] = 0x00;
            buf[base + 42] = 0x00;
            buf[base + 43] = pmask;
            buf[base + 44] = r;
            buf[base + 45] = g;
            buf[base + 46] = b;
        }
    };

    if is_bt {
        let sz = report_len.max(78);
        let mut buf = vec![0u8; sz];
        let seq = BT_SEQ.fetch_add(1, Ordering::Relaxed) & 0x0F;
        buf[0] = 0x31;
        buf[1] = seq << 4;
        buf[2] = 0x10;
        fill_common(&mut buf, 3);
        let mut hasher = crc32fast::Hasher::new();
        hasher.update(&[0xA2]);
        hasher.update(&buf[..74]);
        buf[74..78].copy_from_slice(&hasher.finalize().to_le_bytes());
        buf
    } else {
        let sz = report_len.max(48);
        let mut buf = vec![0u8; sz];
        buf[0] = 0x02;
        fill_common(&mut buf, 1);
        buf
    }
}

fn write_hid_output(
    path: &str,
    is_bt: bool,
    caps_out_len: usize,
    cfg: &DualSenseConfig,
    active_game: Option<&str>,
    light_out: bool,
    ml: u8,
    mr: u8,
) -> bool {
    let Some(h) = open_hid_handle(path, GENERIC_READ | GENERIC_WRITE, 0)
        .or_else(|| open_hid_handle(path, GENERIC_WRITE, 0))
    else {
        return false;
    };

    let mut sizes = Vec::new();
    if is_bt {
        if caps_out_len >= 78 {
            sizes.push(caps_out_len);
        }
        for s in [78usize, 547, 634] {
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
    } else {
        if caps_out_len >= 48 {
            sizes.push(caps_out_len);
        }
        for s in [48usize, 64] {
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
    }

    let mut ok = false;
    unsafe {
        for sz in sizes {
            let pkt = build_output_packet(is_bt, sz, cfg, active_game, light_out, ml, mr);
            let mut written: u32 = 0;
            if WriteFile(h, pkt.as_ptr(), pkt.len() as u32, &mut written, null_mut()) != 0 {
                ok = true;
                break;
            }
        }
        if !ok
            && let Ok(lib) = libloading::Library::new("hid.dll")
            && let Ok(set_out) = lib.get::<unsafe extern "system" fn(HANDLE, *const u8, u32) -> u8>(
                b"HidD_SetOutputReport\0",
            )
        {
            let base_sz = if is_bt { 78 } else { 48 };
            let pkt = build_output_packet(is_bt, base_sz, cfg, active_game, light_out, ml, mr);
            ok = set_out(h, pkt.as_ptr(), pkt.len() as u32) != 0;
        }
        let _ = CloseHandle(h);
    }
    ok
}

pub fn send_dualsense_output_now(
    cfg: &DualSenseConfig,
    active_game: Option<&str>,
    rumble_ms: u64,
    force_handshake: bool,
) -> Result<(), String> {
    let devs = find_live_dualsense_devices();
    let Some((path, is_bt, out_len)) = devs.first() else {
        return Err("No se detectó ningún mando DualSense conectado por USB ni Bluetooth.".into());
    };
    if *is_bt && force_handshake {
        let _ = unlock_bluetooth_full_mode(path);
        thread::sleep(Duration::from_millis(35));
    }
    if force_handshake {
        let _ = write_hid_output(path, *is_bt, *out_len, cfg, active_game, true, 0, 0);
        thread::sleep(Duration::from_millis(45));
    }
    if rumble_ms > 0 {
        let scale = (cfg.rumble_intensity.clamp(15, 100) as f32) / 100.0;
        let ml = (210.0 * scale).round() as u8;
        let mr = (165.0 * scale).round() as u8;
        let sent = write_hid_output(path, *is_bt, *out_len, cfg, active_game, false, ml, mr);
        thread::sleep(Duration::from_millis(rumble_ms.min(900)));
        let _ = write_hid_output(path, *is_bt, *out_len, cfg, active_game, false, 0, 0);
        if sent {
            Ok(())
        } else {
            Err("El mando está conectado pero rechazó el paquete HID de vibración.".into())
        }
    } else if write_hid_output(path, *is_bt, *out_len, cfg, active_game, false, 0, 0) {
        Ok(())
    } else {
        Err("No se pudo aplicar la configuración HID al DualSense.".into())
    }
}

fn apply_deadzone_u8(val: u8, dz_pct: i32, curve: &str, invert: bool) -> u8 {
    let v = if invert { 255i32 - val as i32 } else { val as i32 };
    let dx = v - 128;
    let thr = ((127.0 * (dz_pct.clamp(0, 30) as f32)) / 100.0).round() as i32;
    if dx.abs() <= thr {
        return 128;
    }
    if curve == "linear" {
        return v.clamp(0, 255) as u8;
    }
    let mut norm = ((dx.abs() - thr) as f32 / (127 - thr).max(1) as f32).clamp(0.0, 1.0);
    if curve == "precision" {
        norm = norm.powf(1.65);
    } else if curve == "fast" {
        norm = norm.powf(0.65);
    }
    let sign = if dx > 0 { 1.0 } else { -1.0 };
    (128.0 + sign * norm * 127.0).round().clamp(0.0, 255.0) as u8
}

fn apply_deadzone_i16(raw: i32, dz_pct: i32, curve: &str, invert: bool) -> i16 {
    let v = if invert { -raw } else { raw };
    let thr = ((32767.0 * (dz_pct.clamp(0, 30) as f32)) / 100.0).round() as i32;
    if v.abs() <= thr {
        return 0;
    }
    if curve == "linear" {
        return v.clamp(-32768, 32767) as i16;
    }
    let mut norm = ((v.abs() - thr) as f32 / (32767 - thr).max(1) as f32).clamp(0.0, 1.0);
    if curve == "precision" {
        norm = norm.powf(1.65);
    } else if curve == "fast" {
        norm = norm.powf(0.65);
    }
    let sign = if v > 0 { 1.0 } else { -1.0 };
    (sign * norm * 32767.0).round().clamp(-32768.0, 32767.0) as i16
}

fn report_offset(data: &[u8]) -> Option<isize> {
    if data.is_empty() {
        return None;
    }
    if data[0] == 0x31 && data.len() >= 55 {
        Some(0)
    } else if data[0] == 0x01 && data.len() >= 64 {
        Some(-1)
    } else {
        None
    }
}

fn parse_input_packet(
    data: &[u8],
    is_bt: bool,
    cfg: &DualSenseConfig,
) -> Option<(DualSenseLiveInput, Option<(u8, bool)>, Ds4Report, XusbReport)> {
    let off = report_offset(data)?;
    let idx = |base: isize| (base + off) as usize;

    let lx_b = apply_deadzone_u8(data[idx(2)], cfg.deadzone, &cfg.curve, false);
    let ly_b = apply_deadzone_u8(data[idx(3)], cfg.deadzone, &cfg.curve, cfg.invert_y);
    let rx_b = apply_deadzone_u8(data[idx(4)], cfg.deadzone, &cfg.curve, false);
    let ry_b = apply_deadzone_u8(data[idx(5)], cfg.deadzone, &cfg.curve, cfg.invert_y);

    let trig_map = |t: u8| if cfg.hair_triggers && t > 28 { 255 } else { t };
    let l2_b = trig_map(data[idx(6)]);
    let r2_b = trig_map(data[idx(7)]);

    let b0 = data[idx(9)];
    let b1 = data[idx(10)];
    let b2 = data[idx(11)];
    let dpad = b0 & 0x0F;

    let live = DualSenseLiveInput {
        lx: (lx_b as f32 - 128.0) / 127.0,
        ly: (ly_b as f32 - 128.0) / 127.0,
        rx: (rx_b as f32 - 128.0) / 127.0,
        ry: (ry_b as f32 - 128.0) / 127.0,
        l2: l2_b as f32 / 255.0,
        r2: r2_b as f32 / 255.0,
        dpad_up: matches!(dpad, 0 | 1 | 7),
        dpad_right: matches!(dpad, 1 | 2 | 3),
        dpad_down: matches!(dpad, 3 | 4 | 5),
        dpad_left: matches!(dpad, 5 | 6 | 7),
        square: (b0 & 0x10) != 0,
        cross: (b0 & 0x20) != 0,
        circle: (b0 & 0x40) != 0,
        triangle: (b0 & 0x80) != 0,
        l1: (b1 & 0x01) != 0,
        r1: (b1 & 0x02) != 0,
        l3: (b1 & 0x40) != 0,
        r3: (b1 & 0x80) != 0,
        share: (b1 & 0x10) != 0,
        options: (b1 & 0x20) != 0,
        ps: (b2 & 0x01) != 0,
        touchpad: (b2 & 0x02) != 0,
    };

    // bateria: byte 54 en bluetooth 0x31, byte 53 en usb 0x01 (64 bytes)
    let bat = if data[0] == 0x31 && data.len() >= 55 {
        Some(data[54])
    } else if data[0] == 0x01 && !is_bt && data.len() >= 64 {
        Some(data[53])
    } else {
        None
    }
    .and_then(|st_byte| {
        let lvl = st_byte & 0x0F;
        let state = st_byte >> 4;
        if lvl <= 10 && state <= 2 {
            let pct = if state == 2 { 100 } else { (lvl * 10 + 5).min(100) };
            Some((pct, state == 1))
        } else {
            None
        }
    });

    let mut ds4_special = 0u8;
    if live.ps {
        ds4_special |= 0x01;
    }
    if live.touchpad {
        ds4_special |= 0x02;
    }
    let ds4 = Ds4Report {
        thumb_lx: lx_b,
        thumb_ly: ly_b,
        thumb_rx: rx_b,
        thumb_ry: ry_b,
        buttons: (b0 as u16) | ((b1 as u16) << 8),
        special: ds4_special,
        trigger_l: l2_b,
        trigger_r: r2_b,
    };

    let mut xb_btns: u16 = match dpad {
        0 => 0x0001,
        1 => 0x0001 | 0x0008,
        2 => 0x0008,
        3 => 0x0002 | 0x0008,
        4 => 0x0002,
        5 => 0x0002 | 0x0004,
        6 => 0x0004,
        7 => 0x0001 | 0x0004,
        _ => 0,
    };
    if live.square {
        xb_btns |= 0x4000;
    }
    if live.cross {
        xb_btns |= 0x1000;
    }
    if live.circle {
        xb_btns |= 0x2000;
    }
    if live.triangle {
        xb_btns |= 0x8000;
    }
    if live.l1 {
        xb_btns |= 0x0100;
    }
    if live.r1 {
        xb_btns |= 0x0200;
    }
    if live.share {
        xb_btns |= 0x0020;
    }
    if live.options {
        xb_btns |= 0x0010;
    }
    if live.l3 {
        xb_btns |= 0x0040;
    }
    if live.r3 {
        xb_btns |= 0x0080;
    }
    if live.ps {
        xb_btns |= 0x0400;
    }

    let xusb = XusbReport {
        buttons: xb_btns,
        left_trigger: l2_b,
        right_trigger: r2_b,
        thumb_lx: apply_deadzone_i16((data[idx(2)] as i32 - 128) * 256, cfg.deadzone, &cfg.curve, false),
        thumb_ly: apply_deadzone_i16((127 - data[idx(3)] as i32) * 256, cfg.deadzone, &cfg.curve, cfg.invert_y),
        thumb_rx: apply_deadzone_i16((data[idx(4)] as i32 - 128) * 256, cfg.deadzone, &cfg.curve, false),
        thumb_ry: apply_deadzone_i16((127 - data[idx(5)] as i32) * 256, cfg.deadzone, &cfg.curve, cfg.invert_y),
    };

    Some((live, bat, ds4, xusb))
}

struct VigemFns {
    _lib: libloading::Library,
    alloc: unsafe extern "C" fn() -> *mut core::ffi::c_void,
    free: unsafe extern "C" fn(*mut core::ffi::c_void),
    connect: unsafe extern "C" fn(*mut core::ffi::c_void) -> u32,
    disconnect: unsafe extern "C" fn(*mut core::ffi::c_void),
    x360_alloc: unsafe extern "C" fn() -> *mut core::ffi::c_void,
    ds4_alloc: unsafe extern "C" fn() -> *mut core::ffi::c_void,
    target_free: unsafe extern "C" fn(*mut core::ffi::c_void),
    target_add: unsafe extern "C" fn(*mut core::ffi::c_void, *mut core::ffi::c_void) -> u32,
    target_remove: unsafe extern "C" fn(*mut core::ffi::c_void, *mut core::ffi::c_void) -> u32,
    x360_update:
        unsafe extern "C" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, XusbReport) -> u32,
    ds4_update:
        unsafe extern "C" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, Ds4Report) -> u32,
}

impl VigemFns {
    fn load() -> Option<Self> {
        let dll = ensure_vigem_dll_path()?;
        unsafe {
            let lib = libloading::Library::new(dll).ok()?;
            let alloc = *lib.get(b"vigem_alloc\0").ok()?;
            let free = *lib.get(b"vigem_free\0").ok()?;
            let connect = *lib.get(b"vigem_connect\0").ok()?;
            let disconnect = *lib.get(b"vigem_disconnect\0").ok()?;
            let x360_alloc = *lib.get(b"vigem_target_x360_alloc\0").ok()?;
            let ds4_alloc = *lib.get(b"vigem_target_ds4_alloc\0").ok()?;
            let target_free = *lib.get(b"vigem_target_free\0").ok()?;
            let target_add = *lib.get(b"vigem_target_add\0").ok()?;
            let target_remove = *lib.get(b"vigem_target_remove\0").ok()?;
            let x360_update = *lib.get(b"vigem_target_x360_update\0").ok()?;
            let ds4_update = *lib.get(b"vigem_target_ds4_update\0").ok()?;
            Some(Self {
                _lib: lib,
                alloc,
                free,
                connect,
                disconnect,
                x360_alloc,
                ds4_alloc,
                target_free,
                target_add,
                target_remove,
                x360_update,
                ds4_update,
            })
        }
    }
}

pub struct DualSenseBridgeHandle {
    pub dirty_output: Arc<AtomicBool>,
    pub force_reconnect: Arc<AtomicBool>,
}

// lanza el hilo de 250 hz que mantiene vivo el mando dualsense por bluetooth y usb + puente vigem
pub fn spawn_dualsense_bridge(state: Arc<Mutex<crate::backend::EngineState>>) -> DualSenseBridgeHandle {
    let dirty_output = Arc::new(AtomicBool::new(true));
    let force_reconnect = Arc::new(AtomicBool::new(false));
    let dirty_bg = Arc::clone(&dirty_output);
    let reconn_bg = Arc::clone(&force_reconnect);

    thread::spawn(move || {
        let mut vigem = VigemFns::load();
        let mut last_applied_game: Option<String> = None;

        loop {
            if vigem.is_none() {
                vigem = VigemFns::load();
            }
            let vigem_bus = is_vigembus_installed();
            let devs = find_live_dualsense_devices();

            let Some((dev_path, is_bt, out_len)) = devs.first().cloned() else {
                if let Ok(mut g) = state.lock() {
                    g.gamepad.dualsense_connected = false;
                    g.gamepad.connection_type = "Desconectado".into();
                    g.gamepad.bridge_active = false;
                    g.gamepad.emulated_as = "En espera".into();
                    g.gamepad.battery_pct = None;
                    g.gamepad.battery_charging = false;
                    g.gamepad.live = DualSenseLiveInput::default();
                    g.gamepad.vigem_installed = vigem_bus;
                }
                thread::sleep(Duration::from_millis(450));
                continue;
            };

            // mando detectado por bluetooth o cable usb: desbloquear modo completo 0x31 y sincronizar leds
            if is_bt {
                let _ = unlock_bluetooth_full_mode(&dev_path);
                thread::sleep(Duration::from_millis(40));
            }
            let (init_cfg, init_game) = state
                .lock()
                .map(|g| (g.ds_cfg.clone(), g.gamepad.active_game.clone()))
                .unwrap_or_default();
            let _ = write_hid_output(
                &dev_path,
                is_bt,
                out_len,
                &init_cfg,
                init_game.as_deref(),
                true,
                0,
                0,
            );
            thread::sleep(Duration::from_millis(45));
            let _ = write_hid_output(
                &dev_path,
                is_bt,
                out_len,
                &init_cfg,
                init_game.as_deref(),
                false,
                0,
                0,
            );
            dirty_bg.store(false, Ordering::Relaxed);
            reconn_bg.store(false, Ordering::Relaxed);

            let Some(h_read) = open_hid_handle(&dev_path, GENERIC_READ, FILE_FLAG_OVERLAPPED) else {
                thread::sleep(Duration::from_millis(350));
                continue;
            };

            // determinar modo de puente virtual actual
            let (session_mode, steam_open, yield_steam) = state
                .lock()
                .map(|g| {
                    (
                        g.ds_cfg.mode.clone(),
                        g.gamepad.steam_running,
                        g.ds_cfg.yield_to_steam,
                    )
                })
                .unwrap_or_else(|_| ("ds4".into(), false, true));

            let should_emulate = vigem_bus
                && vigem.is_some()
                && session_mode != "native"
                && !(yield_steam && steam_open);

            let mut client_ptr: *mut core::ffi::c_void = null_mut();
            let mut target_ptr: *mut core::ffi::c_void = null_mut();
            let mut bridge_live = false;

            if should_emulate && let Some(ref vf) = vigem {
                unsafe {
                    let c = (vf.alloc)();
                    if !c.is_null() && (vf.connect)(c) == VIGEM_SUCCESS {
                        client_ptr = c;
                        let t = if session_mode == "xbox" {
                            (vf.x360_alloc)()
                        } else {
                            (vf.ds4_alloc)()
                        };
                        if !t.is_null() && (vf.target_add)(c, t) == VIGEM_SUCCESS {
                            target_ptr = t;
                            bridge_live = true;
                        }
                    }
                }
            }

            let emu_label = if yield_steam && steam_open {
                "Steam Input activo (prioridad Steam)"
            } else if bridge_live && session_mode == "xbox" {
                "Xbox 360 Virtual (XInput)"
            } else if bridge_live {
                "DualShock 4 Virtual (PlayStation)"
            } else if !vigem_bus {
                "HID Nativo (falta ViGEmBus)"
            } else {
                "DualSense Nativo Directo"
            };

            if let Ok(mut g) = state.lock() {
                g.gamepad.dualsense_connected = true;
                g.gamepad.connection_type = if is_bt { "Bluetooth".into() } else { "USB".into() };
                g.gamepad.vigem_installed = vigem_bus;
                g.gamepad.bridge_active = bridge_live;
                g.gamepad.emulated_as = emu_label.into();
            }

            let ev = unsafe { CreateEventW(null(), 1, 0, null()) };
            let mut buf = [0u8; 128];
            let mut last_cfg_poll = Instant::now();
            let mut cur_cfg = init_cfg;
            let mut bt_upgraded = !is_bt;

            // bucle de baja latencia (lectura overlapped de sticks, gatillos, botones y bateria)
            while !reconn_bg.swap(false, Ordering::Relaxed) {
                if last_cfg_poll.elapsed() >= Duration::from_millis(180) {
                    last_cfg_poll = Instant::now();
                    let (next_cfg, cur_steam, cur_game) = state
                        .lock()
                        .map(|g| {
                            (
                                g.ds_cfg.clone(),
                                g.gamepad.steam_running,
                                g.gamepad.active_game.clone(),
                            )
                        })
                        .unwrap_or_else(|_| (cur_cfg.clone(), steam_open, None));

                    let next_emulate = is_vigembus_installed()
                        && vigem.is_some()
                        && next_cfg.mode != "native"
                        && !(next_cfg.yield_to_steam && cur_steam);

                    // si cambio el modo (PlayStation <-> Xbox) o Steam se abrio/cerro, recreamos sesion limpia
                    if next_cfg.mode != session_mode || next_emulate != bridge_live {
                        break;
                    }

                    if cur_game != last_applied_game {
                        last_applied_game = cur_game.clone();
                        if next_cfg.trigger_mode == "auto" {
                            dirty_bg.store(true, Ordering::Relaxed);
                        }
                    }

                    cur_cfg = next_cfg;
                    if dirty_bg.swap(false, Ordering::Relaxed) {
                        let _ = write_hid_output(
                            &dev_path,
                            is_bt,
                            out_len,
                            &cur_cfg,
                            cur_game.as_deref(),
                            false,
                            0,
                            0,
                        );
                    }
                }

                unsafe {
                    let mut ov: OVERLAPPED = std::mem::zeroed();
                    ov.hEvent = ev;
                    let mut got: u32 = 0;
                    let ok = ReadFile(h_read, buf.as_mut_ptr(), 128, null_mut(), &mut ov);
                    if ok == 0 && GetLastError() != ERROR_IO_PENDING {
                        break;
                    }
                    let w = WaitForSingleObject(ev, 160);
                    if w != WAIT_OBJECT_0 {
                        let _ = CancelIo(h_read);
                        let _ = GetOverlappedResult(h_read, &ov, &mut got, 1);
                        // comprobar si el mando sigue presente cuando no envia paquetes
                        if find_live_dualsense_devices().is_empty() {
                            break;
                        }
                        continue;
                    }
                    if GetOverlappedResult(h_read, &ov, &mut got, 0) == 0 || got == 0 {
                        continue;
                    }

                    let slice = &buf[..got as usize];
                    // si bluetooth aun envia reporte simple 0x01, forzar upgrade a 0x31
                    if is_bt && slice[0] == 0x01 && !bt_upgraded {
                        bt_upgraded = unlock_bluetooth_full_mode(&dev_path);
                        let _ = write_hid_output(&dev_path, true, out_len, &cur_cfg, None, false, 0, 0);
                        continue;
                    }

                    if let Some((live, bat, ds4, xusb)) = parse_input_packet(slice, is_bt, &cur_cfg) {
                        if bridge_live
                            && !client_ptr.is_null()
                            && !target_ptr.is_null()
                            && let Some(ref vf) = vigem
                        {
                            if session_mode == "xbox" {
                                let _ = (vf.x360_update)(client_ptr, target_ptr, xusb);
                            } else {
                                let _ = (vf.ds4_update)(client_ptr, target_ptr, ds4);
                            }
                        }

                        if let Ok(mut g) = state.lock() {
                            g.gamepad.dualsense_connected = true;
                            g.gamepad.connection_type =
                                if is_bt { "Bluetooth".into() } else { "USB".into() };
                            g.gamepad.live = live;
                            if let Some((pct, chg)) = bat {
                                g.gamepad.battery_pct = Some(pct);
                                g.gamepad.battery_charging = chg;
                            }
                            let (_, _, auto_lbl) =
                                resolve_auto_triggers(g.gamepad.active_game.as_deref());
                            g.gamepad.auto_trigger_label = auto_lbl;
                        }
                    }
                }
            }

            // limpieza ordenada de handles hid y mando virtual vigem
            unsafe {
                if !ev.is_null() {
                    let _ = CloseHandle(ev);
                }
                let _ = CloseHandle(h_read);
                if let Some(ref vf) = vigem {
                    if !client_ptr.is_null() && !target_ptr.is_null() {
                        let _ = (vf.target_remove)(client_ptr, target_ptr);
                        (vf.target_free)(target_ptr);
                    }
                    if !client_ptr.is_null() {
                        (vf.disconnect)(client_ptr);
                        (vf.free)(client_ptr);
                    }
                }
            }
            thread::sleep(Duration::from_millis(80));
        }
    });

    DualSenseBridgeHandle {
        dirty_output,
        force_reconnect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dualsense_usb_and_bt_packets() {
        let cfg = DualSenseConfig::default();

        // simular reporte usb 0x01 (64 bytes, offset -1)
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[1] = 128; // lx centrado
        usb[2] = 128; // ly centrado
        usb[3] = 255; // rx derecha
        usb[4] = 0;   // ry arriba
        usb[5] = 200; // l2
        usb[6] = 100; // r2
        usb[8] = 0x20 | 0x08; // cross + dpad neutral (8)
        usb[53] = (1 << 4) | 8; // cargando + ~85%
        let (live_u, bat_u, ds4_u, xusb_u) = parse_input_packet(&usb, false, &cfg).unwrap();
        assert!(live_u.cross);
        assert_eq!(bat_u, Some((85, true)));
        assert_eq!(ds4_u.trigger_l, 200);
        let xbtns = xusb_u.buttons;
        assert_ne!(xbtns & 0x1000, 0);

        // simular reporte bluetooth 0x31 (78 bytes, offset 0)
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        bt[2] = 128;
        bt[3] = 128;
        bt[4] = 128;
        bt[5] = 128;
        bt[9] = 0x80 | 0x00; // triangle + dpad_up (0)
        bt[54] = (2 << 4) | 10; // bateria llena 100%
        let (live_b, bat_b, _, xusb_b) = parse_input_packet(&bt, true, &cfg).unwrap();
        assert!(live_b.triangle && live_b.dpad_up);
        assert_eq!(bat_b, Some((100, false)));
        let xbtns_b = xusb_b.buttons;
        assert_ne!(xbtns_b & 0x8000, 0);
    }
}
