// motor nativo rust de limpieza profunda, escaneo de los 4 tipos de restos y debloat uwp
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ};
use winreg::RegKey;
use crate::backend::hardware::{clean_ram_native, CREATE_NO_WINDOW};

#[derive(Debug, Clone)]
pub struct CleanupCategory {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub bytes: u64,
    pub files: usize,
    pub default_checked: bool,
}

#[derive(Debug, Clone)]
pub struct LeftoverItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub mb: f32,
    pub safe_default: bool,
}

#[derive(Debug, Clone)]
pub struct UwpApp {
    pub name: String,
    pub display_name: String,
    pub full_name: String,
    pub icon_path: Option<String>,
}

const PROTECTED_DIRS: &[&str] = &[
    "microsoft", "windows", "windowsapps", "modifiablewindowsapps", "common files",
    "package cache", "packages", "temp", "nvidia", "nvidia corporation", "amd", "intel",
    "realtek", "hp", "hewlett-packard", "omen", "vortexcorehub", "vortexcore hub",
    "dotnet", "internet explorer", "windows defender", "windows powershell",
    "windows security", "google", "mozilla", "bravesoftware", "opera", "discord",
    "steam", "epic", "epicgameslauncher", "riot games", "ea", "ubisoft", "spotify",
    "programs", "code", "cursor", "python", "node", "npm", "git", "github", "laragon",
    "obs-studio", "logitech", "lghub", "razer", "corsair", "crashdumps", "d3dscache",
    "webview2", "cef", "connecteddevicesplatform", "squirreltemp",
];

const SYSTEM_EXES: &[&str] = &[
    "svchost.exe", "rundll32.exe", "cmd.exe", "powershell.exe", "pwsh.exe",
    "msiexec.exe", "regsvr32.exe", "conhost.exe", "explorer.exe", "wscript.exe",
    "cscript.exe", "dllhost.exe", "services.exe", "schtasks.exe",
];

fn category_specs() -> Vec<(&'static str, &'static str, &'static str, Vec<PathBuf>, bool)> {
    let temp = env::var("TEMP").unwrap_or_else(|_| r"C:\Windows\Temp".into());
    let win = env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let local = env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_data = env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());

    vec![
        (
            "user_temp",
            "Temporales de usuario (%TEMP%)",
            "Archivos residuales de instaladores y apps cerradas.",
            vec![PathBuf::from(&temp)],
            true,
        ),
        (
            "win_temp",
            "Temporales del sistema (Windows\\Temp)",
            "Archivos temporales dejados por servicios de Windows.",
            vec![
                PathBuf::from(&win).join("Temp"),
                PathBuf::from(&win).join("SoftwareDistribution").join("Download"),
            ],
            true,
        ),
        (
            "dx_shader",
            "Caché de Shaders (DirectX / NVIDIA / AMD)",
            "Shaders compilados antiguos para eliminar tirones.",
            vec![
                PathBuf::from(&local).join("D3DSCache"),
                PathBuf::from(&local).join("NVIDIA").join("DXCache"),
                PathBuf::from(&local).join("NVIDIA").join("GLCache"),
                PathBuf::from(&local).join("AMD").join("DxCache"),
            ],
            true,
        ),
        (
            "prefetch",
            "Windows Prefetch",
            "Trazas de arranque de programas antiguos.",
            vec![PathBuf::from(&win).join("Prefetch")],
            true,
        ),
        (
            "delivery_opt",
            "Caché de Windows Update / Delivery Opt.",
            "Paquetes descargados ya instalados por Windows Update.",
            vec![
                PathBuf::from(&prog_data)
                    .join("Microsoft")
                    .join("Windows")
                    .join("DeliveryOptimization")
                    .join("Cache"),
            ],
            true,
        ),
        (
            "browser_cache",
            "Caché de navegadores ( sin tocar sesiones )",
            "Solo imágenes/scripts en caché de Edge, Chrome y Brave.",
            vec![
                PathBuf::from(&local).join(r"Microsoft\Edge\User Data\Default\Cache"),
                PathBuf::from(&local).join(r"Microsoft\Edge\User Data\Default\Code Cache"),
                PathBuf::from(&local).join(r"Google\Chrome\User Data\Default\Cache"),
                PathBuf::from(&local).join(r"Google\Chrome\User Data\Default\Code Cache"),
                PathBuf::from(&local).join(r"BraveSoftware\Brave-Browser\User Data\Default\Cache"),
            ],
            true,
        ),
    ]
}

