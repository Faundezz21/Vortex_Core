// control nativo win32 multi-monitor: estado activo/desconectado, topologia ccd, posicion espacial (x,y), conectar/desconectar por pantalla, pantalla principal, solo esta pantalla, identificar en pantalla, resolucion, hz y brillo
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ChangeDisplaySettingsExW, CreateFontW, CreatePen, CreateRoundRectRgn,
    CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, EnumDisplayDevicesW,
    EnumDisplaySettingsExW, FillRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
    SetWindowRgn, UpdateWindow, CDS_UPDATEREGISTRY, CLEARTYPE_QUALITY, DEVMODEW, DISPLAY_DEVICEW,
    DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, DT_CENTER,
    DT_SINGLELINE, DT_VCENTER, ENUM_CURRENT_SETTINGS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    PostQuitMessage, RegisterClassExW, SetTimer, ShowWindow, TranslateMessage, UnregisterClassW,
    MSG, SW_SHOWNOACTIVATE, WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use crate::backend::hardware::CREATE_NO_WINDOW;

const DM_POSITION_FLAG: u32 = 0x0000_0020;
const CDS_SET_PRIMARY_FLAG: u32 = 0x0000_0010;
const CDS_NORESET_FLAG: u32 = 0x1000_0000;
const ENUM_REGISTRY_SETTINGS_IDX: u32 = 0xFFFF_FFFE; // -2i32 as u32
const SDC_TOPOLOGY_EXTEND_APPLY: u32 = 0x0000_0004 | 0x0000_0080;

static IDENTIFY_SEQ: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone)]
pub struct MonitorEntry {
    pub device_name: String,
    pub friendly_name: String,
    pub adapter_name: String,
    pub attached: bool,
    pub is_primary: bool,
    pub is_internal: bool,
    pub is_cloned: bool,
    pub pos_x: i32,
    pub pos_y: i32,
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub available_hz: Vec<u32>,
    pub available_res: Vec<(u32, u32)>,
}

#[derive(Debug, Clone)]
struct CcdTargetDetail {
    t_aid: i64,
    t_id: u32,
    gdi_name: String,
    friendly_name: String,
    active: bool,
    internal: bool,
}

#[derive(Debug, Clone)]
struct SavedMonPref {
    width: u32,
    height: u32,
    hz: u32,
    gdi_device: String,
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn dm_pos(dm: &DEVMODEW) -> (i32, i32) {
    unsafe { (dm.Anonymous1.Anonymous2.dmPosition.x, dm.Anonymous1.Anonymous2.dmPosition.y) }
}

unsafe fn set_dm_pos(dm: &mut DEVMODEW, x: i32, y: i32) {
    dm.Anonymous1.Anonymous2.dmPosition.x = x;
    dm.Anonymous1.Anonymous2.dmPosition.y = y;
}

fn prefs_file_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("VortexCoreHub");
    let _ = fs::create_dir_all(&dir);
    dir.join("monitors_rs.tsv")
}

fn load_saved_prefs() -> BTreeMap<String, SavedMonPref> {
    let mut map = BTreeMap::new();
    let Ok(txt) = fs::read_to_string(prefs_file_path()) else {
        return map;
    };
    for line in txt.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 5
            && let (Ok(w), Ok(h), Ok(hz)) = (
                parts[1].parse::<u32>(),
                parts[2].parse::<u32>(),
                parts[3].parse::<u32>(),
            )
            && w >= 800
            && h >= 600
            && hz >= 24
        {
            map.insert(
                parts[0].to_string(),
                SavedMonPref {
                    width: w,
                    height: h,
                    hz,
                    gdi_device: parts[4].to_string(),
                },
            );
        }
    }
    map
}

fn save_monitor_pref(device_name: &str, friendly_name: &str, w: u32, h: u32, hz: u32) {
    if w < 800 || h < 600 || hz < 24 {
        return;
    }
    let mut map = load_saved_prefs();
    let gdi = if device_name.starts_with(r"\\.\DISPLAY") {
        device_name.to_string()
    } else {
        String::new()
    };
    if !friendly_name.is_empty()
        && friendly_name != "Monitor"
        && !friendly_name.contains("Generic PnP")
    {
        let k = format!("name:{}", friendly_name.trim().to_uppercase());
        let prev_gdi = map.get(&k).map(|p| p.gdi_device.clone()).unwrap_or_default();
        map.insert(
            k,
            SavedMonPref {
                width: w,
                height: h,
                hz,
                gdi_device: if gdi.is_empty() { prev_gdi } else { gdi.clone() },
            },
        );
    }
    if !device_name.is_empty() {
        let k = format!("id:{}", device_name.trim().to_uppercase());
        map.insert(
            k,
            SavedMonPref {
                width: w,
                height: h,
                hz,
                gdi_device: gdi,
            },
        );
    }
    let mut out = String::new();
    for (k, v) in map {
        out.push_str(&format!(
            "{k}\t{}\t{}\t{}\t{}\n",
            v.width, v.height, v.hz, v.gdi_device
        ));
    }
    let _ = fs::write(prefs_file_path(), out);
}

fn lookup_monitor_pref(device_name: &str, friendly_name: &str) -> Option<SavedMonPref> {
    let map = load_saved_prefs();
    if !friendly_name.is_empty() {
        let k = format!("name:{}", friendly_name.trim().to_uppercase());
        if let Some(p) = map.get(&k) {
            return Some(p.clone());
        }
    }
    if !device_name.is_empty() {
        let k = format!("id:{}", device_name.trim().to_uppercase());
        if let Some(p) = map.get(&k) {
            return Some(p.clone());
        }
    }
    None
}

