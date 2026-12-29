# Changelog

## 8.0.0

### Reescritura completa en Rust puro (OpenGL + Win32) y nuevos HUDs flotantes
- **Motor 100% Rust nativo (`vortex-rust/`):** migración completa desde Python/WebView2 a `eframe`/`egui` OpenGL nativo sin procesos secundarios pesados ni dependencias de navegador.
- **HUD de juegos y HUD de Spotify (`ui/huds.rs`, `backend/overlays.rs`):**
  - Barra gamer compacta de una sola línea (`32 px`) con lectura real de FPS en vivo vía `PresentMon 2.6.0` ETW, iconos vectoriales propios (CPU, GPU, VRAM, RAM, rotor de ventilador animado, audífonos y mando), alertas térmicas por color y opacidad real `LWA_ALPHA`.
  - Mini reproductor flotante de Spotify (`320×36`) con carátula real GSMTC, control de volumen por app, barra alineada al HUD gamer y auto-ocultado tras pausa prolongada.
- **Bandeja Win32 nativa, elevación automática y limpieza:** menú contextual rápido en iconos ocultos con selector de salidas de audio (`IPolicyConfig`), autoelevación UAC (`RUNASADMIN` + `schtasks /RL HIGHEST`), sincronización de instalación y limpieza profunda del sistema.

## 7.16.0

### Ventana nativa WebView2, mejoras del HUD de Spotify, DualSense USB y optimización
- **Ventana nativa embebida (`window_launcher.py`, `vortex_engine.py`, `vortex_core_hub.spec`):** VortexCore Hub ahora abre su propia ventana nativa Python + WebView2 (`pywebview`) sin depender de `msedge.exe --app`, ocultándose y restaurándose al instante desde el System Tray (con respaldo automático a Edge si falta WebView2).
- **HUD de Spotify más completo y fluido (`spotify_overlay.py`, `game_overlay.py`, `system-tabs.js`):**
  - Arrastrar y soltar libremente en pantalla (`custom_pos`), o acoplar a cualquiera de las 6 esquinas.
  - Apilamiento automático cuando comparte esquina con el HUD de juego para que nunca se tapen.
  - Cursor nativo sin estado de "cargando" (consultas GSMTC y audio movidas fuera del hilo Win32).
  - Auto-ocultado instantáneo al cerrar Spotify (`hide_when_closed`), modo "no capturar clics en juegos" (`click_through_in_games`), mute rápido haciendo clic en `%`, sincronización con el tema del HUD principal y lectura COM unificada.
- **DualSense por cable USB en el puente ViGEm (`dualsense_bridge.py`):** soporte completo para reportes USB `0x01` (64 bytes) además de Bluetooth `0x31` al emular Xbox 360 o DualShock 4.
- **Rendimiento y eficiencia (`power_manager.py`, `app.js`):** worker PowerShell WMI persistente para ventiladores, menos llamadas a `nvidia-smi` cuando `HardwareMonitor` está activo, histéresis térmica (`±2.5 °C`) en curva manual y pausa automática del polling de la UI cuando la ventana está oculta.

## 7.15.0

### HUD de Spotify con carátula real y HUD en juego de micro-cápsulas
- **Nuevo HUD flotante de Spotify (`spotify_overlay.py`, `http_server.py`, `index.html`, `system-tabs.js`):** mini reproductor siempre encima con carátula real de la canción (vía Windows GSMTC), título/artista incluso en pausa, controles anterior/play/siguiente que solo afectan a Spotify (no al navegador), volumen `−/+` y rueda del mouse, transparencia, posición en pantalla y opción "solo dentro de juegos".
- **HUD en juego modernizado (`game_overlay.py`, `base-layout.css`):** cada métrica va en su propia micro-cápsula de cristal oscuro con punto de estado luminoso, micro-barras en `VRAM`/`RAM`, tinte de la cápsula solo ante alerta térmica y marco obsidiana acoplado a la esquina, con el mismo lenguaje visual que el HUD de Spotify.
- **PING eliminado del HUD:** cada juego ya muestra su propio ping.
- **El HUD ya no aparece fuera de juegos** cuando "solo en juegos" está activo y PresentMon no está disponible.
- **Vuelta inmediata a modo Equilibrado al cerrar un juego (`game_mode.py`, `power_manager.py`, `vortex_engine.py`).**
- **DualSense por USB sin parpadeo de LEDs (`dualsense_bridge.py`)** y tarjetas Bluetooth duplicadas corregidas.
- **Limpieza automática de instaladores y archivos de compilación antiguos (`updater.py`, `build_installer.py`).**

## 7.14.0

### Rediseño del HUD en juego, iconos vectoriales y estabilidad de periféricos
- **HUD en juego simétrico y renovado (`game_overlay.py`):** alineación vertical centrada de todas las métricas, márgenes izquierdo/derecho idénticos, bandas laterales con halo LED suave, contorno oscuro de contraste sobre fondos claros, ocultamiento automático de `PING --` sin partida activa, micro-barras de carga en `VRAM` y `RAM`, y realce térmico en pastillas de alerta (`>= 80°C`).
- **Iconos vectoriales limpios (`game_overlay.py`, `system-tabs.js`):** siluetas vectoriales renovadas para mando, audífonos con micrófono, mouse y teclado tanto en el HUD como en el toast de conexión del mando, con vista previa sincronizada en VortexCore Hub.
- **Periféricos y DualSense (`gamepad-studio.js`, `dualsense_bridge.py`, `hw_sensors.py`):** limpieza automática del estado/caché al apagar o desconectar el mando, validación real de conexión Bluetooth (`DEVPKEY_Device_IsConnected`) y activación completa del chip `Batería periféricos` en el overlay.
- **Telemetría anónima de equipos (`owner_telemetry.py`, `http_server.py`, `vortex_engine.py`):** registro anónimo de modelos de equipo, GPU/CPU y versión activa.