fn dir_stats(p: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    if let Ok(rd) = fs::read_dir(p) {
        for ent in rd.flatten() {
            if let Ok(ft) = ent.file_type() {
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    let (b, f) = dir_stats(&ent.path());
                    bytes += b;
                    files += f;
                } else if ft.is_file() {
                    if let Ok(meta) = ent.metadata() {
                        bytes += meta.len();
                        files += 1;
                    }
                }
            }
        }
    }
    (bytes, files)
}

fn clean_dir_contents(p: &Path) -> (u64, usize) {
    let mut freed = 0u64;
    let mut removed = 0usize;
    if let Ok(rd) = fs::read_dir(p) {
        for ent in rd.flatten() {
            let path = ent.path();
            if let Ok(ft) = ent.file_type() {
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_file() {
                    let sz = ent.metadata().map(|m| m.len()).unwrap_or(0);
                    if fs::remove_file(&path).is_ok() {
                        freed += sz;
                        removed += 1;
                    }
                } else if ft.is_dir() {
                    let (b, f) = clean_dir_contents(&path);
                    freed += b;
                    removed += f;
                    let _ = fs::remove_dir(&path);
                }
            }
        }
    }
    (freed, removed)
}

pub fn scan_disk_categories() -> Vec<CleanupCategory> {
    let mut out = Vec::new();
    for (id, name, desc, paths, def_chk) in category_specs() {
        let mut bytes = 0u64;
        let mut files = 0usize;
        for p in paths {
            if p.is_dir() {
                let (b, f) = dir_stats(&p);
                bytes += b;
                files += f;
            }
        }
        out.push(CleanupCategory {
            id: id.into(),
            name: name.into(),
            desc: desc.into(),
            bytes,
            files,
            default_checked: def_chk,
        });
    }
    out
}

pub fn run_selected_cleanup(selected_ids: &HashSet<String>) -> (f32, usize) {
    let mut freed = 0u64;
    let mut count = 0usize;
    for (id, _, _, paths, _) in category_specs() {
        if !selected_ids.contains(id) {
            continue;
        }
        for p in paths {
            if p.is_dir() {
                let (b, f) = clean_dir_contents(&p);
                freed += b;
                count += f;
            }
        }
    }
    ((freed as f32) / 1_048_576.0, count)
}

fn prune_empty_tree(dir: &Path) -> usize {
    let mut removed = 0;
    if let Ok(rd) = fs::read_dir(dir) {
        for ent in rd.flatten() {
            if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                let sub = ent.path();
                removed += prune_empty_tree(&sub);
                if fs::read_dir(&sub).map(|mut i| i.next().is_none()).unwrap_or(false)
                    && fs::remove_dir(&sub).is_ok()
                {
                    removed += 1;
                }
            }
        }
    }
    removed
}

pub fn prune_empty_app_folders() -> usize {
    let roots = [
        env::var("LOCALAPPDATA").unwrap_or_default(),
        env::var("APPDATA").unwrap_or_default(),
        env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into()),
        env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()),
        env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into()),
    ];
    let mut removed = 0;
    for base in roots {
        if base.is_empty() {
            continue;
        }
        if let Ok(rd) = fs::read_dir(&base) {
            for ent in rd.flatten() {
                if !ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                    continue;
                }
                let nm = ent.file_name().to_string_lossy().to_lowercase();
                if nm.starts_with('.') || PROTECTED_DIRS.contains(&nm.as_str()) {
                    continue;
                }
                let p = ent.path();
                removed += prune_empty_tree(&p);
                if fs::read_dir(&p).map(|mut i| i.next().is_none()).unwrap_or(false)
                    && fs::remove_dir(&p).is_ok()
                {
                    removed += 1;
                }
            }
        }
    }
    removed
}

pub fn run_deep_refresh_native() -> String {
    let all_ids: HashSet<String> = category_specs().into_iter().map(|c| c.0.to_string()).collect();
    let (disk_mb, files) = run_selected_cleanup(&all_ids);
    let empty_dirs = prune_empty_app_folders();
    let _ = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let ram_mb = clean_ram_native();
    let _ = Command::new("dism.exe")
        .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();

    format!(
        "Limpieza completa: {disk_mb:.1} MB en disco ({files} arch.) · {empty_dirs} carpetas vacías · {ram_mb:.0} MB RAM liberados · DNS y WinSxS limpios"
    )
}