// extrae el modelo comercial desde los descriptores 0xFC del bloque EDID en el registro
fn read_edid_model_name(device_id: &str) -> Option<String> {
    let parts: Vec<&str> = device_id.split('\\').collect();
    if parts.len() < 2 {
        return None;
    }
    let hw_code = parts[1];
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let disp_root = hklm
        .open_subkey_with_flags(
            format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{hw_code}"),
            KEY_READ,
        )
        .ok()?;

    for inst in disp_root.enum_keys().flatten() {
        if let Ok(dp) =
            disp_root.open_subkey_with_flags(format!(r"{inst}\Device Parameters"), KEY_READ)
            && let Ok(raw) = dp.get_raw_value("EDID")
        {
            let b = &raw.bytes;
            if b.len() >= 128 {
                for off in [54usize, 72, 90, 108] {
                    if b[off] == 0 && b[off + 1] == 0 && b[off + 2] == 0 && b[off + 3] == 0xFC {
                        let txt: String = b[off + 5..off + 18]
                            .iter()
                            .copied()
                            .take_while(|&c| c != 0x0A && c != 0x00)
                            .filter(|&c| (32..127).contains(&c))
                            .map(|c| c as char)
                            .collect();
                        let trimmed = txt.trim().to_string();
                        if !trimmed.is_empty() {
                            return Some(trimmed);
                        }
                    }
                }
            }
        }
    }
    if !hw_code.is_empty() && hw_code != "Default_Monitor" {
        Some(hw_code.to_string())
    } else {
        None
    }
}

// consulta targets fisicos conectados (activos y apagados/desconectados) mediante user32 QueryDisplayConfig CCD
fn query_ccd_display_targets() -> (BTreeMap<String, (String, bool)>, Vec<CcdTargetDetail>) {
    let mut by_gdi: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut details: Vec<CcdTargetDetail> = Vec::new();

    unsafe {
        let Ok(u32_lib) = libloading::Library::new("user32.dll") else {
            return (by_gdi, details);
        };
        let Ok(get_sizes) = u32_lib
            .get::<unsafe extern "system" fn(u32, *mut u32, *mut u32) -> i32>(
                b"GetDisplayConfigBufferSizes\0",
            )
        else {
            return (by_gdi, details);
        };
        let Ok(query_cfg) = u32_lib.get::<unsafe extern "system" fn(
            u32,
            *mut u32,
            *mut u8,
            *mut u32,
            *mut u8,
            *mut u32,
        ) -> i32>(b"QueryDisplayConfig\0") else {
            return (by_gdi, details);
        };
        let Ok(get_info) = u32_lib
            .get::<unsafe extern "system" fn(*mut u8) -> i32>(b"DisplayConfigGetDeviceInfo\0")
        else {
            return (by_gdi, details);
        };

        let mut np: u32 = 0;
        let mut nm: u32 = 0;
        // QDC_ALL_PATHS = 1
        if get_sizes(1, &mut np, &mut nm) != 0 || np == 0 {
            return (by_gdi, details);
        }
        let mut paths = vec![0u8; 72 * (np as usize)];
        let mut modes = vec![0u8; 64 * (nm as usize)];
        if query_cfg(1, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), null_mut()) != 0 {
            return (by_gdi, details);
        }

        let mut seen = BTreeSet::new();
        for i in 0..(np as usize) {
            let c = &paths[i * 72..(i + 1) * 72];
            let s_aid = i64::from_le_bytes(c[0..8].try_into().unwrap_or([0; 8]));
            let s_id = u32::from_le_bytes(c[8..12].try_into().unwrap_or([0; 4]));
            let t_aid = i64::from_le_bytes(c[20..28].try_into().unwrap_or([0; 8]));
            let t_id = u32::from_le_bytes(c[28..32].try_into().unwrap_or([0; 4]));
            let tech = u32::from_le_bytes(c[36..40].try_into().unwrap_or([0; 4]));
            let t_avail = u32::from_le_bytes(c[60..64].try_into().unwrap_or([0; 4]));
            let p_flags = u32::from_le_bytes(c[68..72].try_into().unwrap_or([0; 4]));

            if t_avail == 0 || !seen.insert((t_aid, t_id)) {
                continue;
            }
            let is_active = (p_flags & 1) != 0;
            let is_internal = tech == 0x8000_0000 || tech == 11; // INTERNAL o DISPLAYPORT_EMBEDDED

            let mut shdr = [0u8; 84];
            shdr[0..4].copy_from_slice(&1u32.to_le_bytes());
            shdr[4..8].copy_from_slice(&84u32.to_le_bytes());
            shdr[8..16].copy_from_slice(&s_aid.to_le_bytes());
            shdr[16..20].copy_from_slice(&s_id.to_le_bytes());
            let gname = if get_info(shdr.as_mut_ptr()) == 0 {
                let u16s: Vec<u16> = shdr[20..84]
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .take_while(|&ch| ch != 0)
                    .collect();
                String::from_utf16_lossy(&u16s).trim().to_string()
            } else {
                String::new()
            };

            let mut thdr = [0u8; 420];
            thdr[0..4].copy_from_slice(&2u32.to_le_bytes());
            thdr[4..8].copy_from_slice(&420u32.to_le_bytes());
            thdr[8..16].copy_from_slice(&t_aid.to_le_bytes());
            thdr[16..20].copy_from_slice(&t_id.to_le_bytes());
            let mut fname = String::new();
            if get_info(thdr.as_mut_ptr()) == 0 {
                let u16s: Vec<u16> = thdr[36..164]
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .take_while(|&ch| ch != 0)
                    .collect();
                fname = String::from_utf16_lossy(&u16s).trim().to_string();
                if fname.is_empty() {
                    // respaldo: extraer codigo hw de monitorDevicePath en bytes 164..420
                    let path_u16: Vec<u16> = thdr[164..420]
                        .chunks_exact(2)
                        .map(|b| u16::from_le_bytes([b[0], b[1]]))
                        .take_while(|&ch| ch != 0)
                        .collect();
                    let mpath = String::from_utf16_lossy(&path_u16);
                    // formato \\?\DISPLAY#AUO2992#...
                    let segs: Vec<&str> = mpath.split('#').collect();
                    if segs.len() >= 2 && !segs[1].is_empty() {
                        fname = segs[1].to_string();
                    }
                }
            }

            if is_active || !fname.is_empty() || is_internal {
                details.push(CcdTargetDetail {
                    t_aid,
                    t_id,
                    gdi_name: gname.clone(),
                    friendly_name: fname.clone(),
                    active: is_active,
                    internal: is_internal,
                });
            }
            if !gname.is_empty() && (is_active || !fname.is_empty() || is_internal) {
                let entry = by_gdi
                    .entry(gname)
                    .or_insert_with(|| (fname.clone(), is_internal));
                if entry.0.is_empty() && !fname.is_empty() {
                    entry.0 = fname;
                }
                if is_active {
                    entry.1 = is_internal;
                }
            }
        }
    }
    (by_gdi, details)
}