## 7.13.32

### Rediseño simétrico del HUD en juego e iconos vectoriales
- **Simetría y alineación del overlay (`game_overlay.py`):** se corrigió el centrado vertical de todos los valores en la barra compacta, se igualaron los márgenes izquierdo/derecho y se insetaron las bandas laterales (`stripe` / `stripe2`) con halo LED suave para que no choquen con las esquinas redondeadas.
- **Iconos vectoriales renovados (`game_overlay.py`):** nuevas siluetas vectoriales para mando, audífonos con micrófono, mouse y teclado (tanto en el HUD como en el toast de conexión del mando), con separadores centrados.
- **Telemetría más limpia y legible (`game_overlay.py`, `system-tabs.js`, `base-layout.css`):** se oculta `PING --` cuando no hay partida activa, se añaden micro-barras de carga en `VRAM` y `RAM`, realce térmico en pastillas de alerta (`>= 80°C`), contorno oscuro de contraste sobre fondos claros y vista previa sincronizada en VortexCore Hub.

## 7.13.31

### Limpieza de control Bluetooth en Periféricos
- **Eliminado el interruptor de Bluetooth (`index.html`, `base-layout.css`, `app.js`, `http_server.py`, `system_maintenance.py`):** se retiró por completo el botón `BT` y las rutas `/api/bluetooth` de VortexCore para no interferir con el controlador Bluetooth de Windows.

## 7.13.30

### Control directo nativo de Bluetooth vía `BthRadioMedia.dll`
- **Encendido y apagado directo en ~22 ms (`system_maintenance.py`, `http_server.py`, `app.js`):** implementado el cliente COM nativo de Windows (`IMediaRadioManager` / `IRadioInstance::SetRadioState` en `BthRadioMedia.dll`), el mismo motor C++ que usa el panel rápido de Windows 11, sin invocar PowerShell ni deshabilitar dispositivos PnP, detectando además cuando el chip MediaTek requiere un reinicio eléctrico EC.

## 7.13.29

### Indicador y acceso rápido seguro a Bluetooth
- **Sin bloqueo del driver MediaTek (`system_maintenance.py`, `http_server.py`, `app.js`):** se reemplazó `WinRT SetStateAsync` (que provocaba `CM_PROB_FAILED_POST_START` en adaptadores MediaTek MT7921) por lectura instantánea vía `bthprops.cpl` (`BluetoothFindFirstRadio`) y apertura directa de `ms-settings:bluetooth` al pulsar el botón `BT`.

## 7.13.28

### Recuperación completa del adaptador Bluetooth desde el botón `BT`
- **Botón `BT` siempre habilitado para recuperación (`app.js`, `system_maintenance.py`):** si el adaptador Bluetooth arrancó en error (`CM_PROB_FAILED_POST_START`), el botón `BT` permanece habilitado para poder pulsarlo y disparar el reinicio automático del dispositivo (`pnputil /restart-device` + `Disable-PnpDevice`/`Enable-PnpDevice`).

## 7.13.27

### Recuperación automática del adaptador Bluetooth
- **Reinicio automático si el adaptador entra en error (`system_maintenance.py`):** al intentar activar Bluetooth si Windows reporta `NONE` (por ejemplo tras `CM_PROB_FAILED_POST_START` en adaptadores MediaTek), VortexCore reinicia automáticamente el dispositivo Bluetooth en error mediante `pnputil /restart-device` y reintenta encenderlo.

## 7.13.26

### Respuesta más rápida del botón Bluetooth
- **Sin carga pesada de `WindowsRuntime` (`system_maintenance.py`, `app.js`):** se eliminó la reflexión lenta de `AsTask` en PowerShell y se aplicó actualización visual inmediata al pulsar el botón `BT`.

## 7.13.25

### Corrección de mando conectado en falso y rediseño del botón Bluetooth
- **Estado real del mando (`gamepad-studio.js`, `dualsense_bridge.py`, `hw_sensors.py`):** se limpia `_lastGamepadBattery` y `_ds_cache` al desconectar el mando y se valida `DEVPKEY_Device_IsConnected` en nodos Bluetooth para evitar que aparezca "Mando conectado" cuando el mando está apagado.
- **Botón Bluetooth estable y estilo PS5 (`index.html`, `base-layout.css`, `app.js`, `system_maintenance.py`):** el botón ya no desaparece ante consultas lentas de PowerShell y adopta la cápsula blanca de alto contraste con punto indicador de Vortex.

## 7.13.24

### Control rápido de Bluetooth en Periféricos
- **Botón `BT ON` / `BT OFF` (`index.html`, `app.js`, `system_maintenance.py`, `http_server.py`):** interruptor directo en la cabecera de la sección lateral **Periféricos** para activar o desactivar el Bluetooth de Windows al instante mediante la API WinRT `Windows.Devices.Radios.Radio`.

## 7.13.23

### Activación de Batería periféricos en el overlay
- **Chip `Batería periféricos` (`system-tabs.js`):** añadido `"bat"` a la lista permitida de `toggleOverlayItem()`, permitiendo activar y desactivar la batería de periféricos en el overlay en juego sin descartarse al guardar.

## 7.13.22

### Vista previa del HUD completa sin recortes
- **Escala automática en el monitor 16:9 (`system-tabs.js`):** la vista previa en vivo (`_fitOverlayPreview`) ajusta dinámicamente su escala para que toda la barra o tarjetas del HUD quepan completas dentro del marco 16:9 sin recortarse en los bordes cuando hay muchas métricas activas.

## 7.13.21

