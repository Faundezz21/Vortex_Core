// motor nativo de sensores, perfiles termicos, power overlay modern standby, bios hp y ram cleaner
use std::os::windows::process::CommandExt;
use std::process::Command;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::{CloseHandle, SYSTEMTIME};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default)]
pub struct DiskInfo {
    pub mount: String,
    pub name: String,
    pub used_gb: f32,
    pub total_gb: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ProcRam {
    pub name: String,
    pub pid: u32,
    pub mb: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ConnectedPeripheral {
    pub name: String,
    pub kind: String, // "headphone", "mouse", "keyboard", "gamepad"
    pub subtitle: String,
    pub battery_pct: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct BatteryHealthInfo {
    pub present: bool,
    pub design_capacity_mwh: u32,
    pub full_charged_capacity_mwh: u32,
    pub health_pct: f32,
    pub wear_pct: f32,
    pub cycle_count: Option<u32>,
    pub chemistry: String,
    pub manufacturer: String,
    pub voltage_mv: Option<u32>,
    pub rate_mw: Option<i32>,
    pub condition: String,
}

impl BatteryHealthInfo {
    pub fn full_charged_capacity_fmt(&self) -> String {
        format_thousands(self.full_charged_capacity_mwh)
    }

    pub fn design_capacity_fmt(&self) -> String {
        format_thousands(self.design_capacity_mwh)
    }
}

pub fn format_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn compute_battery_health_metrics(
    design_mwh: u32,
    full_mwh: u32,
    cycle_count: Option<u32>,
    chemistry: String,
    manufacturer: String,
    voltage_mv: Option<u32>,
    rate_mw: Option<i32>,
) -> BatteryHealthInfo {
    if design_mwh == 0 || full_mwh == 0 {
        return BatteryHealthInfo::default();
    }
    let ratio = ((full_mwh as f32 / design_mwh as f32) * 100.0).clamp(1.0, 100.0);
    let health_pct = (ratio * 10.0).round() / 10.0;
    let wear_pct = ((100.0 - health_pct).max(0.0) * 10.0).round() / 10.0;
    let condition = if health_pct >= 85.0 {
        "Excelente"
    } else if health_pct >= 75.0 {
        "Buena"
    } else if health_pct >= 60.0 {
        "Desgaste moderado"
    } else if health_pct >= 45.0 {
        "Desgaste alto"
    } else {
        "Reemplazo recomendado"
    };
    BatteryHealthInfo {
        present: true,
        design_capacity_mwh: design_mwh,
        full_charged_capacity_mwh: full_mwh,
        health_pct,
        wear_pct,
        cycle_count,
        chemistry,
        manufacturer,
        voltage_mv,
        rate_mw,
        condition: condition.to_string(),
    }
}

#[derive(Debug, Clone, Default)]
pub struct HardwareSnapshot {
    pub manufacturer: String,
    pub model: String,
    pub os_name: String,
    pub cpu_brand: String,
    pub gpu_name: String,
    pub cpu_usage: f32,
    pub cpu_freq_mhz: u64,
    pub cpu_temp: Option<f32>,
    pub core_count: usize,
    pub physical_cores: Option<usize>,
    pub per_core: Vec<f32>,
    pub process_count: usize,
    pub gpu_temp: Option<f32>,
    pub gpu_usage: Option<f32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_clock_mhz: Option<f32>,
    pub gpu_mem_clock_mhz: Option<f32>,
    pub gpu_vram_used_mb: Option<f32>,
    pub gpu_vram_total_mb: Option<f32>,
    pub gpu_fan_pct: Option<u32>,
    pub fan1_rpm: Option<u32>,
    pub fan2_rpm: Option<u32>,
    pub fan_mode: String,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_pct: f32,
    pub on_ac: Option<bool>,
    pub battery_pct: Option<u8>,
    pub net_iface: String,
    pub net_rx_kbs: f32,
    pub net_tx_kbs: f32,
    pub net_ping_ms: Option<u32>,
    pub health_score: u8,
    pub health_status: String,
    pub disks: Vec<DiskInfo>,
    pub top_procs: Vec<ProcRam>,
    pub usb_peripherals: Vec<ConnectedPeripheral>,
    pub battery_health: BatteryHealthInfo,
}

struct NvGpu {
    name: String,
    temp: f32,
    usage: f32,
    power: Option<f32>,
    mem_used: Option<f32>,
    mem_total: Option<f32>,
    fan: Option<u32>,
    clock: Option<f32>,
    mem_clock: Option<f32>,
}

pub fn read_smbios_names() -> (String, String) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(bios) = hklm.open_subkey_with_flags(r"HARDWARE\DESCRIPTION\System\BIOS", KEY_READ) {
        let mfg: String = bios.get_value("SystemManufacturer").unwrap_or_else(|_| "PC".into());
        let prod: String = bios.get_value("SystemProductName").unwrap_or_else(|_| "Gaming Rig".into());
        return (mfg.trim().to_string(), prod.trim().to_string());
    }
    ("PC".into(), "Windows".into())
}

pub fn is_hp_machine(mfg: &str, model: &str) -> bool {
    let combined = format!("{mfg} {model}").to_lowercase();
    combined.contains("hp")
        || combined.contains("hewlett")
        || combined.contains("omen")
        || combined.contains("victus")
}

pub fn local_hms() -> String {
    unsafe {
        let mut t: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
}

fn read_power() -> (Option<bool>, Option<u8>) {
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut s) == 0 {
            return (None, None);
        }
        let ac = match s.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        let pct = if (s.BatteryFlag & 128) != 0 || s.BatteryLifePercent > 100 {
            None
        } else {
            Some(s.BatteryLifePercent)
        };
        (ac, pct)
    }
}

fn query_nvidia_gpu() -> Option<NvGpu> {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,temperature.gpu,utilization.gpu,power.draw,memory.used,memory.total,fan.speed,clocks.gr,clocks.mem",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    let first = txt.lines().next()?.trim().to_string();
    let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
    if parts.len() < 6 {
        return None;
    }
    let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok());
    Some(NvGpu {
        name: parts[0].to_string(),
        temp: num(1)?,
        usage: num(2).unwrap_or(0.0),
        power: num(3),
        mem_used: num(4),
        mem_total: num(5),
        fan: num(6).map(|v| v as u32),
        clock: num(7),
        mem_clock: num(8),
    })
}

fn ensure_hp_script() -> Option<std::path::PathBuf> {
    let script = include_str!("../../../hp_fan_controller.ps1");
    let tmp = std::env::temp_dir().join("vortex_hp_fan_v8.ps1");
    if !tmp.exists() || std::fs::metadata(&tmp).map(|m| m.len() as usize != script.len()).unwrap_or(true) {
        std::fs::write(&tmp, script).ok()?;
    }
    Some(tmp)
}