fn extract_local_exe(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let cand = if let Some(rest) = s.strip_prefix('"') {
        rest.split('"').next()?.trim()
    } else if let Some(idx) = s.to_lowercase().find(".exe") {
        s[..idx + 4].trim()
    } else {
        return None;
    };

    let bytes = cand.as_bytes();
    if bytes.len() < 7 || bytes[1] != b':' || (bytes[2] != b'\\' && bytes[2] != b'/') {
        return None;
    }
    if !cand.to_lowercase().ends_with(".exe") {
        return None;
    }
    let base = Path::new(cand).file_name()?.to_string_lossy().to_lowercase();
    if SYSTEM_EXES.contains(&base.as_str()) {
        return None;
    }
    let win_dir = env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
    if cand.to_lowercase().starts_with(&format!("{win_dir}\\")) {
        return None;
    }
    Some(cand.to_string())
}

pub fn scan_deep_leftovers_native() -> Vec<LeftoverItem> {
    let mut items = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // 1. tareas programadas muertas (fuera de \Microsoft\) + servicios win32 muertos
    let ps_tasks = "$ErrorActionPreference='SilentlyContinue'; \
                    Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\\Microsoft\\*' -and $_.State -ne 'Disabled' } | ForEach-Object { \
                      $a = $_.Actions | Select-Object -First 1; \
                      if ($a -and $a.Execute) { \"$($_.TaskPath)$($_.TaskName)|$($_.TaskName)|$($a.Execute)\" } \
                    }";
    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps_tasks])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let parts: Vec<&str> = line.trim().splitn(3, '|').collect();
            if parts.len() == 3 {
                if let Some(exe) = extract_local_exe(parts[2]) {
                    if !Path::new(&exe).exists() {
                        items.push(LeftoverItem {
                            id: format!("task:{}", parts[0]),
                            category: "Tarea / Servicio".into(),
                            title: format!("Tarea muerta: {}", parts[1]),
                            detail: format!("Apunta a archivo inexistente: {exe}"),
                            mb: 0.0,
                            safe_default: true,
                        });
                    }
                }
            }
        }
    }

    if let Ok(svcs) = hklm.open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services", KEY_READ) {
        for svc_name in svcs.enum_keys().flatten() {
            if let Ok(sk) = svcs.open_subkey_with_flags(&svc_name, KEY_READ) {
                let stype: u32 = sk.get_value("Type").unwrap_or(0);
                if stype != 16 && stype != 32 {
                    continue;
                }
                let img: String = sk.get_value("ImagePath").unwrap_or_default();
                if let Some(exe) = extract_local_exe(&img) {
                    if !Path::new(&exe).exists() {
                        items.push(LeftoverItem {
                            id: format!("svc:{svc_name}"),
                            category: "Tarea / Servicio".into(),
                            title: format!("Servicio huérfano: {svc_name}"),
                            detail: format!("Ejecutable inexistente: {exe}"),
                            mb: 0.0,
                            safe_default: true,
                        });
                    }
                }
            }
        }
    }

    // 2. drivers antiguos duplicados via pnputil
    let mut active_infs = HashSet::new();
    if let Ok(out) = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.InfName } | ForEach-Object { $_.InfName }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let t = line.trim().to_lowercase();
            if !t.is_empty() {
                active_infs.insert(t);
            }
        }
    }

    if let Ok(out) = Command::new("pnputil")
        .arg("/enum-drivers")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        let mut grouped: HashMap<String, Vec<(String, (u32, u32, u32, u32), String)>> = HashMap::new();
        for blk in txt.split("\r\n\r\n") {
            let mut pub_inf = String::new();
            let mut orig_inf = String::new();
            let mut ver_str = String::from("0.0.0.0");
            let mut ver_tup = (0u32, 0u32, 0u32, 0u32);
            for line in blk.lines() {
                if let Some((_, rhs)) = line.split_once(':') {
                    let val = rhs.trim().to_lowercase();
                    if val.starts_with("oem") && val.ends_with(".inf") && pub_inf.is_empty() {
                        pub_inf = val;
                    } else if val.ends_with(".inf") && !val.starts_with("oem") && orig_inf.is_empty() {
                        orig_inf = val;
                    } else {
                        for tok in rhs.split_whitespace() {
                            let nums: Vec<u32> = tok.split('.').filter_map(|n| n.parse().ok()).collect();
                            if nums.len() == 4 {
                                ver_tup = (nums[0], nums[1], nums[2], nums[3]);
                                ver_str = tok.to_string();
                            }
                        }
                    }
                }
            }
            if !pub_inf.is_empty() && !orig_inf.is_empty() {
                grouped.entry(orig_inf).or_default().push((pub_inf, ver_tup, ver_str));
            }
        }
        for (orig, mut vec_d) in grouped {
            if vec_d.len() < 2 {
                continue;
            }
            vec_d.sort_by(|a, b| b.1.cmp(&a.1));
            let newest_ver = vec_d[0].2.clone();
            for (pub_inf, _, v_s) in vec_d.into_iter().skip(1) {
                if active_infs.contains(&pub_inf) {
                    continue;
                }
                items.push(LeftoverItem {
                    id: format!("drv:{pub_inf}"),
                    category: "Driver antiguo".into(),
                    title: format!("Driver duplicado: {orig} ({v_s})"),
                    detail: format!("Paquete {pub_inf} reemplazado por v{newest_ver}"),
                    mb: 0.0,
                    safe_default: true,
                });
            }
        }
    }

    // 3. entradas muertas del registro (uninstall + app paths)
    let mut installed_tokens = HashSet::new();
    let reg_roots = [
        ("HKLM", HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        ("HKLM", HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        ("HKCU", HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (hname, hid, rpath) in reg_roots {
        let hive = RegKey::predef(hid);
        if let Ok(uk) = hive.open_subkey_with_flags(rpath, KEY_READ) {
            for sub in uk.enum_keys().flatten() {
                if let Ok(sk) = uk.open_subkey_with_flags(&sub, KEY_READ) {
                    let sys_comp: u32 = sk.get_value("SystemComponent").unwrap_or(0);
                    let dname: String = sk.get_value("DisplayName").unwrap_or_default();
                    if !dname.is_empty() {
                        installed_tokens.insert(dname.to_lowercase());
                    }
                    if sys_comp == 1 || dname.is_empty() {
                        continue;
                    }
                    let uninst: String = sk.get_value("UninstallString").unwrap_or_default();
                    let loc: String = sk.get_value("InstallLocation").unwrap_or_default();
                    let mut paths = Vec::new();
                    if let Some(e) = extract_local_exe(&uninst) {
                        paths.push(e);
                    }
                    let clean_loc = loc.trim().trim_matches('"').to_string();
                    if clean_loc.len() > 4 && clean_loc.as_bytes()[1] == b':' {
                        paths.push(clean_loc);
                    }
                    if !paths.is_empty() && paths.iter().all(|p| !Path::new(p).exists()) {
                        items.push(LeftoverItem {
                            id: format!("reg:{hname}\\{rpath}\\{sub}"),
                            category: "Registro".into(),
                            title: format!("Registro muerto: {dname}"),
                            detail: format!("Ruta inexistente: {}", paths[0]),
                            mb: 0.0,
                            safe_default: true,
                        });
                    }
                }
            }
        }
    }

    // 4. carpetas residuales no vacias sin ejecutables
    for env_pf in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(pf) = env::var(env_pf) {
            if let Ok(rd) = fs::read_dir(pf) {
                for ent in rd.flatten() {
                    installed_tokens.insert(ent.file_name().to_string_lossy().to_lowercase());
                }
            }
        }
    }

    for root_var in ["LOCALAPPDATA", "APPDATA", "ProgramData"] {
        let Ok(base) = env::var(root_var) else { continue };
        let Ok(rd) = fs::read_dir(&base) else { continue };
        for ent in rd.flatten() {
            if !ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            let low = name.to_lowercase();
            if low.starts_with('.') || PROTECTED_DIRS.contains(&low.as_str()) {
                continue;
            }
            if installed_tokens.iter().any(|tok| *tok == low || (low.len() >= 4 && tok.contains(&low))) {
                continue;
            }
            let p = ent.path();
            if folder_has_binaries(&p) {
                continue;
            }
            let (bytes, files) = dir_stats(&p);
            if files > 0 {
                items.push(LeftoverItem {
                    id: format!("dir:{}", p.display()),
                    category: "Carpeta residual".into(),
                    title: format!("Carpeta residual: {name}"),
                    detail: format!("{} ({files} archivos, sin ejecutables)", p.display()),
                    mb: (bytes as f32) / 1_048_576.0,
                    safe_default: false,
                });
            }
        }
    }

    items
}

fn folder_has_binaries(dir: &Path) -> bool {
    if let Ok(rd) = fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                if folder_has_binaries(&p) {
                    return true;
                }
            } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                let low = ext.to_lowercase();
                if matches!(low.as_str(), "exe" | "dll" | "sys" | "msi") {
                    return true;
                }
            }
        }
    }
    false
}