### Cierre completo desde la bandeja del sistema
- **Cierre real de la ventana y barra de tareas (`window_launcher.py`, `vortex_engine.py`):** al salir de VortexCore desde los iconos ocultos (`Salir de VortexCore`), se cierra ahora correctamente toda ventana y proceso de Edge asociado al perfil de VortexCore Hub (`close_all_suite_windows`), corrigiendo el fallo por el que seguía abierto en la barra de tareas.

## 7.13.20

### Notificación de mando solo flotante externa
- **Sin duplicado dentro de Vortex (`index.html`, `app.js`, `base-layout.css`):** se quitó el banner interno de conexión/desconexión de mandos dentro de la ventana de VortexCore, dejando únicamente la notificación flotante nativa estilo PS5 fuera de la aplicación (`VCH_PadToast`).

## 7.13.19

### Reactivación automática de LEDs tras reposo del mando
- **Actividad real y despertar de LEDs (`dualsense_bridge.py`):** se registra la actividad real de botones, gatillos y sticks para reiniciar el temporizador de reposo (`idle_timeout`) y volver a encender automáticamente el color LED configurado en cuanto vuelves a tocar el mando tras haberse apagado por inactividad.

## 7.13.18

### Iconos de periféricos en el Hub y overlay
- **Iconos limpios en lugar de texto (`system-tabs.js`, `game_overlay.py`):** la batería de mando, auriculares, ratón y teclado ahora se muestra con iconos vectoriales minimalistas junto al porcentaje en la barra del overlay y su vista previa en el Hub, en vez de las siglas `PS5` / `AURIC`.

## 7.13.17

### Aviso estilo PS5 en juego al conectar o desconectar el mando
- **Notificación flotante en juego (`game_overlay.py`):** al conectar o desconectar un mando con VortexCore en la bandeja o en segundo plano, aparece una píldora nativa estilo PS5 en la esquina superior derecha del monitor activo (con nombre del mando, porcentaje/medidor de batería y desvanecimiento suave), incluso si el overlay principal está apagado.
- **Tono suave de consola:** sonido breve sintetizado de dos notas al conectar y desconectar el mando sin bloquear la aplicación.

## 7.13.16

### Limpieza en opciones de mando
- **Interfaz más limpia (`gamepad-studio`):** eliminada la opción visible *Servidor UDP DualSenseX (Puerto 6969)* de la lista de ajustes del mando (la compatibilidad sigue funcionando de forma transparente en segundo plano).

## 7.13.15

### Conectividad rápida de mandos, LEDs automáticos y animación PS5
- **Aplicación inmediata de LEDs (`dualsense_bridge.py`):** detección de DualSense por USB y Bluetooth reducida de `1.2 s` a `0.25 s`; al conectarse o iniciar VortexCore se solicita el modo completo `0x31` antes de enviar el color de barra LED configurado y se re-confirma al recibir el primer reporte completo, corrigiendo los casos donde el mando quedaba sin su color asignado.
- **Telemetría más rápida (`power_manager.py`):** detección de dispositivos y mandos cada `1.5 s` (y al instante cuando cambia el estado del DualSense).
- **Notificación animada estilo PS5 (`app.js`, `base-layout.css`):** banner flotante en cápsula con brillo y transición suave al conectar o desconectar cualquier mando.

## 7.13.14

### Diseño global estilo PlayStation 5
- **Identidad visual PS5 en toda la aplicación (`base-layout.css`):** paleta global azul medianoche/zafiro con luz ambiental PlayStation, navegación lateral en cápsula con foco blanco de alto contraste, tarjetas translúcidas de bordes suaves (`18px`), cabecera tipográfica ligera y botones/toggles/sliders unificados al estilo del *Control Center* de PS5.

## 7.13.13

### HUD estilo PlayStation 5 y filtro de batería en periféricos
- **Batería de periféricos limpia (`game_overlay.py`):** se excluye la batería interna del portátil (`type: laptop`/`desktop`) del bloque `PERIF`, evitando que aparezca `BATER 96%` y mostrando únicamente periféricos reales como mando (`PS5`/`MANDO`) y auriculares (`AURIC`).
- **Barra de overlay refinada y tema `PlayStation 5`:** separadores en punto suave, pastillas de temperatura translúcidas sin bordes toscos, nueva altura/cápsula en barra y nuevo tema **PlayStation 5** disponible tanto en el HUD nativo como en la vista previa del Hub de juego.

## 7.13.12

### Hub de juego estilo PS5
- **Rediseño visual del Hub de juego (`tab-game`):** nueva cabecera *Game Control Center* estilo consola PlayStation 5, marco OLED 16:9 con brillo ambiental dinámico según el tema, zonas de esquina con retículas de enfoque, subpaneles translúcidos y selectores/chips en cápsula de alto contraste.
- **Pulido del overlay nativo (`game_overlay.py`):** brillo superior cristalino estilo PS5 y bordes sutiles en las tarjetas del HUD sin alterar los temas ni las dimensiones existentes.

## 7.13.11