pub fn enumerate_monitors() -> Vec<MonitorEntry> {
    let (ccd_by_gdi, ccd_details) = query_ccd_display_targets();
    let mut result: Vec<MonitorEntry> = Vec::new();
    let mut seen_gdis = BTreeSet::new();
    let mut dev_idx = 0u32;

    loop {
        unsafe {
            let mut dd: DISPLAY_DEVICEW = zeroed();
            dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(null(), dev_idx, &mut dd, 0) == 0 {
                break;
            }
            dev_idx += 1;

            let dev_name = wide_to_string(&dd.DeviceName);
            let attached = (dd.StateFlags & 0x1) != 0;
            if !attached && !ccd_by_gdi.contains_key(&dev_name) {
                continue;
            }
            let is_primary = attached && (dd.StateFlags & 0x4) != 0;
            let adapter_str = wide_to_string(&dd.DeviceString);
            let dev_wide = to_wide_null(&dev_name);

            let (ccd_name, mut is_internal) = ccd_by_gdi
                .get(&dev_name)
                .cloned()
                .unwrap_or_else(|| (String::new(), false));

            let mut mon_dd: DISPLAY_DEVICEW = zeroed();
            mon_dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            let mut friendly = String::new();
            if EnumDisplayDevicesW(dev_wide.as_ptr(), 0, &mut mon_dd, 0) != 0 {
                let mon_id = wide_to_string(&mon_dd.DeviceID);
                if let Some(edid_name) = read_edid_model_name(&mon_id) {
                    friendly = edid_name;
                }
            }
            if friendly.is_empty() && !ccd_name.is_empty() {
                friendly = ccd_name;
            }
            if friendly.is_empty() {
                friendly = if is_internal {
                    String::from("Pantalla integrada")
                } else if is_primary {
                    String::from("Pantalla principal")
                } else {
                    String::from("Monitor externo")
                };
            }
            if friendly.starts_with("AUO")
                || friendly.starts_with("BOE")
                || friendly.starts_with("CMN")
                || friendly.starts_with("LGD")
            {
                is_internal = true;
            }

            let mut cur_dm: DEVMODEW = zeroed();
            cur_dm.dmSize = size_of::<DEVMODEW>() as u16;
            let has_cur = attached
                && EnumDisplaySettingsExW(dev_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm, 0)
                    != 0;

            let (pos_x, pos_y, cur_w, cur_h, cur_hz, available_hz, available_res) = if has_cur {
                let (px, py) = dm_pos(&cur_dm);
                let cw = cur_dm.dmPelsWidth;
                let ch = cur_dm.dmPelsHeight;
                let chz = cur_dm.dmDisplayFrequency;

                let mut hz_set = BTreeSet::new();
                let mut res_set = BTreeSet::new();
                if chz >= 24 {
                    hz_set.insert(chz);
                }
                if cw >= 800 && ch >= 600 {
                    res_set.insert((cw, ch));
                }
                let mut mode_idx = 0u32;
                loop {
                    let mut dm: DEVMODEW = zeroed();
                    dm.dmSize = size_of::<DEVMODEW>() as u16;
                    if EnumDisplaySettingsExW(dev_wide.as_ptr(), mode_idx, &mut dm, 0) == 0 {
                        break;
                    }
                    mode_idx += 1;
                    if dm.dmPelsWidth >= 1024 && dm.dmPelsHeight >= 720 && dm.dmBitsPerPel >= 16 {
                        res_set.insert((dm.dmPelsWidth, dm.dmPelsHeight));
                    }
                    if dm.dmPelsWidth == cw
                        && dm.dmPelsHeight == ch
                        && dm.dmDisplayFrequency >= 24
                    {
                        hz_set.insert(dm.dmDisplayFrequency);
                    }
                    if mode_idx > 2048 {
                        break;
                    }
                }
                let mut res_list: Vec<(u32, u32)> = res_set.into_iter().collect();
                res_list.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)));
                res_list.truncate(10);

                // guardar automaticamente el modo valido actual
                if !(cw > 2560 && chz <= 60) {
                    save_monitor_pref(&dev_name, &friendly, cw, ch, chz);
                }

                (
                    px,
                    py,
                    cw,
                    ch,
                    chz,
                    hz_set.into_iter().collect(),
                    res_list,
                )
            } else {
                let pref = lookup_monitor_pref(&dev_name, &friendly);
                let mut reg_dm: DEVMODEW = zeroed();
                reg_dm.dmSize = size_of::<DEVMODEW>() as u16;
                let ok_reg = EnumDisplaySettingsExW(
                    dev_wide.as_ptr(),
                    ENUM_REGISTRY_SETTINGS_IDX,
                    &mut reg_dm,
                    0,
                ) != 0;
                let w = pref
                    .as_ref()
                    .map(|p| p.width)
                    .or_else(|| (ok_reg && reg_dm.dmPelsWidth >= 800).then_some(reg_dm.dmPelsWidth))
                    .unwrap_or(1920);
                let h = pref
                    .as_ref()
                    .map(|p| p.height)
                    .or_else(|| {
                        (ok_reg && reg_dm.dmPelsHeight >= 600).then_some(reg_dm.dmPelsHeight)
                    })
                    .unwrap_or(1080);
                let hz = pref
                    .as_ref()
                    .map(|p| p.hz)
                    .or_else(|| {
                        (ok_reg && reg_dm.dmDisplayFrequency >= 24)
                            .then_some(reg_dm.dmDisplayFrequency)
                    })
                    .unwrap_or(60);
                (0, 0, w, h, hz, Vec::new(), Vec::new())
            };

            seen_gdis.insert(dev_name.clone());
            result.push(MonitorEntry {
                device_name: dev_name,
                friendly_name: friendly,
                adapter_name: if attached {
                    adapter_str
                } else {
                    String::from("Desconectada del escritorio")
                },
                attached,
                is_primary,
                is_internal,
                is_cloned: false,
                pos_x,
                pos_y,
                width: cur_w,
                height: cur_h,
                current_hz: cur_hz,
                available_hz,
                available_res,
            });
        }
    }

    // agregar pantallas fisicamente conectadas cuyo \\.\DISPLAYx Windows libero al desconectarlas
    let known_names: BTreeSet<String> = result
        .iter()
        .map(|m| m.friendly_name.to_uppercase())
        .collect();
    for td in ccd_details {
        if td.active {
            continue;
        }
        if !td.friendly_name.is_empty() && known_names.contains(&td.friendly_name.to_uppercase()) {
            continue;
        }
        let dev_id = if !td.gdi_name.is_empty() && !seen_gdis.contains(&td.gdi_name) {
            td.gdi_name.clone()
        } else {
            format!("target:{}:{}", td.t_aid, td.t_id)
        };
        let label = if !td.friendly_name.is_empty() {
            td.friendly_name.clone()
        } else if td.internal {
            String::from("Pantalla integrada")
        } else {
            String::from("Monitor externo")
        };
        let pref = lookup_monitor_pref(&dev_id, &label);
        result.push(MonitorEntry {
            device_name: dev_id,
            friendly_name: label,
            adapter_name: String::from("Desconectada del escritorio"),
            attached: false,
            is_primary: false,
            is_internal: td.internal,
            is_cloned: false,
            pos_x: 0,
            pos_y: 0,
            width: pref.as_ref().map(|p| p.width).unwrap_or(1920),
            height: pref.as_ref().map(|p| p.height).unwrap_or(1080),
            current_hz: pref.as_ref().map(|p| p.hz).unwrap_or(60),
            available_hz: Vec::new(),
            available_res: Vec::new(),
        });
    }

    // marcar si hay pantallas clonadas (comparten exactamente pos_x y pos_y estando activas)
    let mut pos_counts: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for m in &result {
        if m.attached {
            *pos_counts.entry((m.pos_x, m.pos_y)).or_insert(0) += 1;
        }
    }
    for m in &mut result {
        if m.attached && pos_counts.get(&(m.pos_x, m.pos_y)).copied().unwrap_or(0) > 1 {
            m.is_cloned = true;
        }
    }

    // orden nativo de Windows (\\.\DISPLAY1, DISPLAY2, DISPLAY3...) para que los numeros coincidan con Configuracion de pantalla
    fn display_sort_key(dev: &str) -> (u8, u32, &str) {
        if let Some(num_str) = dev.strip_prefix(r"\\.\DISPLAY")
            && let Ok(n) = num_str.parse::<u32>()
        {
            return (0, n, dev);
        }
        (1, u32::MAX, dev)
    }
    result.sort_by(|a, b| display_sort_key(&a.device_name).cmp(&display_sort_key(&b.device_name)));

    result
}