pub fn clean_selected_leftovers(ids: &HashSet<String>) -> (usize, usize) {
    let mut ok_count = 0usize;
    let mut fail_count = 0usize;

    for id in ids {
        let success = if let Some(tn) = id.strip_prefix("task:") {
            Command::new("schtasks")
                .args(["/Delete", "/TN", tn, "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if let Some(svc) = id.strip_prefix("svc:") {
            Command::new("sc.exe")
                .args(["delete", svc])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if let Some(inf) = id.strip_prefix("drv:") {
            Command::new("pnputil")
                .args(["/delete-driver", inf])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if let Some(reg_spec) = id.strip_prefix("reg:") {
            if let Some((hive_s, subkey)) = reg_spec.split_once('\\') {
                let hid = if hive_s == "HKLM" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
                RegKey::predef(hid)
                    .open_subkey_with_flags("", KEY_ALL_ACCESS)
                    .and_then(|root| root.delete_subkey_all(subkey))
                    .is_ok()
            } else {
                false
            }
        } else if let Some(dir_s) = id.strip_prefix("dir:") {
            fs::remove_dir_all(dir_s).is_ok()
        } else {
            false
        };

        if success {
            ok_count += 1;
        } else {
            fail_count += 1;
        }
    }
    (ok_count, fail_count)
}

fn clean_uwp_display_name(raw_name: &str) -> String {
    let short = raw_name
        .strip_prefix("Microsoft.")
        .or_else(|| raw_name.split('.').nth(1))
        .unwrap_or(raw_name);
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in short.chars() {
        if ch == '.' || ch == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        out.push(ch);
        prev_lower = ch.is_lowercase();
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        raw_name.to_string()
    } else {
        trimmed.to_string()
    }
}

fn find_uwp_icon_in_dir(install_dir: &str) -> Option<String> {
    let root = Path::new(install_dir);
    if !root.is_dir() {
        return None;
    }
    let assets = root.join("Assets");
    let search_dir = if assets.is_dir() { assets } else { root.to_path_buf() };
    let Ok(entries) = fs::read_dir(&search_dir) else {
        return None;
    };
    let mut best: Option<(i32, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("png") {
            continue;
        }
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if fname.contains("contrast-black") || fname.contains("contrast-white") || fname.contains("splash") {
            continue;
        }
        let mut score = 0;
        if fname.contains("44x44") || fname.contains("applist") {
            score += 40;
        } else if fname.contains("logo") || fname.contains("icon") {
            score += 25;
        } else if fname.contains("150x150") {
            score += 15;
        }
        if fname.contains("targetsize-48") || fname.contains("scale-200") {
            score += 15;
        } else if fname.contains("scale-100") || fname.contains("targetsize-32") {
            score += 10;
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, path));
        }
    }
    best.map(|(_, p)| p.to_string_lossy().to_string())
}

pub fn scan_uwp_bloat() -> Vec<UwpApp> {
    let protected = ["edge", "webview", "store", "calculator", "terminal", "photos", "nvidia", "realtek", "omen"];
    let ps = "$ErrorActionPreference='SilentlyContinue'; \
              Get-AppxPackage | Where-Object { -not $_.NonRemovable -and $_.SignatureKind -ne 'System' } | ForEach-Object { \"$($_.Name)|$($_.PackageFullName)|$($_.InstallLocation)\" }";
    let mut apps = Vec::new();
    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let parts: Vec<&str> = line.trim().splitn(3, '|').collect();
            if parts.len() >= 2 {
                let name = parts[0];
                let full = parts[1];
                let loc = parts.get(2).copied().unwrap_or("");
                let low = name.to_lowercase();
                if protected.iter().any(|p| low.contains(p)) {
                    continue;
                }
                let icon_path = if !loc.is_empty() {
                    find_uwp_icon_in_dir(loc)
                } else {
                    None
                };
                apps.push(UwpApp {
                    name: name.to_string(),
                    display_name: clean_uwp_display_name(name),
                    full_name: full.to_string(),
                    icon_path,
                });
            }
        }
    }
    apps.sort_by(|a, b| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()));
    apps
}

pub fn remove_uwp_bloat(full_names: &HashSet<String>) -> usize {
    let mut removed = 0;
    for pkg in full_names {
        let low = pkg.to_lowercase();
        if low.contains("edge") || low.contains("webview") || low.contains("store") {
            continue;
        }
        let ok = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("Remove-AppxPackage -Package '{}' -ErrorAction Stop", pkg.replace('\'', "")),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_local_exe_filters_system_and_parses() {
        assert_eq!(
            extract_local_exe(r#""D:\Games\OldLauncher\launcher.exe" --bg"#),
            Some(r"D:\Games\OldLauncher\launcher.exe".to_string())
        );
        assert_eq!(
            extract_local_exe(r"C:\Program Files\DeadApp\service.exe /run"),
            Some(r"C:\Program Files\DeadApp\service.exe".to_string())
        );
        assert_eq!(extract_local_exe(r"C:\Windows\System32\svchost.exe -k netsvcs"), None);
        assert_eq!(extract_local_exe("cmd.exe /c echo ok"), None);
    }
}