### Mantenimiento automático y arquitectura modular
- **Limpieza automática de instaladores antiguos (`updater.py`):** al iniciar, VortexCore elimina automáticamente de `%LOCALAPPDATA%\VortexCoreHub\updates\` los instaladores y archivos `.sha256.txt` de versiones anteriores o ya instaladas.
- **Modularización completa del backend:** extracción de `power_manager.py` (control térmico WMI, ventiladores, energía y telemetría) y `http_server.py` (servidor REST local y seguridad), dejando `vortex_engine.py` como punto de arranque limpio (~230 líneas).

## 7.13.10

### Mando DualSense y gatillos adaptativos en Rocket League
- **Gatillos libres en juegos competitivos arcade (`RocketLeague.exe`, `Trackmania`, `Kart`):** el modo `Auto` ya no aplica resistencia continua (`Pedal`) en `L2` ni `R2` al detectar Rocket League, dejándolos suaves y sin resistencia (`Normal`) para reacción rápida.
- **Resistencia tipo pedal suavizada:** el efecto `Continuo` y la fuerza base por defecto (`45 %`) se calibraron para dar una sensación progresiva y realista en simuladores de conducción (`Forza`, `F1`, `Assetto Corsa`, `NFS`) sin endurecer excesivamente los gatillos.

## 7.13.9

### Correcciones en Limpieza y Ajustes
- **Pestaña Limpieza sin recorte de botones y con reintento automático:** los botones de **Limpiador de espacio real** y **Aplicaciones preinstaladas** ahora se ajustan y envuelven limpiamente sin recortarse en el borde derecho, y las consultas reintentan automáticamente ante reconexiones momentáneas.
- **Ajustes más limpios:** se quitó la píldora innecesaria de `Automáticas` junto al botón `Buscar ahora`.

## 7.13.8

### Actualizaciones 100 % automáticas con animación PS5 en vivo
- **Modo automático permanente (sin interruptor):** las actualizaciones ahora se descargan, verifican con `SHA-256` e instalan automáticamente sin necesidad de configurar ni activar ningún interruptor en **Ajustes**.
- **Modal animado de progreso en tiempo real (`#vortex-update-modal`):** al descargarse e instalarse una nueva versión, aparece una pantalla animada estilo consola con anillos giratorios, transición de versiones (`vAnterior → vNueva`), pasos en vivo (**1. Descargando paquete**, **2. Verificando SHA-256**, **3. Instalando y reiniciando**), barra de progreso fluida y notas de lanzamiento.

## 7.13.7

### Actualizaciones y compatibilidad de equipos
- **Verificación de compatibilidad integrada en el actualizador (`updater.py`):** sincronización de versión y perfil de hardware SMBIOS durante el ciclo periódico de búsqueda de actualizaciones.

## 7.13.6

### Actualizaciones automáticas en segundo plano
- **Descarga, verificación SHA-256 e instalación automática:** VortexCore comprueba nuevas versiones al iniciar y cada 2 horas; cuando detecta un Release más reciente en GitHub, descarga automáticamente el instalador oficial (`Vortex-core-hub-Setup.exe`), verifica su suma `SHA-256` contra `checksums-sha256.txt` y aplica la actualización silenciosa (`/VERYSILENT`) en segundo plano, reabriendo la aplicación sola (respetando si estaba minimizada en la bandeja o con la ventana abierta).
- **Control en Ajustes:** interruptor **Automático / Manual** en la tarjeta de Actualizaciones (encendido por defecto) con barra de progreso sincronizada en vivo.

## 7.13.5

### Arquitectura modularizada (Backend y Frontend)
- **Backend dividido en módulos especializados:** se extrajeron de `vortex_engine.py` los módulos `audio_eq_engine.py` (mezclador CoreAudio por aplicación y Equalizer APO), `system_maintenance.py` (lectura SMBIOS, gestor de arranque, limpieza de disco/shaders, debloat y diagnóstico de salud) y `window_launcher.py` (gestión de ventana nativa Edge WebView, iconos Win32 e instalador de actualizaciones).
- **Frontend modularizado en `vortex-hub/js/` y `vortex-hub/css/`:** separación limpia en `gamepad-studio.js`, `audio-suite.js`, `system-tabs.js`, `display-manual.js`, `base-layout.css` y `tabs-and-cards.css`, manteniendo `app.js` y `style.css` como núcleo principal.

## 7.13.4

### Pantalla, reconexión inteligente y gestión rápida desde la bandeja
- **Persistencia automática de resolución y Hz al reconectar (`1920×1080 @ 180 Hz` o a elección):** al desconectar y volver a conectar un monitor externo, Windows ya no lo deja en `3840×2160 @ 60 Hz` (downscaling 4K de consola); VortexCore recuerda la resolución y tasa de refresco elegidas para cada pantalla y las restaura automáticamente en segundo plano sin despertar monitores desconectados a propósito (como la pantalla integrada del portátil).
- **Gestión rápida de pantallas en los iconos ocultos (Bandeja):** la tarjeta **Pantallas y Hz** del menú de bandeja permite cambiar la tasa de refresco sincronizada en todos los monitores activos, elegir cuál es el monitor **★ Principal** con un clic, **Conectar / Desconectar** cada pantalla individualmente, identificar pantallas y cambiar el modo de proyección (**Extender**, **Solo 1**, **Solo 2**, **Duplicar**).

### Diseño estilo consola PS5, Color de Acento global y DualSenseX Auto
- **Rediseño visual PS5 para el Menú de Bandeja y Mezclador `VORTEX AUDIO`:** interfaz unificada con fondo Indigo-Obsidian, tarjetas cápsula redondeadas, barras de volumen y switches sincronizados en vivo con el **Color de acento** elegido en **Ajustes** (`Cian`, `OMEN Rojo`, `Violeta`, `Esmeralda` o `Minimal`).
- **Gatillos adaptativos DualSenseX en modo `Auto` por defecto:** el mando DualSense detecta automáticamente el juego en primer plano (shooters, carreras, acción/RPG o escritorio) y ajusta la resistencia mecánica de `L2` y `R2` sin intervención manual, además de permitir overrides manuales (`Normal`, `Arma`, `Pedal`, `Ráfaga`, `Arco`) y conexión UDP local en `127.0.0.1:6969`.
- **Tarjeta Bento de Periféricos responsive:** eliminación del borde interior duplicado, iconos sincronizados con el color de acento activo y cuadrícula adaptativa que pasa automáticamente a 2 columnas (`2×2`) en ventanas medianas.

## 7.13.3

