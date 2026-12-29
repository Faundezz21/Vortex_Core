<p align="center">
  <img src="docs/logo.svg" alt="Logo oficial de VortexCore Hub" width="84" height="84" />
</p>

<h1 align="center">VortexCore Hub</h1>

<p align="center">
  <a href="https://www.microsoft.com/windows"><img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square&logo=windows" alt="Platform" /></a>
  <img src="https://img.shields.io/badge/Rust-OpenGL%20Nativo-f74c00?style=flat-square&logo=rust" alt="Rust" />
  <a href="https://github.com/Faundezz21/Vortex_Core/releases/latest"><img src="https://img.shields.io/badge/Release-v8.0.0-22d3ee?style=flat-square" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2ea043?style=flat-square" alt="License" /></a>
</p>

<p align="center">
  Suite nativa de telemetría, control térmico, gestión multi-monitor, audio WASAPI y estudio de mandos DualSense/Xbox para Windows 10/11 escrita en <b>100% Rust puro (OpenGL + Win32)</b>, sin WebView2, sin Python y sin procesos secundarios pesados.
</p>

<p align="center">
  <b>Desarrollado por <a href="https://github.com/Faundezz21">Faundezz21</a></b>
</p>

---

## Stack tecnológico

- **Motor y UI:** Rust 2024 (`eframe` / `egui` OpenGL nativo, `image`, `sysinfo`, `crc32fast`, `libloading`, `winreg`, `windres` para icono y recursos)
- **APIs de Windows:** `windows` & `windows-sys` (Win32, DWM `LWA_ALPHA`, GDI, `DeviceIoControl` ACPI, `ChangeDisplaySettingsExW` / CCD `QueryDisplayConfig`, Core Audio WASAPI + `IPolicyConfig`, GSMTC WinRT, `powrprof.dll`, `cfgmgr32.dll`, HID, `schtasks`)
- **Control térmico HP:** WMI BIOS (`hpqBIntM`) + `nvidia-smi` + `powercfg`
- **Overlay FPS / Mando:** PresentMon 2.6.0 ETW embebido (`tools/PresentMon.exe`) + puente ViGEm (`tools/ViGEmClient.dll`) + `vortex.rc` / `build.rs`

---

## Capturas de pantalla

<p align="center">
  <img src="docs/captura-inicio.png" alt="Inicio de VortexCore Hub" width="100%" />
</p>

<p align="center">
  <img src="docs/captura-mando.png" alt="Estudio interactivo DualSense y Xbox" width="100%" />
</p>

<p align="center">
  <img src="docs/captura-pantalla.png" alt="Gestión multi-monitor, Hz y proyección" width="100%" />
</p>

---

## Funciones principales

- **Inicio y Modo Manual:** telemetría en vivo de CPU, GPU, núcleos, RAM, discos, red y periféricos; perfiles **Eco**, **Silencioso**, **Equilibrado**, **Rendimiento**, modo automático al detectar juegos y editor manual de límites SPL/FPPT/TGP con curva de ventilación de 8 puntos.
- **Diagnóstico eléctrico y ACPI:** índice de salud del sistema y lectura directa al firmware ACPI por `DeviceIoControl` (capacidad real vs fábrica en `mWh`, desgaste, ciclos de carga, voltaje y tasa en vivo).
- **Periféricos inalámbricos:** batería real de **Sony DualSense** (USB/Bluetooth), auriculares **Bluetooth** (`DEVPKEY_Bluetooth_Battery`) y receptores **2.4 GHz** (`Razer Barracuda X 2.4` vía HID RACE).
- **Pantallas y proyección:** lienzo espacial 2D interactivo (arrastrar y aplicar orden), detección de monitores activos y apagados, expansión por lado, pantalla principal, identificación en pantalla (`1/2/3`), resolución, Hz y brillo WMI.
- **Vortex Audio y bandeja nativa:** enumeración de todas las salidas activas de Windows, cambio instantáneo por `IPolicyConfig`, mezclador por aplicación, ecualizador de 10 bandas (Equalizer APO), menú contextual en iconos ocultos y HUDs flotantes en una línea (Game HUD con FPS en vivo, iconos por métrica, alertas térmicas y opacidad real + Spotify HUD compacto con carátula y auto-ocultado en pausa).
- **Arranque y limpieza:** gestor de programas de inicio, limpieza profunda de cachés/temporales y debloater UWP.

---

## Instalación y compilación local

### Usuarios

Ejecuta el binario compilado `dist/VortexCoreHub/VortexCoreHub.exe` (o el instalador generado con `installer.iss` desde [Releases](https://github.com/Faundezz21/Vortex_Core/releases/latest)).

### Desarrollo en Rust

Requisitos: Windows 10/11 (x64) y toolchain estable de Rust (`rustup` / `cargo`).

```powershell
cd vortex-rust
cargo test
cargo build --release
```

El ejecutable final se genera en `vortex-rust/target/release/vortex_hub.exe`.

---

## Estructura del proyecto

```text
├── vortex-rust/
│   ├── src/
│   │   ├── main.rs                # Entrada, instancia única, UAC y shell OpenGL
│   │   ├── theme.rs / widgets.rs  # Paleta obsidian/navy y componentes nativos
│   │   ├── backend/               # Hardware ACPI/HID, DualSense, Audio COM, Display CCD, Overlays y Tray Win32
│   │   └── ui/                    # Vistas: Inicio, Diagnóstico, Modo Manual, Juego, Pantalla, Audio, Arranque, Limpieza, Ajustes
│   └── assets/                    # Recursos embebidos (dualsense.png, xbox.png)
├── tools/                         # PresentMon.exe y ViGEmClient.dll embebidos en compilación
├── hp_fan_controller.ps1          # Comunicación WMI BIOS para portátiles HP
├── docs/                          # Logo oficial (logo.svg) y capturas
├── installer.iss / VERSION        # Empaquetado Inno Setup y versión única (8.0.0)
└── .github/workflows/             # CI/CD en GitHub Actions con Cargo + Inno Setup
```

---

## Licencia

Distribuido bajo licencia **MIT** ([LICENSE](LICENSE)).

**Desarrollado por [Faundezz21](https://github.com/Faundezz21)**