// detecta el modo de proyeccion activo actual ("internal", "clone", "extend" o "external")
pub fn detect_projection_mode(monitors: &[MonitorEntry]) -> String {
    let active: Vec<&MonitorEntry> = monitors.iter().filter(|m| m.attached).collect();
    if active.len() >= 2 {
        let all_same_pos = active
            .iter()
            .all(|m| m.pos_x == active[0].pos_x && m.pos_y == active[0].pos_y);
        if all_same_pos {
            String::from("clone")
        } else {
            String::from("extend")
        }
    } else if let Some(only) = active.first() {
        if only.is_internal || monitors.len() <= 1 {
            String::from("internal")
        } else {
            String::from("external")
        }
    } else {
        String::from("extend")
    }
}

unsafe fn commit_display_changes() -> i32 {
    unsafe { ChangeDisplaySettingsExW(null(), null(), null_mut(), 0, null()) }
}

// elige la mejor combinacion (w, h, hz, bpp) al reconectar un monitor (priorizando preferencia guardada o maximos Hz como 180 Hz)
unsafe fn select_best_mode_for_device(
    device_name: &str,
    friendly_name: &str,
) -> Option<(u32, u32, u32, u32)> {
    let pref = lookup_monitor_pref(device_name, friendly_name);
    let dev_wide = to_wide_null(device_name);
    let mut modes: Vec<(u32, u32, u32, u32)> = Vec::new();
    let mut idx = 0u32;

    unsafe {
        loop {
            let mut dm: DEVMODEW = zeroed();
            dm.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsExW(dev_wide.as_ptr(), idx, &mut dm, 0) == 0 {
                break;
            }
            idx += 1;
            if dm.dmPelsWidth >= 800
                && dm.dmPelsHeight >= 600
                && dm.dmDisplayFrequency >= 24
                && dm.dmBitsPerPel >= 32
            {
                modes.push((
                    dm.dmPelsWidth,
                    dm.dmPelsHeight,
                    dm.dmDisplayFrequency,
                    dm.dmBitsPerPel,
                ));
            }
            if idx > 2048 {
                break;
            }
        }
    }
    if modes.is_empty() {
        return None;
    }

    if let Some(p) = pref {
        if let Some(&exact) = modes
            .iter()
            .filter(|m| m.0 == p.width && m.1 == p.height && m.2 == p.hz)
            .max_by_key(|m| m.3)
        {
            return Some(exact);
        }
        if let Some(&same_res) = modes
            .iter()
            .filter(|m| m.0 == p.width && m.1 == p.height)
            .min_by_key(|m| ((m.2 as i32 - p.hz as i32).abs(), -(m.2 as i32)))
        {
            return Some(same_res);
        }
    }

    let max_hz = modes.iter().map(|m| m.2).max().unwrap_or(60);
    if max_hz >= 100 {
        modes.into_iter().max_by_key(|m| {
            (
                m.2,
                u8::from(m.0 == 1920 && m.1 == 1080),
                if m.0 <= 2560 { m.0 * m.1 } else { 0 },
            )
        })
    } else {
        modes.into_iter().max_by_key(|m| {
            (
                if m.0 == 1920 && m.1 == 1080 {
                    2i32
                } else if m.0 <= 2560 {
                    1
                } else {
                    0
                },
                m.2,
                m.0 * m.1,
            )
        })
    }
}