pub fn query_hp_bios_sensors(mfg: &str, model: &str) -> (Option<f32>, Option<u32>, Option<u32>) {
    if is_hp_machine(mfg, model) {
        if let Some(tmp) = ensure_hp_script() {
            if let Ok(out) = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &tmp.to_string_lossy(),
                    "-Mode",
                    "query",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                let txt = String::from_utf8_lossy(&out.stdout);
                let mut ct = None;
                let mut f1 = None;
                let mut f2 = None;
                for part in txt.trim().split('|') {
                    if let Some((k, v)) = part.split_once('=') {
                        if let Ok(n) = v.trim().parse::<u32>() {
                            match k.trim() {
                                "CPU_TEMP" if (15..=115).contains(&n) => ct = Some(n as f32),
                                "FAN1_RPM" if n > 0 => f1 = Some(n),
                                "FAN2_RPM" if n > 0 => f2 = Some(n),
                                _ => {}
                            }
                        }
                    }
                }
                if ct.is_some() || f1.is_some() || f2.is_some() {
                    return (ct, f1, f2);
                }
            }
        }
    }
    (query_cpu_temp_wmi(), None, None)
}

pub fn set_hp_fan_mode(mfg: &str, model: &str, mode: &str) -> Result<(), String> {
    if !is_hp_machine(mfg, model) {
        return Err("Equipo no HP".into());
    }
    let Some(tmp) = ensure_hp_script() else {
        return Err("No se pudo preparar script HP".into());
    };
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &tmp.to_string_lossy(),
            "-Mode",
            mode,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if stdout.contains("OK:") {
        Ok(())
    } else if stdout.is_empty() {
        Err("BIOS HP no respondió".into())
    } else {
        Err(stdout)
    }
}

/// Activa el Power Mode Overlay real de Windows 10/11 Modern Standby via powrprof.dll.
pub fn set_windows_power_overlay(kind: &str) -> bool {
    // bytes little-endian exactos de los guids de overlay de windows
    let guid_le: [u8; 16] = match kind {
        "saver" => [
            0x77, 0xc7, 0x1c, 0x96, 0x47, 0x25, 0x9d, 0x4f, 0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b,
            0x8a, 0x7a,
        ],
        "high" => [
            0xb5, 0x4b, 0xd5, 0xde, 0xa0, 0x45, 0x42, 0x4f, 0x87, 0x37, 0x46, 0x34, 0x5c, 0x09,
            0xc2, 0x38,
        ],
        _ => [0u8; 16],
    };
    unsafe {
        let Ok(lib) = libloading::Library::new("powrprof.dll") else {
            return false;
        };
        let Ok(func) = lib.get::<unsafe extern "system" fn(*const [u8; 16]) -> u32>(
            b"PowerSetActiveOverlayScheme\0",
        ) else {
            return false;
        };
        func(&guid_le) == 0
    }
}

pub fn interpolate_fan_curve(temp_c: f32, curve: &[i32; 8]) -> i32 {
    const TEMPS: [f32; 8] = [40.0, 50.0, 60.0, 68.0, 75.0, 82.0, 88.0, 95.0];
    if temp_c <= TEMPS[0] {
        return curve[0];
    }
    if temp_c >= TEMPS[7] {
        return curve[7];
    }
    for i in 0..7 {
        if temp_c >= TEMPS[i] && temp_c <= TEMPS[i + 1] {
            let ratio = (temp_c - TEMPS[i]) / (TEMPS[i + 1] - TEMPS[i]).max(1.0);
            return (curve[i] as f32 + ratio * (curve[i + 1] - curve[i]) as f32).round() as i32;
        }
    }
    50
}

pub fn query_cpu_temp_wmi() -> Option<f32> {
    let ps = "$ErrorActionPreference='SilentlyContinue'; \
              $t = Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature | Select-Object -First 1 -ExpandProperty CurrentTemperature; \
              if (-not $t) { $k = Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation | Select-Object -First 1 -ExpandProperty HighPrecisionTemperature; if ($k) { $t = $k } }; \
              if ($t) { [math]::Round(($t / 10.0) - 273.15, 1) }";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().replace(',', ".");
    let val = s.parse::<f32>().ok()?;
    if (15.0..=115.0).contains(&val) {
        Some(val)
    } else {
        None
    }
}

pub fn collect_snapshot(
    sys: &mut System,
    disks: &mut Disks,
    nets: &mut Networks,
    mfg: &str,
    model: &str,
    os_name: &str,
    cached_cpu_temp: Option<f32>,
    fan1_rpm: Option<u32>,
    fan2_rpm: Option<u32>,
    fan_mode: &str,
) -> HardwareSnapshot {
    sys.refresh_cpu_all();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    disks.refresh(true);
    nets.refresh(true);

    let cpus = sys.cpus();
    let cpu_usage = sys.global_cpu_usage();
    let cpu_freq_mhz = cpus.first().map(|c| c.frequency()).unwrap_or(0);
    let cpu_brand = cpus
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "CPU".into());
    let per_core: Vec<f32> = cpus.iter().map(|c| c.cpu_usage()).collect();

    let ram_total_gb = (sys.total_memory() as f32) / 1_073_741_824.0;
    let ram_used_gb = (sys.used_memory() as f32) / 1_073_741_824.0;
    let ram_pct = if ram_total_gb > 0.0 {
        (ram_used_gb / ram_total_gb) * 100.0
    } else {
        0.0
    };

    let mut best_iface = String::from("Wi-Fi");
    let mut rx_bytes = 0u64;
    let mut tx_bytes = 0u64;
    for (name, data) in nets.iter() {
        let tot = data.received() + data.transmitted();
        if tot > 0 && tot >= rx_bytes + tx_bytes {
            best_iface = name.clone();
            rx_bytes = data.received();
            tx_bytes = data.transmitted();
        }
    }

    let mut disk_list = Vec::new();
    for d in disks.list() {
        let tot = (d.total_space() as f32) / 1_073_741_824.0;
        if tot < 5.0 {
            continue;
        }
        let avail = (d.available_space() as f32) / 1_073_741_824.0;
        disk_list.push(DiskInfo {
            mount: d.mount_point().to_string_lossy().to_string(),
            name: d.name().to_string_lossy().to_string(),
            used_gb: (tot - avail).max(0.0),
            total_gb: tot,
        });
    }

    let process_count = sys.processes().len();
    let mut procs: Vec<ProcRam> = sys
        .processes()
        .iter()
        .map(|(pid, p)| ProcRam {
            name: p.name().to_string_lossy().to_string(),
            pid: pid.as_u32(),
            mb: (p.memory() as f32) / 1_048_576.0,
        })
        .collect();
    procs.sort_by(|a, b| b.mb.partial_cmp(&a.mb).unwrap_or(std::cmp::Ordering::Equal));
    procs.truncate(8);

    let (on_ac, battery_pct) = read_power();

    let mut snap = HardwareSnapshot {
        manufacturer: mfg.to_string(),
        model: model.to_string(),
        os_name: os_name.to_string(),
        cpu_brand,
        gpu_name: String::from("GPU integrada"),
        cpu_usage,
        cpu_freq_mhz,
        cpu_temp: cached_cpu_temp,
        core_count: cpus.len(),
        physical_cores: sys.physical_core_count(),
        per_core,
        process_count,
        ram_used_gb,
        ram_total_gb,
        ram_pct,
        on_ac,
        battery_pct,
        net_iface: best_iface,
        net_rx_kbs: rx_bytes as f32 / 1024.0,
        net_tx_kbs: tx_bytes as f32 / 1024.0,
        disks: disk_list,
        top_procs: procs,
        fan1_rpm,
        fan2_rpm,
        fan_mode: fan_mode.to_string(),
        ..Default::default()
    };

    if let Some(g) = query_nvidia_gpu() {
        snap.gpu_name = g.name;
        snap.gpu_temp = Some(g.temp);
        snap.gpu_usage = Some(g.usage);
        snap.gpu_power_w = g.power;
        snap.gpu_vram_used_mb = g.mem_used;
        snap.gpu_vram_total_mb = g.mem_total;
        snap.gpu_fan_pct = g.fan;
        snap.gpu_clock_mhz = g.clock;
        snap.gpu_mem_clock_mhz = g.mem_clock;
    }

    // calculo de puntaje de salud (45..100) igual que power_manager.py
    let mut health: i32 = 100;
    let ct = snap.cpu_temp.unwrap_or(50.0);
    let gt = snap.gpu_temp.unwrap_or(45.0);
    if ct > 85.0 {
        health -= 25;
    } else if ct > 75.0 {
        health -= 12;
    } else if ct > 65.0 {
        health -= 5;
    }
    if gt > 80.0 {
        health -= 20;
    } else if gt > 70.0 {
        health -= 10;
    }
    if snap.ram_pct > 85.0 {
        health -= 15;
    } else if snap.ram_pct > 70.0 {
        health -= 5;
    }
    let hs = health.clamp(45, 100) as u8;
    snap.health_score = hs;
    snap.health_status = if hs >= 85 {
        "ÓPTIMO".into()
    } else if hs >= 70 {
        "MODERADO".into()
    } else {
        "ELEVADO".into()
    };

    snap
}