### Estudio del mando PS5 (DualSense) y Xbox + Motor DualSenseX integrado
- **Estudio interactivo del mando (PlayStation 5 / Xbox):** nueva ventana de configuración inspirada en la interfaz nativa de consola con 4 categorías (**Batería y energía**, **Sticks**, **Gatillos y extras** e **Iluminación**), vista previa fotorrealista interactiva a 60 FPS (ilumina botones presionados, movimiento de sticks e inclinación 3D en vivo) y porcentaje real de batería sincronizado.
- **Gatillos Adaptativos DualSenseX en L2 y R2 + Servidor UDP (Puerto 6969):** control físico directo de los motores de resistencia mecánica de `L2` y `R2` con 6 perfiles (**Normal**, **Arma** con punto de quiebre, **Continuo** tipo pedal, **Metralleta** con vibración de alta frecuencia, **Arco** progresivo y **Bloqueo Duro**), ajuste de fuerza de resistencia (`10–100%`) y **servidor UDP local compatible con DualSenseX en `127.0.0.1:6969`** para que los mods de juegos (Cyberpunk 2077, GTA V, Skyrim, Forza, etc.) controlen los gatillos adaptativos y LEDs automáticamente sin abrir DualSenseX.
- **Control físico de iluminación RGB y LEDs de jugador (Bluetooth y USB):** permite elegir el color de los bordes luminosos del touchpad, nivel de brillo y configuración de los 5 LEDs blancos centrales bajo el touchpad (`○○●○○`, `○●●●○`, `●●●●●` o apagados) tanto por Bluetooth (`0x31`) como por cable USB (`0x02`).
- **Puente nativo DualSense → Xbox 360 / DS4 y ajustes pro:** emulación mediante ViGEm con zona muerta anti-drift, curvas de respuesta (Lineal, Precisión, Rápida), inversión del eje Y, gatillos rápidos (hair-trigger), touchpad como ratón, micrófono, ahorro de energía, apagado por inactividad y prueba/intensidad de vibración.
- **Navegación completa con el propio mando y teclado:** navegación en 2 zonas (menú lateral y panel central) dentro del estudio del mando con **D-Pad / Stick / Flechas**, `✕` para aceptar, `○` para volver atrás, `L1`/`R1` para cambiar de categoría y `△` para probar vibración, además de navegación con mando en toda la aplicación.
- **Estilo visual de consola PS5 en toda la app:** fondo Indigo-Obsidian, tarjetas translúcidas con anillos de foco blancos de alto contraste (`2px`), píldoras activas estilo consola y controles unificados.
- **Compatibilidad Bluetooth segura en Windows:** la lectura de batería por Bluetooth puede gestionarse sin romper juegos DirectInput, mientras que por USB o con el puente activo lee la batería en tiempo real.

### Pantalla y bandeja
- **Nueva pestaña Pantalla:** detecta todas las tasas de refresco reales del panel (48/60/120/144/165/180 Hz, etc.) para elegir la que quieras en 1 clic, permite configurar qué Hz usar automáticamente con **Cargador** y en **Batería**, e incluye control de brillo del panel del notebook.
- **Temperatura en vivo en la bandeja:** muestra los grados del procesador directo en el ícono junto al reloj con color térmico (cian, ámbar o rojo) y tooltip con CPU/GPU; se puede activar o desactivar desde **Ajustes** o con clic derecho en la bandeja.
- **Selector nativo de salida de audio y mezclador por app (estilo EarTrumpet):** con clic derecho en la bandeja (o en la pestaña **Audio**) puedes cambiar al instante entre tus altavoces, audífonos o monitores HDMI/DisplayPort y ajustar el volumen individual de cada aplicación abierta.

### Interfaz e ícono
- **Modo manual más limpio:** se quitaron los controles duplicados de procesador y planes de energía de la pestaña Manual, dejándolos gestionados desde los modos de **Inicio**.
- **Ícono oficial actualizado:** el ejecutable y los accesos directos ahora usan el logo nuevo de VortexCore en lugar del ícono circular antiguo.

## 7.13.2

### Actualizaciones
- **Actualizar ahora ya no se queda pegado:** cuando VortexCore arrancaba con Windows, al cerrarse para actualizarse Windows también cerraba el instalador antes de empezar, y el aviso se quedaba en "Instalando la versión nueva…". Ahora el instalador se lanza aparte y sigue aunque la app se cierre; al terminar, VortexCore se vuelve a abrir sola.
- Si tienes la 7.13.1 o anterior y el botón se queda pegado: cierra VortexCore desde la bandeja, ábrelo desde el menú Inicio y presiona Actualizar ahora.

## 7.13.1

### Interfaz
- **Pestañas nuevas Juego y Ajustes:** Juego reúne el overlay, el modo juego automático y la batería del DualSense; Ajustes reúne las actualizaciones y el inicio con Windows. La pestaña CPU queda solo con los ajustes finos del procesador.
- El modo Manual sale del menú lateral y se abre desde Inicio (botón Abrir modo manual o la tarjeta Manual).
- Se quitaron botones repetidos: Liberar RAM de la tarjeta Memoria, un botón extra de ventiladores en el modo Manual, las especificaciones de GPU de la pestaña RAM y la prueba de sonido sintética.

### Actualizaciones
- **Detección más confiable:** si la API de GitHub está limitada (pasa en redes donde muchos comparten la misma IP, como datos móviles o universidades), la app consulta la página pública del release y lee las novedades del CHANGELOG. Si todo falla, reintenta en 30 minutos en vez de 6 horas.

## 7.13.0

### Modo juego automático
- **Rendimiento al jugar:** al detectar un juego en primer plano, VortexCore pasa al modo Rendimiento (CPU al máximo y ventiladores al 100 %). Al cerrarlo espera 90 segundos y vuelve al modo anterior. Si el usuario cambia el modo a mano durante la partida o usa el modo Manual, no lo toca. Se activa desde la pestaña CPU.