pub fn restore_saved_monitor_modes() {
    let mons = enumerate_monitors();
    for m in mons {
        if !m.attached {
            continue;
        }
        unsafe {
            let Some((bw, bh, bhz, _)) =
                select_best_mode_for_device(&m.device_name, &m.friendly_name)
            else {
                continue;
            };
            if m.width != bw || m.height != bh || m.current_hz != bhz {
                let dev_wide = to_wide_null(&m.device_name);
                let mut cur: DEVMODEW = zeroed();
                cur.dmSize = size_of::<DEVMODEW>() as u16;
                if EnumDisplaySettingsExW(dev_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur, 0)
                    != 0
                {
                    cur.dmPelsWidth = bw;
                    cur.dmPelsHeight = bh;
                    cur.dmDisplayFrequency = bhz;
                    cur.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
                    let _ = ChangeDisplaySettingsExW(
                        dev_wide.as_ptr(),
                        &cur,
                        null_mut(),
                        CDS_UPDATEREGISTRY,
                        null(),
                    );
                }
            }
        }
    }
}

// establece la pantalla indicada como monitor principal de Windows desplazando el origen a (0,0)
pub fn set_primary_monitor(device_name: &str) -> Result<(), String> {
    let active: Vec<MonitorEntry> = enumerate_monitors()
        .into_iter()
        .filter(|m| m.attached)
        .collect();
    let Some(target) = active.iter().find(|m| m.device_name == device_name) else {
        return Err("La pantalla debe estar activa para hacerla principal.".into());
    };
    if target.is_primary {
        return Ok(());
    }

    unsafe {
        let t_wide = to_wide_null(device_name);
        let mut t_dm: DEVMODEW = zeroed();
        t_dm.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsExW(t_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut t_dm, 0) == 0 {
            return Err("No se pudo leer la posición actual del monitor.".into());
        }
        let (ox, oy) = dm_pos(&t_dm);

        for d in &active {
            let d_wide = to_wide_null(&d.device_name);
            let mut dm: DEVMODEW = zeroed();
            dm.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsExW(d_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm, 0) == 0 {
                continue;
            }
            let (cx, cy) = dm_pos(&dm);
            set_dm_pos(&mut dm, cx - ox, cy - oy);
            dm.dmFields = DM_POSITION_FLAG;
            let mut flags = CDS_UPDATEREGISTRY | CDS_NORESET_FLAG;
            if d.device_name == device_name {
                flags |= CDS_SET_PRIMARY_FLAG;
            }
            let _ = ChangeDisplaySettingsExW(d_wide.as_ptr(), &dm, null_mut(), flags, null());
        }

        let rc = commit_display_changes();
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("Windows rechazó el cambio de pantalla principal (código {rc})."))
        }
    }
}

// desconecta del escritorio una pantalla especifica sin afectar las demas pantallas activas
pub fn disconnect_monitor(device_name: &str) -> Result<(), String> {
    let active: Vec<MonitorEntry> = enumerate_monitors()
        .into_iter()
        .filter(|m| m.attached)
        .collect();
    if active.len() <= 1 {
        return Err("No puedes desconectar la única pantalla activa.".into());
    }
    let Some(target) = active.iter().find(|m| m.device_name == device_name) else {
        return Ok(());
    };

    if target.width >= 800 && target.height >= 600 && target.current_hz >= 24 {
        save_monitor_pref(
            &target.device_name,
            &target.friendly_name,
            target.width,
            target.height,
            target.current_hz,
        );
    }

    if target.is_primary
        && let Some(other) = active.iter().find(|m| m.device_name != device_name)
    {
        let _ = set_primary_monitor(&other.device_name);
    }

    unsafe {
        let d_wide = to_wide_null(device_name);
        let mut dm: DEVMODEW = zeroed();
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        dm.dmFields = DM_POSITION_FLAG | DM_PELSWIDTH | DM_PELSHEIGHT;
        dm.dmPelsWidth = 0;
        dm.dmPelsHeight = 0;
        let _ = ChangeDisplaySettingsExW(
            d_wide.as_ptr(),
            &dm,
            null_mut(),
            CDS_UPDATEREGISTRY | CDS_NORESET_FLAG,
            null(),
        );
        let rc = commit_display_changes();
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("Windows rechazó desconectar la pantalla (código {rc})."))
        }
    }
}

fn call_set_display_config_extend() -> bool {
    unsafe {
        let Ok(u32_lib) = libloading::Library::new("user32.dll") else {
            return false;
        };
        let Ok(sdc) = u32_lib.get::<unsafe extern "system" fn(
            u32,
            *const u8,
            u32,
            *const u8,
            u32,
        ) -> i32>(b"SetDisplayConfig\0") else {
            return false;
        };
        sdc(0, null(), 0, null(), SDC_TOPOLOGY_EXTEND_APPLY) == 0
    }
}