pub fn clean_ram_native() -> f32 {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let before = sys.used_memory();

    for (pid, _) in sys.processes() {
        let p = pid.as_u32();
        if p <= 4 {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, p);
            if !h.is_null() {
                let _ = K32EmptyWorkingSet(h);
                let _ = CloseHandle(h);
            }
        }
    }

    sys.refresh_memory();
    let after = sys.used_memory();
    if before > after {
        ((before - after) as f32) / 1_048_576.0
    } else {
        0.0
    }
}

fn run_powercfg(args: &[&str]) {
    let _ = Command::new("powercfg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

pub fn apply_profile_native(mfg: &str, model: &str, profile: &str) -> Result<(), String> {
    let (overlay_kind, scheme_guid, min_cpu, max_cpu, boost_mode, fan_mode) = match profile {
        "ECO" => ("saver", "a1841308-3541-4fab-bc81-f71556f20b4a", "5", "60", "0", "cool"),
        "SILENT" => ("balanced", "381b4222-f694-41f0-9685-ff5bb260df2e", "5", "80", "0", "auto"),
        "PERFORMANCE" => ("high", "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "100", "100", "2", "max"),
        _ => ("balanced", "381b4222-f694-41f0-9685-ff5bb260df2e", "5", "100", "2", "auto"),
    };

    set_windows_power_overlay(overlay_kind);

    let scheme_ok = Command::new("powercfg")
        .args(["/setactive", scheme_guid])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !scheme_ok {
        run_powercfg(&["/setactive", "381b4222-f694-41f0-9685-ff5bb260df2e"]);
    }

    for idx_cmd in ["/setacvalueindex", "/setdcvalueindex"] {
        run_powercfg(&[
            idx_cmd,
            "scheme_current",
            "54533251-82be-4824-96c1-47b60b740d00",
            "893dee8e-2bef-41e0-89c6-b55d0929964c",
            min_cpu,
        ]);
        run_powercfg(&[
            idx_cmd,
            "scheme_current",
            "54533251-82be-4824-96c1-47b60b740d00",
            "bc5038f7-23e0-4960-96da-33abaf5935ec",
            max_cpu,
        ]);
        run_powercfg(&[
            idx_cmd,
            "scheme_current",
            "54533251-82be-4824-96c1-47b60b740d00",
            "be337238-0d82-4146-a960-4f3749d470c7",
            boost_mode,
        ]);
    }
    run_powercfg(&["/setactive", "scheme_current"]);
    set_hp_fan_mode(mfg, model, fan_mode)
}

pub fn apply_manual_limits_native(spl: i32, fppt: i32, gpu_tgp: i32) {
    let cpu_pct = (50 + (((spl - 15) as f32 / 50.0) * 50.0).round() as i32).clamp(55, 100);
    let (overlay, boost) = if fppt < 42 {
        ("saver", "0")
    } else if fppt < 65 {
        ("balanced", "3")
    } else {
        ("high", "2")
    };
    set_windows_power_overlay(overlay);

    for idx_cmd in ["/setacvalueindex", "/setdcvalueindex"] {
        run_powercfg(&[
            idx_cmd,
            "scheme_current",
            "54533251-82be-4824-96c1-47b60b740d00",
            "bc5038f7-23e0-4960-96da-33abaf5935ec",
            &cpu_pct.to_string(),
        ]);
        run_powercfg(&[
            idx_cmd,
            "scheme_current",
            "54533251-82be-4824-96c1-47b60b740d00",
            "be337238-0d82-4146-a960-4f3749d470c7",
            boost,
        ]);
    }
    run_powercfg(&["/setactive", "scheme_current"]);

    let _ = Command::new("nvidia-smi")
        .args(["-pl", &gpu_tgp.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

pub fn apply_network_boost_native() -> bool {
    let a = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = Command::new("netsh")
        .args(["int", "tcp", "set", "global", "autotuninglevel=normal"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    a
}

// mide latencia real a internet (cloudflare 1.1.1.1:443) sin procesos externos
pub fn measure_internet_ping_ms() -> Option<u32> {
    let addr: std::net::SocketAddr = "1.1.1.1:443".parse().ok()?;
    let t0 = std::time::Instant::now();
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(750)).ok()?;
    Some((t0.elapsed().as_millis() as u32).max(1))
}

#[repr(C)]
struct WinGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct SpDeviceInterfaceData {
    cb_size: u32,
    interface_class_guid: WinGuid,
    flags: u32,
    reserved: usize,
}

#[repr(C)]
struct DevPropKey {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
    pid: u32,
}

const KEY_BT_BATTERY: DevPropKey = DevPropKey {
    data1: 0x104EA319,
    data2: 0x6EE2,
    data3: 0x4701,
    data4: [0xBD, 0x47, 0x8D, 0xDB, 0xF4, 0x25, 0xBB, 0xE5],
    pid: 2,
};
const KEY_FRIENDLY: DevPropKey = DevPropKey {
    data1: 0xA45C254E,
    data2: 0xDF1C,
    data3: 0x4EFD,
    data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    pid: 14,
};
const KEY_BUS_REPORTED_DESC: DevPropKey = DevPropKey {
    data1: 0x540B947E,
    data2: 0x8B40,
    data3: 0x45BC,
    data4: [0xA8, 0xA2, 0x6A, 0x0B, 0x89, 0x4C, 0xBD, 0xA2],
    pid: 4,
};
const KEY_CONTAINER: DevPropKey = DevPropKey {
    data1: 0x8C7ED206,
    data2: 0x3F8A,
    data3: 0x4827,
    data4: [0xB3, 0xAB, 0xAE, 0x9E, 0x1F, 0xAE, 0xFC, 0x6C],
    pid: 2,
};
const KEY_IS_CONN: DevPropKey = DevPropKey {
    data1: 0x83DA6326,
    data2: 0x97A6,
    data3: 0x4088,
    data4: [0x94, 0x53, 0xA1, 0x92, 0x3F, 0x57, 0x3B, 0x29],
    pid: 15,
};

// enumera rutas win32 de interfaces setupapi para una clase (bateria acpi o hid)
fn enumerate_device_interface_paths(class_guid: &WinGuid) -> Vec<Vec<u16>> {
    use std::ptr::{null, null_mut};
    const DIGCF_PRESENT: u32 = 0x02;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;

    unsafe {
        let Ok(setup) = libloading::Library::new("setupapi.dll") else {
            return Vec::new();
        };
        let Ok(get_devs) = setup.get::<unsafe extern "system" fn(
            *const WinGuid,
            *const u16,
            *mut core::ffi::c_void,
            u32,
        ) -> isize>(b"SetupDiGetClassDevsW\0") else {
            return Vec::new();
        };
        let Ok(enum_if) = setup.get::<unsafe extern "system" fn(
            isize,
            *mut core::ffi::c_void,
            *const WinGuid,
            u32,
            *mut SpDeviceInterfaceData,
        ) -> i32>(b"SetupDiEnumDeviceInterfaces\0") else {
            return Vec::new();
        };
        let Ok(get_detail) = setup.get::<unsafe extern "system" fn(
            isize,
            *mut SpDeviceInterfaceData,
            *mut u8,
            u32,
            *mut u32,
            *mut core::ffi::c_void,
        ) -> i32>(b"SetupDiGetDeviceInterfaceDetailW\0") else {
            return Vec::new();
        };
        let Ok(destroy) = setup
            .get::<unsafe extern "system" fn(isize) -> i32>(b"SetupDiDestroyDeviceInfoList\0")
        else {
            return Vec::new();
        };

        let h_info = get_devs(
            class_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if h_info == -1 || h_info == 0 {
            return Vec::new();
        }

        let mut paths = Vec::new();
        let detail_cb_size: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };

        for idx in 0..128u32 {
            let mut if_data = SpDeviceInterfaceData {
                cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                interface_class_guid: WinGuid {
                    data1: 0,
                    data2: 0,
                    data3: 0,
                    data4: [0; 8],
                },
                flags: 0,
                reserved: 0,
            };
            if enum_if(h_info, null_mut(), class_guid, idx, &mut if_data) == 0 {
                break;
            }
            let mut req_sz: u32 = 0;
            let _ = get_detail(h_info, &mut if_data, null_mut(), 0, &mut req_sz, null_mut());
            if !(8..=2048).contains(&req_sz) {
                continue;
            }
            let mut buf = vec![0u8; req_sz as usize + 4];
            buf[0..4].copy_from_slice(&detail_cb_size.to_le_bytes());
            if get_detail(
                h_info,
                &mut if_data,
                buf.as_mut_ptr(),
                req_sz,
                null_mut(),
                null_mut(),
            ) == 0
            {
                continue;
            }
            let u16s: Vec<u16> = buf[4..]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&c| c != 0)
                .chain(std::iter::once(0))
                .collect();
            if u16s.len() > 2 {
                paths.push(u16s);
            }
        }
        let _ = destroy(h_info);
        paths
    }
}

// consulta salud real de la bateria acpi directo al driver de bateria de windows (ioctl) con respaldo xml powercfg
pub fn read_acpi_battery_health() -> BatteryHealthInfo {
    if let Some(info) = query_acpi_battery_ioctl()
        && info.present
    {
        return info;
    }
    query_acpi_battery_xml_fallback().unwrap_or_default()
}

fn query_acpi_battery_ioctl() -> Option<BatteryHealthInfo> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const IOCTL_BATTERY_QUERY_TAG: u32 = 0x0029_4040;
    const IOCTL_BATTERY_QUERY_INFORMATION: u32 = 0x0029_4044;
    const IOCTL_BATTERY_QUERY_STATUS: u32 = 0x0029_404C;
    const BATTERY_SYSTEM_BATTERY: u32 = 0x8000_0000;

    #[repr(C)]
    struct BatteryQueryInformation {
        battery_tag: u32,
        information_level: i32,
        at_rate: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct BatteryInformation {
        capabilities: u32,
        technology: u8,
        reserved: [u8; 3],
        chemistry: [u8; 4],
        designed_capacity: u32,
        full_charged_capacity: u32,
        default_alert1: u32,
        default_alert2: u32,
        critical_bias: u32,
        cycle_count: u32,
    }

    #[repr(C)]
    struct BatteryWaitStatus {
        battery_tag: u32,
        timeout: u32,
        power_state: u32,
        low_capacity: u32,
        high_capacity: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct BatteryStatus {
        power_state: u32,
        capacity: u32,
        voltage: u32,
        rate: i32,
    }

    // GUID_DEVCLASS_BATTERY {72631E54-78A4-11D0-BCF7-00AA00B7B32A}
    let bat_guid = WinGuid {
        data1: 0x72631E54,
        data2: 0x78A4,
        data3: 0x11D0,
        data4: [0xBC, 0xF7, 0x00, 0xAA, 0x00, 0xB7, 0xB3, 0x2A],
    };

    for path in enumerate_device_interface_paths(&bat_guid) {
        unsafe {
            let mut h = CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                h = CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                );
            }
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                continue;
            }

            let wait_ms: u32 = 0;
            let mut tag: u32 = 0;
            let mut ret_bytes: u32 = 0;
            let ok_tag = DeviceIoControl(
                h,
                IOCTL_BATTERY_QUERY_TAG,
                (&wait_ms as *const u32).cast(),
                4,
                (&mut tag as *mut u32).cast(),
                4,
                &mut ret_bytes,
                null_mut(),
            );
            if ok_tag == 0 || tag == 0 {
                let _ = CloseHandle(h);
                continue;
            }

            let q_info = BatteryQueryInformation {
                battery_tag: tag,
                information_level: 0, // BatteryInformation
                at_rate: 0,
            };
            let mut b_info = BatteryInformation::default();
            let ok_info = DeviceIoControl(
                h,
                IOCTL_BATTERY_QUERY_INFORMATION,
                (&q_info as *const BatteryQueryInformation).cast(),
                std::mem::size_of::<BatteryQueryInformation>() as u32,
                (&mut b_info as *mut BatteryInformation).cast(),
                std::mem::size_of::<BatteryInformation>() as u32,
                &mut ret_bytes,
                null_mut(),
            );
            if ok_info == 0
                || (b_info.capabilities & BATTERY_SYSTEM_BATTERY) == 0
                || b_info.designed_capacity == 0
                || b_info.full_charged_capacity == 0
            {
                let _ = CloseHandle(h);
                continue;
            }

            let chem = String::from_utf8_lossy(&b_info.chemistry)
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_uppercase();

            // BatteryManufactureName = 6 (BatteryDeviceName = 4 devuelve "Primary")
            let q_mfg = BatteryQueryInformation {
                battery_tag: tag,
                information_level: 6,
                at_rate: 0,
            };
            let mut mfg_buf = [0u16; 128];
            let mut mfg = String::new();
            if DeviceIoControl(
                h,
                IOCTL_BATTERY_QUERY_INFORMATION,
                (&q_mfg as *const BatteryQueryInformation).cast(),
                std::mem::size_of::<BatteryQueryInformation>() as u32,
                mfg_buf.as_mut_ptr().cast(),
                (mfg_buf.len() * 2) as u32,
                &mut ret_bytes,
                null_mut(),
            ) != 0
                && ret_bytes >= 2
            {
                let len = (ret_bytes as usize / 2).min(mfg_buf.len());
                let end = mfg_buf[..len]
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(len);
                mfg = String::from_utf16_lossy(&mfg_buf[..end]).trim().to_string();
            }

            // voltaje (mV) y tasa electrica (mW) en tiempo real
            let w_status = BatteryWaitStatus {
                battery_tag: tag,
                timeout: 0,
                power_state: 0,
                low_capacity: 0,
                high_capacity: 0,
            };
            let mut b_status = BatteryStatus::default();
            let mut voltage_mv = None;
            let mut rate_mw = None;
            if DeviceIoControl(
                h,
                IOCTL_BATTERY_QUERY_STATUS,
                (&w_status as *const BatteryWaitStatus).cast(),
                std::mem::size_of::<BatteryWaitStatus>() as u32,
                (&mut b_status as *mut BatteryStatus).cast(),
                std::mem::size_of::<BatteryStatus>() as u32,
                &mut ret_bytes,
                null_mut(),
            ) != 0
            {
                if (3_000..=30_000).contains(&b_status.voltage) {
                    voltage_mv = Some(b_status.voltage);
                }
                if b_status.rate != i32::MIN && b_status.rate.abs() <= 250_000 {
                    rate_mw = Some(b_status.rate);
                }
            }
            let _ = CloseHandle(h);

            let cycles = if b_info.cycle_count > 0 && b_info.cycle_count < 20_000 {
                Some(b_info.cycle_count)
            } else {
                None
            };
            return Some(compute_battery_health_metrics(
                b_info.designed_capacity,
                b_info.full_charged_capacity,
                cycles,
                chem,
                mfg,
                voltage_mv,
                rate_mw,
            ));
        }
    }
    None
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let val = xml[start..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn query_acpi_battery_xml_fallback() -> Option<BatteryHealthInfo> {
    let tmp = std::env::temp_dir().join("vortex_bat_rs.xml");
    let _ = std::fs::remove_file(&tmp);
    let ok = Command::new("powercfg")
        .args([
            "/batteryreport",
            "/xml",
            "/output",
            &tmp.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let xml = std::fs::read_to_string(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    if !ok {
        return None;
    }
    let xml = xml?;
    let bat_sec_start = xml.find("<Batteries>")?;
    let bat_sec = &xml[bat_sec_start..];
    let design: u32 = extract_xml_tag(bat_sec, "DesignCapacity")?.parse().ok()?;
    let full: u32 = extract_xml_tag(bat_sec, "FullChargeCapacity")?.parse().ok()?;
    let cycles = extract_xml_tag(bat_sec, "CycleCount")
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&c| c > 0);
    let chem = extract_xml_tag(bat_sec, "Chemistry").unwrap_or_default();
    let mfg = extract_xml_tag(bat_sec, "Manufacturer").unwrap_or_default();
    Some(compute_battery_health_metrics(
        design, full, cycles, chem, mfg, None, None,
    ))
}

// extrae el % real de bateria de la respuesta hid race 0x06 0x82 del razer barracuda x 2.4 (en mV)
pub fn parse_razer_barracuda_battery(rep: &[u8]) -> Option<u8> {
    if rep.len() < 18 {
        return None;
    }
    if rep[0] != 0x01 || rep[1] != 0x80 || rep[13] != 0x06 || rep[14] != 0x82 || rep[15] != 0x00 {
        return None;
    }
    let mv = u16::from_le_bytes([rep[16], rep[17]]) as i32;
    if !(2500..=4500).contains(&mv) {
        return None;
    }
    let pct = (((mv - 3300) as f32 / 900.0) * 100.0).round() as i32;
    Some(pct.clamp(0, 100) as u8)
}

// consulta la bateria del razer barracuda x 2.4 ghz (vid_1532 pid_0552 col01) con cache de 16s y timeout asincrono
fn read_razer_barracuda_battery_cached() -> Option<u8> {
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    static CACHE: OnceLock<Mutex<Option<(Instant, Option<u8>)>>> = OnceLock::new();
    let mtx = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = mtx.lock()
        && let Some((at, val)) = *guard
        && at.elapsed() < Duration::from_secs(16)
    {
        return val;
    }

    // GUID_DEVINTERFACE_HID {4D1E55B2-F16F-11CF-88CB-001111000030}
    let hid_guid = WinGuid {
        data1: 0x4D1E55B2,
        data2: 0xF16F,
        data3: 0x11CF,
        data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
    };

    let target_path = enumerate_device_interface_paths(&hid_guid)
        .into_iter()
        .find(|w| {
            let s = String::from_utf16_lossy(&w[..w.len().saturating_sub(1)]).to_lowercase();
            s.contains("1532")
                && (s.contains("0552") || s.contains("0553"))
                && s.contains("col01")
        });

    let mut pct = None;
    if let Some(path) = target_path {
        unsafe {
            const GENERIC_RW: u32 = 0xC000_0000;
            const ERROR_IO_PENDING: u32 = 997;

            let h = CreateFileW(
                path.as_ptr(),
                GENERIC_RW,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if !h.is_null() && h != INVALID_HANDLE_VALUE {
                let xfer = |payload: &[u8]| -> Option<[u8; 64]> {
                    let mut wbuf = [0u8; 64];
                    let n = payload.len().min(64);
                    wbuf[..n].copy_from_slice(&payload[..n]);

                    let ev_w = CreateEventW(null(), 1, 0, null());
                    if ev_w.is_null() {
                        return None;
                    }
                    let mut ov_w: OVERLAPPED = std::mem::zeroed();
                    ov_w.hEvent = ev_w;
                    let mut written: u32 = 0;
                    let wok = WriteFile(h, wbuf.as_ptr(), 64, null_mut(), &mut ov_w);
                    if wok == 0 && GetLastError() == ERROR_IO_PENDING {
                        if WaitForSingleObject(ev_w, 240) != 0 {
                            let _ = CancelIo(h);
                            let _ = GetOverlappedResult(h, &ov_w, &mut written, 1);
                            let _ = CloseHandle(ev_w);
                            return None;
                        }
                        let _ = GetOverlappedResult(h, &ov_w, &mut written, 0);
                    }
                    let _ = CloseHandle(ev_w);

                    let mut rbuf = [0u8; 64];
                    let ev_r = CreateEventW(null(), 1, 0, null());
                    if ev_r.is_null() {
                        return None;
                    }
                    let mut ov_r: OVERLAPPED = std::mem::zeroed();
                    ov_r.hEvent = ev_r;
                    let mut got: u32 = 0;
                    let rok = ReadFile(h, rbuf.as_mut_ptr(), 64, null_mut(), &mut ov_r);
                    if rok == 0 && GetLastError() != ERROR_IO_PENDING {
                        let _ = CloseHandle(ev_r);
                        return None;
                    }
                    if WaitForSingleObject(ev_r, 320) != 0 {
                        let _ = CancelIo(h);
                        let _ = GetOverlappedResult(h, &ov_r, &mut got, 1);
                        let _ = CloseHandle(ev_r);
                        return None;
                    }
                    let ok_res = GetOverlappedResult(h, &ov_r, &mut got, 0);
                    let _ = CloseHandle(ev_r);
                    if ok_res != 0 && got >= 4 {
                        Some(rbuf)
                    } else {
                        None
                    }
                };

                if let Some(hs) = xfer(&[0x01, 0x40])
                    && hs[0] == 0x01
                    && hs[1] == 0x40
                {
                    let _ = xfer(&[0x01, 0x80, 0x07, 0x50, 0x41, 0x0E, 0x01, 0x02, 0xE1, 0x01]);
                    if let Some(bat) =
                        xfer(&[0x01, 0x80, 0x07, 0x50, 0x41, 0x06, 0x02, 0x01, 0x00, 0x31])
                    {
                        pct = parse_razer_barracuda_battery(&bat);
                    }
                    let _ = xfer(&[0x01, 0x80, 0x07, 0x50, 0x41, 0x0E, 0x03, 0x02, 0xE1, 0x00]);
                }
                let _ = CloseHandle(h);
            }
        }
    }

    if let Ok(mut guard) = mtx.lock() {
        *guard = Some((Instant::now(), pct));
    }
    pct
}

fn format_guid_bytes_canonical(g: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([g[0], g[1], g[2], g[3]]);
    let d2 = u16::from_le_bytes([g[4], g[5]]);
    let d3 = u16::from_le_bytes([g[6], g[7]]);
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]
    )
}

// lee propiedades devpkey string utf-16 de un devnode cfgmgr32
unsafe fn read_devnode_string(
    get_prop: unsafe extern "system" fn(
        u32,
        *const DevPropKey,
        *mut u32,
        *mut u8,
        *mut u32,
        u32,
    ) -> u32,
    node: u32,
    key: &DevPropKey,
) -> Option<String> {
    use std::ptr::null_mut;
    let mut ptype: u32 = 0;
    let mut nsz: u32 = 0;
    unsafe {
        let _ = get_prop(node, key, &mut ptype, null_mut(), &mut nsz, 0);
        if !(4..=512).contains(&nsz) {
            return None;
        }
        let mut raw = vec![0u8; nsz as usize];
        if get_prop(node, key, &mut ptype, raw.as_mut_ptr(), &mut nsz, 0) != 0 || ptype != 0x12 {
            return None;
        }
        let u16s: Vec<u16> = raw
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        let s = String::from_utf16_lossy(&u16s).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

// detecta perifericos bluetooth + usb/2.4ghz agrupando interfaces usb y hid por container id en una sola pasada
pub fn read_connected_usb_peripherals() -> Vec<ConnectedPeripheral> {
    use std::collections::{BTreeMap, BTreeSet};
    use std::ptr::null;

    const CM_GETIDLIST_FILTER_PRESENT: u32 = 0x0000_0100;
    const KEY_DEV_DESC: DevPropKey = DevPropKey {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
        pid: 2,
    };
    const KEY_DEV_CLASS: DevPropKey = DevPropKey {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
        pid: 9,
    };
    const KEY_MANUFACTURER: DevPropKey = DevPropKey {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
        pid: 13,
    };

    #[derive(Default)]
    struct UsbGroup {
        has_usb_root: bool,
        vid_pid: String,
        classes: BTreeSet<String>,
        hid_names: Vec<String>,
        friendly: Option<String>,
        bus_desc: Option<String>,
        manufacturer: Option<String>,
        battery_pct: Option<u8>,
    }

    let mut groups: BTreeMap<String, UsbGroup> = BTreeMap::new();

    unsafe {
        if let Ok(cfg) = libloading::Library::new("cfgmgr32.dll")
            && let (Ok(get_sz), Ok(get_list), Ok(locate), Ok(get_status), Ok(get_prop)) = (
                cfg.get::<unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32>(
                    b"CM_Get_Device_ID_List_SizeW\0",
                ),
                cfg.get::<unsafe extern "system" fn(*const u16, *mut u16, u32, u32) -> u32>(
                    b"CM_Get_Device_ID_ListW\0",
                ),
                cfg.get::<unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32>(
                    b"CM_Locate_DevNodeW\0",
                ),
                cfg.get::<unsafe extern "system" fn(*mut u32, *mut u32, u32, u32) -> u32>(
                    b"CM_Get_DevNode_Status\0",
                ),
                cfg.get::<unsafe extern "system" fn(
                    u32,
                    *const DevPropKey,
                    *mut u32,
                    *mut u8,
                    *mut u32,
                    u32,
                ) -> u32>(b"CM_Get_DevNode_PropertyW\0"),
            )
        {
            let mut list_sz: u32 = 0;
            if get_sz(&mut list_sz, null(), CM_GETIDLIST_FILTER_PRESENT) == 0 && list_sz > 0 {
                let mut buf = vec![0u16; list_sz as usize];
                if get_list(null(), buf.as_mut_ptr(), list_sz, CM_GETIDLIST_FILTER_PRESENT) == 0 {
                    for slice in buf.split(|&c| c == 0) {
                        if slice.is_empty() {
                            continue;
                        }
                        let dev_id = String::from_utf16_lossy(slice);
                        let up = dev_id.to_uppercase();
                        if !(up.starts_with("USB\\VID_") || up.starts_with("HID\\VID_")) {
                            continue;
                        }
                        // omitir dualsense porque tiene su propia tarjeta dedicada con hid 0x31
                        if up.contains("VID_054C") {
                            continue;
                        }
                        let wide: Vec<u16> =
                            slice.iter().copied().chain(std::iter::once(0)).collect();
                        let mut node: u32 = 0;
                        if locate(&mut node, wide.as_ptr(), 0) != 0 || node == 0 {
                            continue;
                        }
                        let mut st_flags: u32 = 0;
                        let mut prob: u32 = 0;
                        if get_status(&mut st_flags, &mut prob, node, 0) != 0
                            || (st_flags & 0x08) == 0
                        {
                            continue;
                        }

                        let mut ptype: u32 = 0;
                        let mut gbuf = [0u8; 16];
                        let mut gsz: u32 = 16;
                        if get_prop(
                            node,
                            &KEY_CONTAINER,
                            &mut ptype,
                            gbuf.as_mut_ptr(),
                            &mut gsz,
                            0,
                        ) != 0
                            || gsz != 16
                        {
                            continue;
                        }
                        let cid = format_guid_bytes_canonical(&gbuf);
                        if cid == "00000000-0000-0000-ffff-ffffffffffff" {
                            continue;
                        }

                        let grp = groups.entry(cid).or_default();
                        if let Some(cls) = read_devnode_string(*get_prop, node, &KEY_DEV_CLASS) {
                            grp.classes.insert(cls.to_lowercase());
                        }
                        if up.starts_with("HID\\")
                            && let Some(hd) = read_devnode_string(*get_prop, node, &KEY_DEV_DESC)
                        {
                            grp.hid_names.push(hd.to_lowercase());
                        }

                        let mut bat_sz: u32 = 4;
                        let mut bat_buf = [0u8; 4];
                        if get_prop(
                            node,
                            &KEY_BT_BATTERY,
                            &mut ptype,
                            bat_buf.as_mut_ptr(),
                            &mut bat_sz,
                            0,
                        ) == 0
                            && bat_sz > 0
                            && bat_buf[0] <= 100
                        {
                            let b = bat_buf[0];
                            grp.battery_pct = Some(grp.battery_pct.map_or(b, |p| p.max(b)));
                        }

                        // nodo raiz del dispositivo usb fisico (sin &MI_)
                        if up.starts_with("USB\\VID_") && !up.contains("&MI_") {
                            grp.has_usb_root = true;
                            grp.vid_pid = up.clone();
                            grp.friendly = read_devnode_string(*get_prop, node, &KEY_FRIENDLY);
                            grp.bus_desc =
                                read_devnode_string(*get_prop, node, &KEY_BUS_REPORTED_DESC);
                            grp.manufacturer =
                                read_devnode_string(*get_prop, node, &KEY_MANUFACTURER);
                        }
                    }
                }
            }
        }
    }

    let generic_names = [
        "",
        "usb device",
        "usb composite device",
        "dispositivo compuesto usb",
        "usb input device",
        "dispositivo de entrada usb",
        "usb receiver",
        "usb keyboard",
        "usb mouse",
        "usb audio device",
        "dispositivo de audio usb",
        "hid keyboard device",
        "hid-compliant mouse",
        "mouse compatible con hid",
        "teclado hid",
    ];

    let mut out: Vec<ConnectedPeripheral> = read_bluetooth_peripherals_with_battery();

    for grp in groups.into_values() {
        if !grp.has_usb_root {
            continue;
        }
        let hid_joined = grp.hid_names.join(" ");
        let is_razer_barracuda = grp.vid_pid.contains("VID_1532")
            && (grp.vid_pid.contains("PID_0552") || grp.vid_pid.contains("PID_0553"));

        let kind = if grp.classes.contains("xnacomposite")
            || grp.classes.contains("xboxcomposite")
            || hid_joined.contains("game controller")
            || hid_joined.contains("de juego")
        {
            "gamepad"
        } else if is_razer_barracuda
            || grp.classes.contains("media")
            || grp.classes.contains("audioendpoint")
        {
            "headphone"
        } else if grp.classes.contains("mouse") {
            "mouse"
        } else if grp.classes.contains("keyboard") {
            "keyboard"
        } else {
            continue;
        };

        let raw_base = grp
            .friendly
            .as_deref()
            .map(str::trim)
            .filter(|s| !generic_names.contains(&s.to_lowercase().as_str()))
            .or_else(|| {
                grp.bus_desc
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !generic_names.contains(&s.to_lowercase().as_str()))
            });

        let name = match raw_base {
            Some(base) => {
                if let Some(mfg) = grp.manufacturer.as_deref().map(str::trim) {
                    let mlow = mfg.to_lowercase();
                    let generic_mfg = mlow.is_empty()
                        || mlow.starts_with('(')
                        || mlow.starts_with("microsoft")
                        || mlow.starts_with("generic")
                        || mlow.starts_with("genérico");
                    if !generic_mfg && !base.to_lowercase().contains(&mlow) {
                        format!("{mfg} {base}")
                    } else {
                        base.to_string()
                    }
                } else {
                    base.to_string()
                }
            }
            None => match kind {
                "gamepad" => String::from("Mando USB"),
                "headphone" => String::from("Auriculares USB"),
                "mouse" => String::from("Mouse USB"),
                _ => String::from("Teclado USB"),
            },
        };

        let nlow = name.to_lowercase();
        let wireless = is_razer_barracuda
            || [
                "2.4",
                "wireless",
                "inalámbric",
                "receiver",
                "receptor",
                "lightspeed",
                "unifying",
                "dongle",
                "hyperspeed",
            ]
            .iter()
            .any(|w| nlow.contains(w));

        let mut bat = grp.battery_pct;
        if bat.is_none() && is_razer_barracuda {
            bat = read_razer_barracuda_battery_cached();
        }
        let subtitle = match (wireless, bat) {
            (true, Some(b)) => format!("Inalámbrico 2.4 GHz · Batería {b}%"),
            (true, None) => String::from("Inalámbrico 2.4 GHz (receptor USB)"),
            (false, Some(b)) => format!("Conectado por USB · Batería {b}%"),
            (false, None) => String::from("Conectado por USB"),
        };
        out.push(ConnectedPeripheral {
            name,
            kind: kind.to_string(),
            subtitle,
            battery_pct: bat,
        });
    }

    let prio = |k: &str| -> u8 {
        match k {
            "headphone" => 0,
            "gamepad" => 1,
            "mouse" => 2,
            _ => 3,
        }
    };
    out.sort_by(|a, b| {
        b.battery_pct
            .is_some()
            .cmp(&a.battery_pct.is_some())
            .then_with(|| prio(&a.kind).cmp(&prio(&b.kind)))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out.truncate(6);
    out
}

pub fn clean_bt_device_name(raw: &str) -> String {
    let mut n = raw.trim().to_string();
    for suf in [
        " hands-free ag audio",
        " hands-free ag",
        " hands-free",
        " avrcp transport",
        " transporte avrcp",
        " stereo",
        " audio",
        " (le)",
        " le",
    ] {
        if n.to_lowercase().ends_with(suf) {
            let new_len = n.len().saturating_sub(suf.len());
            n.truncate(new_len);
            n = n.trim().to_string();
        }
    }
    n
}

pub fn is_bt_service_junk_name(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    if low.len() < 2 || low.starts_with('@') {
        return true;
    }
    let exact_junk = [
        "jl_spp",
        "spp",
        "rfcomm",
        "flow",
        "flow15",
        "lyra",
        "sms/mms",
        "avrcp",
        "transporte avrcp",
        "avrcp transport",
        "hands-free",
        "hands-free ag",
        "headset",
        "gatt",
        "generic attribute",
        "generic access",
        "device information",
        "battery service",
        "wireless iap",
        "bluetooth le generic attribute service",
    ];
    if exact_junk.contains(&low.as_str()) {
        return true;
    }
    low.contains("enumerator")
        || low.contains("service discovery")
        || low.contains("transporte avrcp")
        || low.contains("personal area network")
}

// lee auriculares y perifericos bluetooth agrupando todos los nodos del contenedor fisico antes de filtrar
fn read_bluetooth_peripherals_with_battery() -> Vec<ConnectedPeripheral> {
    use std::collections::BTreeMap;
    use std::ptr::null;

    const CM_GETIDLIST_FILTER_PRESENT: u32 = 0x0000_0100;

    #[derive(Default)]
    struct BtCont {
        root_name: Option<String>,
        fallback_name: Option<String>,
        battery_pct: Option<u8>,
        any_conn_true: bool,
        root_conn: Option<bool>,
        has_dev_root: bool,
        is_phone: bool,
    }

    unsafe {
        let Ok(cfg) = libloading::Library::new("cfgmgr32.dll") else {
            return Vec::new();
        };
        let Ok(get_sz) = cfg
            .get::<unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32>(
                b"CM_Get_Device_ID_List_SizeW\0",
            )
        else {
            return Vec::new();
        };
        let Ok(get_list) = cfg
            .get::<unsafe extern "system" fn(*const u16, *mut u16, u32, u32) -> u32>(
                b"CM_Get_Device_ID_ListW\0",
            )
        else {
            return Vec::new();
        };
        let Ok(locate) = cfg
            .get::<unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32>(
                b"CM_Locate_DevNodeW\0",
            )
        else {
            return Vec::new();
        };
        let Ok(get_status) = cfg
            .get::<unsafe extern "system" fn(*mut u32, *mut u32, u32, u32) -> u32>(
                b"CM_Get_DevNode_Status\0",
            )
        else {
            return Vec::new();
        };
        let Ok(get_prop) = cfg.get::<unsafe extern "system" fn(
            u32,
            *const DevPropKey,
            *mut u32,
            *mut u8,
            *mut u32,
            u32,
        ) -> u32>(b"CM_Get_DevNode_PropertyW\0") else {
            return Vec::new();
        };

        let mut list_sz: u32 = 0;
        if get_sz(&mut list_sz, null(), CM_GETIDLIST_FILTER_PRESENT) != 0 || list_sz == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u16; list_sz as usize];
        if get_list(null(), buf.as_mut_ptr(), list_sz, CM_GETIDLIST_FILTER_PRESENT) != 0 {
            return Vec::new();
        }

        let mut by_cid: BTreeMap<String, BtCont> = BTreeMap::new();

        for slice in buf.split(|&c| c == 0) {
            if slice.is_empty() {
                continue;
            }
            let dev_id = String::from_utf16_lossy(slice);
            let up = dev_id.to_uppercase();
            if !(up.starts_with("BTHENUM\\")
                || up.starts_with("BTHLE\\")
                || up.starts_with("BTHLEDEVICE\\")
                || up.starts_with("BTHHFENUM\\"))
            {
                continue;
            }

            let wide: Vec<u16> = slice.iter().copied().chain(std::iter::once(0)).collect();
            let mut node: u32 = 0;
            if locate(&mut node, wide.as_ptr(), 0) != 0 || node == 0 {
                continue;
            }
            let mut st_flags: u32 = 0;
            let mut prob: u32 = 0;
            if get_status(&mut st_flags, &mut prob, node, 0) != 0 || (st_flags & 0x08) == 0 {
                continue;
            }

            let mut ptype: u32 = 0;
            let mut gbuf = [0u8; 16];
            let mut gsz: u32 = 16;
            let cid_key =
                if get_prop(node, &KEY_CONTAINER, &mut ptype, gbuf.as_mut_ptr(), &mut gsz, 0) == 0
                    && gsz == 16
                {
                    format_guid_bytes_canonical(&gbuf)
                } else {
                    continue;
                };

            let cont = by_cid.entry(cid_key).or_default();

            // perfiles pbap / map / nap identifican un telefono movil emparejado, no auriculares
            if up.contains("{0000112F-")
                || up.contains("{00001132-")
                || up.contains("{00001116-")
                || up.contains("{00001105-")
            {
                cont.is_phone = true;
            }

            let is_dev_root = up.starts_with("BTHENUM\\DEV_") || up.starts_with("BTHLE\\DEV_");
            if is_dev_root {
                cont.has_dev_root = true;
            }

            // leer IsConnected sin descartar nodos hijos hfp que traen la bateria con IsConn=false
            let mut psz: u32 = 4;
            let mut bbuf = [0u8; 4];
            if get_prop(node, &KEY_IS_CONN, &mut ptype, bbuf.as_mut_ptr(), &mut psz, 0) == 0
                && psz > 0
            {
                let is_c = bbuf[0] != 0;
                if is_c {
                    cont.any_conn_true = true;
                }
                if is_dev_root {
                    cont.root_conn = Some(is_c);
                }
            }

            if let Some(raw_name) = read_devnode_string(*get_prop, node, &KEY_FRIENDLY) {
                let cleaned = clean_bt_device_name(&raw_name);
                if !is_bt_service_junk_name(&cleaned) {
                    if is_dev_root {
                        cont.root_name = Some(cleaned);
                    } else if cont.fallback_name.is_none() {
                        cont.fallback_name = Some(cleaned);
                    }
                }
            }

            // bateria bluetooth 0..=100 (en redmi buds 6 active vive en el nodo hijo hands-free ag 0000111e)
            let mut bat_sz: u32 = 4;
            let mut bat_buf = [0u8; 4];
            if get_prop(
                node,
                &KEY_BT_BATTERY,
                &mut ptype,
                bat_buf.as_mut_ptr(),
                &mut bat_sz,
                0,
            ) == 0
                && bat_sz > 0
                && bat_buf[0] <= 100
            {
                let b = bat_buf[0];
                cont.battery_pct = Some(cont.battery_pct.map_or(b, |prev| prev.max(b)));
            }
        }

        let mut res = Vec::new();
        for cont in by_cid.into_values() {
            if cont.is_phone {
                continue;
            }
            // esta conectado si cualquier nodo reporta IsConnected=true o si el nodo raiz DEV_ esta activo sin IsConnected=false
            let connected =
                cont.any_conn_true || (cont.has_dev_root && cont.root_conn != Some(false));
            if !connected {
                continue;
            }
            let Some(name) = cont.root_name.or(cont.fallback_name) else {
                continue;
            };
            let low = name.to_lowercase();
            if low.contains("wireless controller") || low.contains("dualsense") {
                continue;
            }
            let kind = if low.contains("mouse") || low.contains("mx ") {
                "mouse"
            } else if low.contains("key") || low.contains("teclado") {
                "keyboard"
            } else {
                "headphone"
            };
            let subtitle = match cont.battery_pct {
                Some(b) => format!("Bluetooth conectado · Batería {b}%"),
                None => String::from("Conectado por Bluetooth"),
            };
            res.push(ConnectedPeripheral {
                name,
                kind: kind.to_string(),
                subtitle,
                battery_pct: cont.battery_pct,
            });
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acpi_battery_health_computes_wear_and_formats_thousands() {
        let bh = compute_battery_health_metrics(
            70_070,
            30_661,
            Some(67),
            "LION".into(),
            "HP".into(),
            Some(12_840),
            Some(0),
        );
        assert!(bh.present);
        assert!((bh.health_pct - 43.8).abs() < 0.15);
        assert!((bh.wear_pct - 56.2).abs() < 0.15);
        assert_eq!(bh.full_charged_capacity_fmt(), "30.661");
        assert_eq!(bh.design_capacity_fmt(), "70.070");
        assert_eq!(bh.cycle_count, Some(67));
        assert_eq!(bh.condition, "Reemplazo recomendado");
    }

    #[test]
    fn razer_barracuda_race_packet_parses_mv_to_pct() {
        let mut pkt = [0u8; 64];
        pkt[0] = 0x01;
        pkt[1] = 0x80;
        pkt[13] = 0x06;
        pkt[14] = 0x82;
        pkt[15] = 0x00;
        // 3930 mV -> (3930 - 3300) / 900 = 70%
        let mv: u16 = 3930;
        pkt[16..18].copy_from_slice(&mv.to_le_bytes());
        assert_eq!(parse_razer_barracuda_battery(&pkt), Some(70));
    }

    #[test]
    fn bt_names_strip_hfp_and_reject_service_junk() {
        assert_eq!(
            clean_bt_device_name("Redmi Buds 6 Active Hands-Free AG"),
            "Redmi Buds 6 Active"
        );
        assert!(is_bt_service_junk_name("JL_SPP"));
        assert!(is_bt_service_junk_name("SMS/MMS"));
        assert!(!is_bt_service_junk_name("Redmi Buds 6 Active"));
    }

    #[test]
    fn live_acpi_and_peripherals_probe() {
        let bh = read_acpi_battery_health();
        println!("LIVE_ACPI_BATTERY={bh:?}");
        let periphs = read_connected_usb_peripherals();
        println!("LIVE_PERIPHERALS={periphs:?}");
    }
}