### Mando de PS5
- **Batería del DualSense por Bluetooth sin Steam:** VortexCore activa el modo completo del mando para leer su batería y si está cargando, como hacen Steam y DS4Windows. Es una opción en la pestaña CPU, encendida por defecto; si un juego antiguo (DirectInput) no reconoce el mando, se apaga y se reconecta el mando.
- Ya no se muestra una batería falsa cuando el mando envía solo los datos básicos.

### Atajo del HUD
- **Grabador más fácil:** muestra en vivo las teclas que se presionan, no se cancela con una tecla equivocada (avisa y sigue escuchando) y acepta teclas solas como F8, Insert, Inicio, Pausa o las del teclado numérico.

## 7.12.1

### Correcciones
- **Marca y modelo leídos desde el firmware:** VortexCore ahora toma la marca y el modelo de la tabla SMBIOS del firmware en vez del registro de Windows. Algunos equipos tienen el registro modificado para hacerse pasar por otra marca (por ejemplo, un Acer configurado como Samsung Galaxy Book para usar Samsung Notes o Quick Share), y por eso no se usaba el método correcto para leer los ventiladores.
- El informe de ventiladores indica qué dice el registro de Windows y si fue modificado.

## 7.12.0

### Actualizaciones
- **Botón Actualizar ahora:** cuando hay una versión nueva, la app descarga el instalador desde los releases de GitHub, verifica su SHA-256 contra `checksums-sha256.txt` y lo instala en silencio. Después VortexCore se vuelve a abrir sola, conservando la configuración. Si el archivo no coincide con el publicado, no instala nada.
- Desde esta versión, las siguientes se pueden instalar con ese botón. Si vienes de la 7.11.0 o anterior, esta se instala a mano una sola vez.

### Ventiladores
- **Acer Nitro y Predator:** la lectura de RPM y temperatura prueba los dos formatos de consulta que usan las BIOS de Acer, para cubrir modelos como el Nitro 5 AN515-55 que no respondían.
- **Registro de ventiladores:** la app anota lo que responde la BIOS de los ventiladores mientras se usa, solo cuando cambia o falla.
- **Informe de diagnóstico:** en la pestaña Diagnóstico, si los ventiladores no se leen, se puede generar un informe con el modelo, la BIOS, las clases WMI disponibles y el registro, y guardarlo en el Escritorio o reportarlo en GitHub con un clic. No incluye datos personales y nada se envía sin que el usuario lo publique.

### Otros
- El workflow de releases usa acciones con Node.js 24.

## 7.11.0

### Hub gaming: overlay dentro del juego
- **Overlay en juego (HUD):** FPS reales medidos con PresentMon (Intel, MIT), tiempo por frame y 1% low, temperaturas y uso de CPU y GPU, consumo en W, VRAM, RAM, ventiladores, ping, batería y hora, encima de cualquier juego en ventana o pantalla completa sin bordes.
- **Estilo integrado al juego:** texto con contorno fino y sin caja, en blanco, que solo se pinta en ámbar o rojo cuando algo está mal. También hay estilo compacto (barra) y detallado (tarjetas con anillos de uso).
- **Temas según el juego:** el HUD cambia solo de tipografía y colores según el juego detectado (Táctico para PUBG y Apex, Arena para Rocket League y Fortnite, Operaciones para CS2, Pixel para Minecraft y Competitivo para Valorant), con opción de elegir uno fijo.
- **Solo mientras juegas:** el overlay aparece cuando un juego está en primer plano y se oculta en el escritorio, el navegador y otras apps.
- **Límites térmicos por componente:** la CPU se marca en ámbar desde 85 °C y en rojo desde 95 °C; la GPU desde 78 °C y 87 °C.
- **Atajo y posición configurables:** el atajo para mostrar u ocultar se graba presionando la combinación (por defecto `Ctrl+Shift+F10`) y el HUD se puede ubicar en 6 posiciones de la pantalla.

### Red
- **Consumo por app:** la tarjeta Red muestra qué programas están usando internet y a qué velocidad, leyendo los eventos de red del kernel de Windows (ETW), como el Monitor de recursos.
- **Ping real al servidor del juego:** detecta solo a qué servidor está conectado el juego y mide ping, variación y pérdida de paquetes con su calidad (buena, regular o mala).
- **Ping aproximado para servidores que bloquean el ping:** si el servidor no responde (como los de PUBG en Azure), se mide hasta el último equipo de red antes del datacenter y se marca con `≈`.
- La optimización de red ahora explica qué hace cada ajuste y aclara que cambiar el DNS no baja el ping dentro del juego.

### Actualizaciones
- **Aviso de nuevas versiones:** la app revisa los releases de GitHub al iniciar y cada 6 horas, y avisa con una notificación de Windows y un aviso dentro de la app con las novedades, con opción de omitir una versión.

### Correcciones
- La app ya no se cierra por el error de LibreHardwareMonitor al leer la potencia de la GPU Intel integrada (`AccessViolationException`).
- La temperatura del paquete de CPU y el Vcore se leen correctamente con PawnIO.
- Se descartan lecturas imposibles de potencia de GPU en reposo y se corrige la VRAM, que mostraba el total en vez de la usada.
- Los enlaces de descarga del README apuntan al repositorio correcto.

## 7.10.1