// conecta (extiende) una pantalla desconectada en el borde elegido ("right", "left", "top") restaurando sus Hz optimos
pub fn connect_monitor(
    device_name: &str,
    friendly_name: &str,
    side: &str,
) -> Result<(), String> {
    let all = enumerate_monitors();
    if let Some(t) = all
        .iter()
        .find(|m| m.device_name == device_name || (!friendly_name.is_empty() && m.friendly_name == friendly_name))
        && t.attached
    {
        return Ok(());
    }

    let keep_off_names: BTreeSet<String> = all
        .iter()
        .filter(|m| {
            !m.attached
                && m.device_name != device_name
                && (friendly_name.is_empty() || m.friendly_name != friendly_name)
                && !m.friendly_name.is_empty()
        })
        .map(|m| m.friendly_name.clone())
        .collect();

    let active_gdis: BTreeSet<String> = all
        .iter()
        .filter(|m| m.attached)
        .map(|m| m.device_name.clone())
        .collect();

    let mut eff_dev = device_name.to_string();
    if eff_dev.starts_with("target:")
        && let Some(pref) = lookup_monitor_pref(device_name, friendly_name)
        && !pref.gdi_device.is_empty()
        && !active_gdis.contains(&pref.gdi_device)
    {
        eff_dev = pref.gdi_device;
    }

    if eff_dev.starts_with("target:") {
        if call_set_display_config_extend() {
            let fname_owned = friendly_name.to_string();
            let side_owned = side.to_string();
            thread::spawn(move || {
                for ms in [350u64, 750] {
                    thread::sleep(Duration::from_millis(ms));
                    for m in enumerate_monitors() {
                        if m.attached && keep_off_names.contains(&m.friendly_name) {
                            let _ = disconnect_monitor(&m.device_name);
                        }
                    }
                    restore_saved_monitor_modes();
                    if side_owned != "right"
                        && let Some(found) = enumerate_monitors()
                            .into_iter()
                            .find(|m| m.attached && m.friendly_name == fname_owned)
                    {
                        let _ = place_monitor_relative(&found.device_name, &side_owned);
                    }
                }
            });
            return Ok(());
        }
        return Err("No se pudo extender el escritorio hacia esa pantalla.".into());
    }

    unsafe {
        let min_left = all
            .iter()
            .filter(|m| m.attached)
            .map(|m| m.pos_x)
            .min()
            .unwrap_or(0);
        let max_right = all
            .iter()
            .filter(|m| m.attached)
            .map(|m| m.pos_x + m.width as i32)
            .max()
            .unwrap_or(1920);
        let min_top = all
            .iter()
            .filter(|m| m.attached)
            .map(|m| m.pos_y)
            .min()
            .unwrap_or(0);

        let d_wide = to_wide_null(&eff_dev);
        let mut dm: DEVMODEW = zeroed();
        dm.dmSize = size_of::<DEVMODEW>() as u16;

        if let Some((bw, bh, bhz, bpp)) = select_best_mode_for_device(&eff_dev, friendly_name) {
            dm.dmPelsWidth = bw;
            dm.dmPelsHeight = bh;
            dm.dmDisplayFrequency = bhz;
            dm.dmBitsPerPel = bpp;
        } else if EnumDisplaySettingsExW(
            d_wide.as_ptr(),
            ENUM_REGISTRY_SETTINGS_IDX,
            &mut dm,
            0,
        ) == 0
            || dm.dmPelsWidth == 0
        {
            if EnumDisplaySettingsExW(d_wide.as_ptr(), 0, &mut dm, 0) == 0 {
                if call_set_display_config_extend() {
                    return Ok(());
                }
                return Err("No se encontró un modo de video válido para esa pantalla.".into());
            }
        }

        let (nx, ny) = match side {
            "left" => (min_left - dm.dmPelsWidth as i32, 0),
            "top" => (0, min_top - dm.dmPelsHeight as i32),
            _ => (max_right, 0),
        };
        set_dm_pos(&mut dm, nx, ny);
        dm.dmFields = DM_POSITION_FLAG | DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;

        let _ = ChangeDisplaySettingsExW(
            d_wide.as_ptr(),
            &dm,
            null_mut(),
            CDS_UPDATEREGISTRY | CDS_NORESET_FLAG,
            null(),
        );
        let rc = commit_display_changes();
        if rc == DISP_CHANGE_SUCCESSFUL {
            save_monitor_pref(
                &eff_dev,
                friendly_name,
                dm.dmPelsWidth,
                dm.dmPelsHeight,
                dm.dmDisplayFrequency,
            );
            return Ok(());
        }
        if call_set_display_config_extend() {
            return Ok(());
        }
        Err(format!("Windows devolvió código {rc} al conectar la pantalla."))
    }
}

// deja activa unicamente la pantalla elegida (util con 3 monitores para elegir exactamente cual usar)
pub fn solo_monitor(device_name: &str, friendly_name: &str) -> Result<(), String> {
    let mut mons = enumerate_monitors();
    let target_opt = mons
        .iter()
        .find(|m| {
            m.device_name == device_name
                || (!friendly_name.is_empty() && m.friendly_name == friendly_name)
        })
        .cloned();
    let Some(target) = target_opt else {
        return Err("No se encontró la pantalla seleccionada.".into());
    };
    if !target.attached {
        connect_monitor(&target.device_name, &target.friendly_name, "right")?;
        thread::sleep(Duration::from_millis(450));
        mons = enumerate_monitors();
    }
    let Some(now_target) = mons
        .iter()
        .find(|m| {
            m.attached
                && (m.device_name == device_name
                    || (!friendly_name.is_empty() && m.friendly_name == friendly_name))
        })
        .cloned()
    else {
        return Err("La pantalla aún no terminó de activarse.".into());
    };

    if !now_target.is_primary {
        let _ = set_primary_monitor(&now_target.device_name);
    }
    for m in enumerate_monitors() {
        if m.attached && m.device_name != now_target.device_name {
            let _ = disconnect_monitor(&m.device_name);
        }
    }
    Ok(())
}