### Correcciones
- Los avisos de error ahora muestran su icono (usaban `alert-triangle`, que no existe en el juego de iconos) y se ven en rojo; antes parecían avisos normales.
- El nombre del adaptador de red que se pasa a PowerShell escapa también las comillas tipográficas (`‘ ’ ‚ ‛`), que PowerShell acepta como delimitadores.
- Procesos con más RAM: los nombres largos se cortan con «…» (nombre completo al pasar el ratón) en vez de encimarse, y la lista ya no tiene un scroll propio dentro de la página.
- La tarjeta de liberar RAM ya no se sale de la pantalla en ventanas muy estrechas.

## 7.10.0

### Soporte Multi-Marca Universal para todos los notebooks
- **Control WMI para Lenovo, ASUS y Dell/Alienware (`oem_fan_controller.ps1`):** soporte nativo para perfiles térmicos de **Lenovo Legion/LOQ** (`LENOVO_GAMEZONE_DATA`), **ASUS ROG/TUF** (`AsusAtkWmi_WMNB` `DEVS`/`DSTS`) y **Dell/Alienware** (`AWCCWmiMethodFunction`), con degradación segura a modo universal si el modelo no expone WMI gaming.
- **Soporte para Windows 11 Modern Standby (`PowerSetActiveOverlayScheme`):** los perfiles de energía ahora también conmutan el *Power Mode* real de Windows 10/11 (Ahorro / Equilibrado / Máximo rendimiento) en notebooks modernos que no tienen los planes clásicos S3 (ASUS ZenBook, Lenovo ThinkPad, Huawei, Samsung, LG, etc.).
- **Gráficas AMD Radeon e Intel Iris/UHD/Arc:** lectura universal de uso (%) y VRAM dedicada vía contadores WDDM PDH nativos de Windows (`PdhWildcardSum`), además de sensores de GPU y ventiladores EC vía `HardwareMonitor` (PawnIO).
- **Detección ampliada de fabricantes:** añade Huawei, Samsung, LG, Gigabyte/AORUS y Razer.

## 7.9.0

### Intensificador de red real
- **Medidor real de latencia, jitter y DNS (`/api/network/benchmark`):** prueba en paralelo Cloudflare (`1.1.1.1`), Google (`8.8.8.8`), AdGuard (`94.140.14.14`) y Quad9 (`9.9.9.9`), además de calcular ping promedio, *jitter* y pérdida de paquetes ICMP reales, preseleccionando el DNS más rápido para tu conexión.
- **Boost reversible en 1 clic (`/api/network/boost`):** desactiva `NetworkThrottlingIndex` multimedia de Windows (`0xFFFFFFFF`), asegura `netsh int tcp` Auto-Tuning `normal`, configura el adaptador inalámbrico en máximo rendimiento (AC y batería para evitar picos de latencia), aplica el DNS elegido y vacía la caché DNS (`ipconfig /flushdns`), con botón para restaurar valores estándar en cualquier momento.

## 7.8.9

### Correcciones
- **Procesos principales con mayor consumo de RAM:** corregido el error `"Error al cargar procesos"` provocado porque `/api/top_processes` devolvía `{"processes": [...], "mem_mb": ...}` mientras el frontend esperaba un arreglo directo con `memory_mb`. Ahora el backend expone ambos campos y la interfaz renderiza los nombres de proceso de forma segura.

## 7.8.8

### Refrigeración Acer Nitro / Predator
- Control nativo de ventiladores mediante WMI (`root\wmi:AcerGamingFunction`): en modo **Rendimiento** / **Turbo** envía `SetGamingFanBehavior (0x820009)` (con respaldo en `SetGamingFanSpeed` al 100 %), en **Auto / Silencioso** restaura `0x410009` y en **Modo Manual** aplica el porcentaje de la curva de 8 puntos de forma continua.
- Lectura de RPM de ventiladores y temperatura desde `GetGamingSysInfo` (`0x0101`, `0x0201`, `0x0601`) cuando el equipo expone `AcerGamingFunction`.
- Corregidas notificaciones toast del asistente PawnIO en la interfaz.

## 7.8.7

### Seguridad
- La API local (`127.0.0.1:8765`) ahora rechaza peticiones de otros orígenes (CSRF y DNS rebinding). Antes, cualquier página web abierta en el navegador podía controlar ventiladores, límites de GPU, apps de inicio y debloat, ya que el servidor corre como Administrador y respondía con `Access-Control-Allow-Origin: *`.
- Todos los parámetros de la API se validan y acotan a rangos seguros (TGP y temperatura objetivo de GPU, curvas de ventilador, límites de CPU, volumen, ecualizador).
- El preset del ecualizador ya no puede inyectar líneas en `config.txt` de Equalizer APO.

### Correcciones
- La telemetría se congelaba en equipos sin GPU NVIDIA (`nvidia-smi` ausente): una excepción saltaba el resto del ciclo y el contador interno nunca avanzaba.
- El servidor ahora es multihilo: una operación lenta (debloat, apps de inicio) ya no bloquea la telemetría ni la interfaz.
- Turbo Boost en modo "Eficiente" (Laboratorio Manual) lo desactivaba por completo.
- Auto-inicio con Windows reescrito como tarea programada con privilegios elevados: ya no pide UAC en cada arranque, funciona con batería y el interruptor muestra el estado real. Las configuraciones antiguas se migran solas.
- Icono de bandeja: los handles de Windows de 64 bits se truncaban.
- Equipos no-HP: ya no se ejecuta el script WMI de HP cada 1,5 s; la temperatura de CPU se lee de la zona térmica ACPI cuando está disponible.
- Si el puerto 8765 está ocupado, la app lo informa en vez de cerrarse sin aviso.

### Telemetría 100% real (sin valores simulados)
- Frecuencia de CPU efectiva (incluye Turbo Boost) y memoria en caché leídas de los contadores de rendimiento de Windows, igual que el Administrador de tareas.
- Velocidad (MT/s) y capacidad instalada de la RAM leídas de los módulos físicos (WMI).
- Voltaje de GPU, VRAM, enlace PCIe, límite de potencia y estado P leídos de `nvidia-smi`.
- RPM de ventiladores: solo lecturas del BIOS HP. Se eliminaron las 5400 RPM forzadas en modo Turbo y las RPM calculadas en modo Manual y en otras marcas.
- Batería de periféricos Bluetooth: el mismo % que muestra Windows. Los mandos XInput muestran su nivel real (Vacía/Baja/Media/Llena). Se eliminaron los % inventados (85-95 %).
- Si no hay sensor (voltaje de CPU, dBA, RPM fuera de HP, GPU sin NVIDIA), la interfaz muestra "N/D".
- Pestaña de diagnóstico y especificaciones de GPU conectadas a datos reales (antes tenían fijos "RTX 4060 8 GB", "32 GB DDR5", "TGP 115 W").

### Interfaz
- Diseño más sobrio con los mismos colores: sin brillos de neón, tipografía única, bordes neutros y el cian reservado para lo activo.
- Responsive rehecho para una ventana de escritorio: a media pantalla el Inicio pasa a una columna con lo importante primero (equipo compacto → modo de energía → sensores en 2×2 → periféricos); en ventanas estrechas la barra lateral queda solo con iconos, siempre visibles. Ningún botón ni control queda cortado de 320 a 1920 px.
- "hecho por Faundezz21" enlaza a https://github.com/Faundezz21.
- Textos más claros: "Liberar RAM" (antes "Purgar RAM"), modos Windows / Silencioso / Equilibrado / Rendimiento / Manual, y sin términos como "táctico" o "silicio".
- Nombre de la ventana: "VortexCore Hub". Nueva marca en la barra lateral y firma del autor.
- Logo nuevo: monograma «V» de dos aspas (azul + cian) sobre un azulejo oscuro.
- Iconos: un solo juego de iconos de línea (SVG) en toda la app en lugar de emojis, que se veían distintos según la fuente de Windows.
- Diagnóstico rediseñado: anillo con el índice de salud en vivo, tarjetas por sensor y recomendaciones reales. Se quitó la recomendación «Temporizador kernel a 1 ms» (no hacía nada) y «Aplicar recomendaciones» ya no cambia el plan de energía a escondidas: aplica exactamente lo que se muestra.
- Modo manual: las etiquetas de los perfiles ya no tapan los títulos, la barra de Guardar/Aplicar siempre está visible y los textos son más claros.
- Arranque: cada programa muestra su inicial y su estado real (se abre / desactivado) en vez de un «impacto» inventado por nombre. Una sola barra de desplazamiento.
- Limpieza: primero las aplicaciones que sí están instaladas; si no hay ninguna, lo dice. Las no instaladas quedan plegadas. El botón de quitar muestra cuántas hay marcadas.
- Se quitó la tarjeta «Modo Latencia Cero (1 ms)»: el interruptor no hacía nada.
- Protección térmica: antes ponía los ventiladores al 100% desde 76 °C (normal al jugar) y no los devolvía nunca. Ahora actúa desde 90 °C (CPU) u 85 °C (GPU) y vuelve a automático por debajo de 75 °C.
- Periféricos: detección genérica por clase de Windows (ratón, teclado, auriculares, mandos) con el nombre real de cada dispositivo. Antes solo se detectaban dos modelos concretos escritos a mano en el código; los teclados USB no aparecían. Se descartan los dispositivos internos y virtuales. Vectorial (`vortex-hub/logo.svg`) en la app, con versión simplificada para 16–32 px en `vortex_icon.ico` (16–256 px) y `favicon.ico`. El icono de la bandeja ahora carga el tamaño pequeño nativo y se ve nítido.
- Se quitaron más valores fijos: el chip "ÓPTIMO" de la cabecera, el estado de CPU siempre "Óptimo", el modo activo fijo en la barra de modos, las barras precargadas y los "450 MB" liberados por defecto.
- Al actualizar, la ventana mostraba la interfaz antigua: Edge servía `index.html`, CSS y JS desde la caché de su perfil sin consultar al servidor. Ahora el servidor envía `Cache-Control: no-cache`, la ventana se abre en `/?v=<versión>` y los recursos se cargan como `style.css?v=…`/`app.js?v=…`. Una prueba verifica que esas versiones coincidan con `VERSION`, que ahora también se empaqueta con la app.

### Nuevas funciones en 7.8.7
- **Salud real de la batería:** lectura de capacidad de fábrica, carga completa actual (`mWh`), desgaste y ciclos desde ACPI WMI y `powercfg /batteryreport` (sin valores estimados).
- **Limpiador real de espacio en disco:** escaneo y limpieza de temporales de Windows/usuario y caché de sombreadores DirectX, NVIDIA y AMD con conteo exacto de MB liberados.
- **Monitor por núcleo y red en vivo:** porcentaje por hilo lógico, temperatura real por núcleo vía `HardwareMonitor` (PawnIO HVCI-safe con instalación guiada en 1 clic), memoria compartida de Core Temp / HWiNFO y zonas térmicas ACPI; además de velocidad de subida/bajada, acumulados, IPv4, enlace y ping real.
- **Sincronización asistida con Equalizer APO:** estado en vivo de instalación y accesos directos para descargar o abrir el configurador.

### Proyecto
- Eliminados archivos sin uso: la carpeta `vortex-hub/src-tauri` (Tauri, abandonado) y `vortex-hub/icon.png` (reemplazado por `logo.svg`).
- Versión única en el archivo `VERSION` (la usan el instalador, el script de build y GitHub Actions).
- Pruebas automáticas en `tests/`, ejecutadas en CI antes de compilar.
- `requirements.txt` (ejecución) y `requirements-build.txt` (compilación) separados.