// reubica rapidamente una pantalla activa a la izquierda, derecha, arriba o abajo del resto
pub fn place_monitor_relative(device_name: &str, side: &str) -> Result<(), String> {
    let active: Vec<MonitorEntry> = enumerate_monitors()
        .into_iter()
        .filter(|m| m.attached)
        .collect();
    if active.len() < 2 {
        return Err("Se necesitan al menos 2 pantallas activas para cambiar su posición.".into());
    }
    let Some(target) = active.iter().find(|m| m.device_name == device_name) else {
        return Err("La pantalla seleccionada no está activa.".into());
    };
    let others: Vec<&MonitorEntry> = active
        .iter()
        .filter(|m| m.device_name != device_name)
        .collect();
    let min_x = others.iter().map(|m| m.pos_x).min().unwrap_or(0);
    let max_x = others
        .iter()
        .map(|m| m.pos_x + m.width as i32)
        .max()
        .unwrap_or(1920);
    let min_y = others.iter().map(|m| m.pos_y).min().unwrap_or(0);
    let max_y = others
        .iter()
        .map(|m| m.pos_y + m.height as i32)
        .max()
        .unwrap_or(1080);

    let (nx, ny) = match side {
        "left" => (min_x - target.width as i32, 0),
        "top" => (0, min_y - target.height as i32),
        "bottom" => (0, max_y),
        _ => (max_x, 0),
    };

    let mut positions: Vec<(String, i32, i32)> = others
        .into_iter()
        .map(|m| (m.device_name.clone(), m.pos_x, m.pos_y))
        .collect();
    positions.push((target.device_name.clone(), nx, ny));
    apply_monitor_layout(&positions)
}

// aplica las coordenadas (x, y) arrastradas en el lienzo 2D manteniendo la pantalla principal en (0, 0)
pub fn apply_monitor_layout(positions: &[(String, i32, i32)]) -> Result<(), String> {
    if positions.len() < 2 {
        return Err("Se requieren al menos 2 pantallas activas.".into());
    }
    let active = enumerate_monitors();
    let primary_id = active
        .iter()
        .find(|m| m.attached && m.is_primary)
        .map(|m| m.device_name.clone())
        .unwrap_or_else(|| positions[0].0.clone());

    let (ox, oy) = positions
        .iter()
        .find(|(id, _, _)| *id == primary_id)
        .map(|(_, x, y)| (*x, *y))
        .unwrap_or((0, 0));

    unsafe {
        for (did, px, py) in positions {
            let d_wide = to_wide_null(did);
            let mut dm: DEVMODEW = zeroed();
            dm.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsExW(d_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm, 0) == 0 {
                continue;
            }
            set_dm_pos(&mut dm, *px - ox, *py - oy);
            dm.dmFields = DM_POSITION_FLAG;
            let mut flags = CDS_UPDATEREGISTRY | CDS_NORESET_FLAG;
            if *did == primary_id {
                flags |= CDS_SET_PRIMARY_FLAG;
            }
            let _ = ChangeDisplaySettingsExW(d_wide.as_ptr(), &dm, null_mut(), flags, null());
        }
        let rc = commit_display_changes();
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("Windows devolvió código {rc} al aplicar la disposición."))
        }
    }
}

pub fn set_monitor_hz(device_name: &str, target_hz: u32) -> bool {
    let dev_wide = to_wide_null(device_name);
    unsafe {
        let mut dm: DEVMODEW = zeroed();
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsExW(dev_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm, 0) == 0 {
            return false;
        }
        dm.dmDisplayFrequency = target_hz;
        dm.dmFields = DM_DISPLAYFREQUENCY;
        let rc = ChangeDisplaySettingsExW(
            dev_wide.as_ptr(),
            &dm,
            null_mut(),
            CDS_UPDATEREGISTRY,
            null(),
        );
        if rc == DISP_CHANGE_SUCCESSFUL {
            save_monitor_pref(device_name, "", dm.dmPelsWidth, dm.dmPelsHeight, target_hz);
            true
        } else {
            false
        }
    }
}

pub fn set_monitor_resolution(device_name: &str, w: u32, h: u32) -> bool {
    let dev_wide = to_wide_null(device_name);
    unsafe {
        let mut cur: DEVMODEW = zeroed();
        cur.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsExW(dev_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur, 0) == 0 {
            return false;
        }

        // conservar Hz actual si la nueva resolucion lo soporta, o elegir el maximo Hz disponible para w x h
        let mut best_hz = 0u32;
        let mut idx = 0u32;
        loop {
            let mut probe: DEVMODEW = zeroed();
            probe.dmSize = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsExW(dev_wide.as_ptr(), idx, &mut probe, 0) == 0 {
                break;
            }
            idx += 1;
            if probe.dmPelsWidth == w
                && probe.dmPelsHeight == h
                && probe.dmBitsPerPel == cur.dmBitsPerPel
            {
                if probe.dmDisplayFrequency == cur.dmDisplayFrequency {
                    best_hz = cur.dmDisplayFrequency;
                    break;
                }
                best_hz = best_hz.max(probe.dmDisplayFrequency);
            }
            if idx > 2048 {
                break;
            }
        }

        cur.dmPelsWidth = w;
        cur.dmPelsHeight = h;
        if best_hz >= 24 {
            cur.dmDisplayFrequency = best_hz;
            cur.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        } else {
            cur.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
        }
        let rc = ChangeDisplaySettingsExW(
            dev_wide.as_ptr(),
            &cur,
            null_mut(),
            CDS_UPDATEREGISTRY,
            null(),
        );
        if rc == DISP_CHANGE_SUCCESSFUL {
            save_monitor_pref(device_name, "", w, h, cur.dmDisplayFrequency);
            true
        } else {
            false
        }
    }
}

pub fn set_projection_mode(arg: &str) {
    let flag = match arg {
        "internal" => "/internal",
        "clone" => "/clone",
        "external" => "/external",
        _ => "/extend",
    };
    let _ = Command::new("DisplaySwitch.exe")
        .arg(flag)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(1350));
        restore_saved_monitor_modes();
    });
}

pub fn open_windows_display_settings() {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:display"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn get_brightness() -> Option<i32> {
    let ps = "$ErrorActionPreference='SilentlyContinue'; (Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse::<i32>().ok()
}

#[allow(dead_code)]
pub fn set_brightness(level: i32) -> bool {
    let clamped = level.clamp(5, 100);
    let ps = format!(
        "$ErrorActionPreference='SilentlyContinue'; $m = Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1; if ($m) {{ Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Timeout=1; Brightness={clamped} }} | Out-Null }}"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

// muestra insignias flotantes topmost 1, 2, 3 sobre cada monitor fisico activo durante 2.2 segundos sin robar foco
pub fn show_identify_overlays_native() {
    let mons = enumerate_monitors();
    let targets: Vec<(i32, i32, i32, i32, String)> = mons
        .iter()
        .enumerate()
        .filter(|(_, m)| m.attached)
        .map(|(idx, m)| {
            (
                m.pos_x,
                m.pos_y,
                m.width as i32,
                m.height as i32,
                format!("{}", idx + 1),
            )
        })
        .collect();
    if targets.is_empty() {
        return;
    }

    let seq = IDENTIFY_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    thread::spawn(move || unsafe {
        const BADGE_W: i32 = 140;
        const BADGE_H: i32 = 140;

        unsafe extern "system" fn badge_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_PAINT => unsafe {
                    let mut ps: PAINTSTRUCT = zeroed();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    let bg = CreateSolidBrush(0x001E_110A); // #0a111e BGR
                    let pen = CreatePen(PS_SOLID, 2, 0x00EE_D322); // #22d3ee cyan BGR
                    let font_face = to_wide_null("Segoe UI Variable Display");
                    let font = CreateFontW(
                        -64,
                        0,
                        0,
                        0,
                        700,
                        0,
                        0,
                        0,
                        1,
                        0,
                        0,
                        CLEARTYPE_QUALITY as u32,
                        0,
                        font_face.as_ptr(),
                    );

                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: BADGE_W,
                        bottom: BADGE_H,
                    };
                    FillRect(hdc, &rc, bg);
                    let ob = SelectObject(hdc, bg as _);
                    let op = SelectObject(hdc, pen as _);
                    RoundRect(hdc, 1, 1, BADGE_W - 1, BADGE_H - 1, 24, 24);
                    SelectObject(hdc, op);
                    SelectObject(hdc, ob);

                    let mut title_buf = [0u16; 16];
                    let n = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(
                        hwnd,
                        title_buf.as_mut_ptr(),
                        title_buf.len() as i32,
                    );
                    let of = SelectObject(hdc, font as _);
                    SetBkMode(hdc, TRANSPARENT as i32);
                    SetTextColor(hdc, 0x00FF_FFFF);
                    if n > 0 {
                        DrawTextW(
                            hdc,
                            title_buf.as_ptr(),
                            n,
                            &mut rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                    SelectObject(hdc, of);
                    DeleteObject(font as _);
                    DeleteObject(pen as _);
                    DeleteObject(bg as _);
                    EndPaint(hwnd, &ps);
                    0
                },
                WM_TIMER => unsafe {
                    KillTimer(hwnd, 1);
                    PostQuitMessage(0);
                    0
                },
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }

        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide_null(&format!("VortexIdentifyBadgeRust_{seq}"));
        let bg_br = CreateSolidBrush(0x001E_110A);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(badge_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: bg_br,
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            DeleteObject(bg_br as _);
            return;
        }

        let mut hwnds: Vec<HWND> = Vec::new();
        for (mx, my, _mw, mh, lbl) in targets {
            let bx = mx + 48;
            let by = my + (mh - BADGE_H - 56).max(48);
            let w_lbl = to_wide_null(&lbl);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls_name.as_ptr(),
                w_lbl.as_ptr(),
                WS_POPUP,
                bx,
                by,
                BADGE_W,
                BADGE_H,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if !hwnd.is_null() {
                let rgn = CreateRoundRectRgn(0, 0, BADGE_W + 1, BADGE_H + 1, 24, 24);
                if !rgn.is_null() {
                    SetWindowRgn(hwnd, rgn, 0);
                }
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                UpdateWindow(hwnd);
                hwnds.push(hwnd);
            }
        }

        if let Some(&first) = hwnds.first() {
            SetTimer(first, 1, 2200, None);
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if IDENTIFY_SEQ.load(Ordering::SeqCst) != seq {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        for h in hwnds {
            DestroyWindow(h);
        }
        UnregisterClassW(cls_name.as_ptr(), hinst);
        DeleteObject(bg_br as _);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_enumerate_all_monitors_and_topology() {
        let mons = enumerate_monitors();
        let proj = detect_projection_mode(&mons);
        println!("LIVE_PROJECTION_MODE={proj}");
        for (i, m) in mons.iter().enumerate() {
            println!(
                "  MON[{}]: id={} name={} attached={} primary={} internal={} cloned={} pos=({},{}) {}x{}@{}Hz",
                i + 1,
                m.device_name,
                m.friendly_name,
                m.attached,
                m.is_primary,
                m.is_internal,
                m.is_cloned,
                m.pos_x,
                m.pos_y,
                m.width,
                m.height,
                m.current_hz
            );
        }
        if std::env::var_os("CI").is_none() {
            assert!(!mons.is_empty());
        }
    }
}
