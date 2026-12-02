// vortexcore hub - panel de control de hardware

// misma url de origen que la ventana (el servidor rechaza peticiones de otros origenes)
const API_BASE = (location.protocol === "http:" && (location.hostname === "127.0.0.1" || location.hostname === "localhost"))
  ? location.origin
  : "http://127.0.0.1:8765";

// historial dinamico para la grafica termica
let maxPoints = 30;
// null = sin muestra todavia (la grafica deja el hueco en vez de dibujar valores inventados)
let cpuHistory = new Array(maxPoints).fill(null);
let gpuHistory = new Array(maxPoints).fill(null);
let maxFanRpmSeen = 5600;

let timerCountdown = null;
let secondsRemaining = 0;
let autoTurboSafety = true;
// proteccion termica: sube los ventiladores al 100% solo con calor real y los devuelve al bios al enfriarse
const THERMAL_ON_CPU = 90;
const THERMAL_ON_GPU = 85;
const THERMAL_OFF = 75;
let thermalProtectionEngaged = false;
let latencyTweakActive = true;
let autostartEnabled = false;

const ACCENT_STORAGE_KEY = "vortex_accent_color";
const VALID_ACCENTS = new Set(["cyan", "omen", "violet", "emerald", "minimal"]);

function applyAccentColor(key) {
  const chosen = VALID_ACCENTS.has(key) ? key : "cyan";
  if (chosen === "cyan") {
    document.body.removeAttribute("data-accent");
  } else {
    document.body.setAttribute("data-accent", chosen);
  }
  document.querySelectorAll("#accent-swatch-group .accent-swatch").forEach(btn => {
    btn.classList.toggle("active", btn.dataset.accentKey === chosen);
  });
  try {
    fetch(`${API_BASE}/api/accent`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ accent: chosen })
    }).catch(() => {});
  } catch (e) {}
}

function setAccentColor(key) {
  const chosen = VALID_ACCENTS.has(key) ? key : "cyan";
  try {
    localStorage.setItem(ACCENT_STORAGE_KEY, chosen);
  } catch (e) {}
  applyAccentColor(chosen);
}

try {
  applyAccentColor(localStorage.getItem(ACCENT_STORAGE_KEY) || "cyan");
} catch (e) {}

// nombres visibles de los perfiles (claves internas del motor -> etiqueta)
const PROFILE_NAMES = {
  DEFAULT: "Windows",
  BALANCED: "Windows",
  ECO: "Silencioso",
  SILENT: "Equilibrado",
  PERFORMANCE: "Rendimiento",
  MANUAL: "Manual"
};

// navegacion en sidebar
const tabTitles = {
  "tab-overview": { title: "Inicio", sub: "Resumen del equipo" },
  "tab-intelligence": { title: "Diagnóstico", sub: "Temperaturas, energía y memoria" },
  "tab-cooling": { title: "Modo manual", sub: "Límites de potencia, GPU y curva de ventiladores" },
  "tab-game": { title: "Juego", sub: "Overlay en juego, modo juego automático y mando de PS5" },
  "tab-display": { title: "Pantalla", sub: "Tasa de refresco (Hz), ahorro automático y brillo" },
  "tab-settings": { title: "Ajustes", sub: "Actualizaciones, bandeja e inicio con Windows" },
  "tab-audio": { title: "Audio y ecualizador", sub: "Volumen por aplicación y ecualizador de 10 bandas" },
  "tab-startup": { title: "Inicio de Windows", sub: "Aplicaciones que se abren al encender el equipo" },
  "tab-debloat": { title: "Limpieza de Windows", sub: "Quitar aplicaciones preinstaladas (Edge siempre protegido)" }
};

// subtitulo de la cabecera: en inicio muestra el equipo detectado; en el resto, la descripcion de la pestana
let deviceLine = "";
function updateBreadcrumb() {
  const el = document.getElementById("nav-breadcrumb-tag");
  const active = document.querySelector(".nav-item.active");
  if (!el || !active) return;
  const id = active.dataset.tab;
  el.textContent = (id === "tab-overview" && deviceLine) ? deviceLine : (tabTitles[id] ? tabTitles[id].sub : "");
}

function switchTab(targetId) {
  const btn = document.querySelector(`.nav-item[data-tab="${targetId}"]`);
  if (btn) btn.click();
}

document.querySelectorAll(".nav-item").forEach(btn => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".nav-item").forEach(b => b.classList.remove("active"));
    document.querySelectorAll(".tab-view").forEach(v => v.classList.remove("active"));

    btn.classList.add("active");
    const targetId = btn.dataset.tab;
    const view = document.getElementById(targetId);
    if (view) view.classList.add("active");

    if (tabTitles[targetId]) {
      const titleEl = document.getElementById("page-title");
      if (titleEl) titleEl.textContent = tabTitles[targetId].title;
      updateBreadcrumb();
    }

    if (targetId === "tab-intelligence") {
      loadBatteryHealth();
      loadStorageHealth();
      refreshTopProcesses();
    }
    if (targetId === "tab-display") {
      loadDisplayState();
    }
    if (targetId === "tab-settings") {
      loadTrayConfig();
    }
    if (targetId === "tab-startup") {
      loadStartupApps();
    }
    if (targetId === "tab-debloat") {
      scanDiskCleanup();
      loadDebloatApps();
    }
    if (targetId === "tab-audio") {
      refreshAudioMixer();
      refreshAudioDevices();
      refreshApoStatus();
      if (!audioMixerInterval) {
        audioMixerInterval = setInterval(refreshAudioMixer, 3500);
      }
    } else {
      if (audioMixerInterval) {
        clearInterval(audioMixerInterval);
        audioMixerInterval = null;
      }
    }
  });
});

function logConsole(msg) {
  const el = document.getElementById("console-text");
  if (el) el.textContent = `[${new Date().toLocaleTimeString()}]: ${msg}`;
}

// notificaciones flotantes (toast)
// iconos de linea definidos en el sprite de index.html (<symbol id="i-...">)
function ic(name, cls = "") {
  return `<svg class="i ${cls}" aria-hidden="true"><use href="#i-${name}"/></svg>`;
}

function showToast({ icon = "zap", title = "VortexCore Hub", message = "", type = "info", duration = 3400 }) {
  const container = document.getElementById("vortex-toast-container");
  if (!container) return;

  const toast = document.createElement("div");
  toast.className = `vortex-toast toast-${type}`;
  toast.innerHTML = `
    <div class="vortex-toast-icon">${ic(icon)}</div>
    <div class="vortex-toast-body">
      <span class="vortex-toast-title">${title}</span>
      <span class="vortex-toast-msg">${message}</span>
    </div>
  `;
  container.appendChild(toast);

  setTimeout(() => {
    toast.classList.add("toast-leave");
    setTimeout(() => {
      if (toast && toast.parentNode) toast.parentNode.removeChild(toast);
    }, 320);
  }, duration);
}

// cambio rapido de perfil termico desde la cabecera
function cycleHeaderProfile() {
  const order = ["ECO", "SILENT", "PERFORMANCE"];
  const activeCard = document.querySelector(".profile-card.active[data-prof]");
  const cur = activeCard ? String(activeCard.dataset.prof || "").toUpperCase() : "";
  const idx = order.indexOf(cur);
  const next = order[(idx + 1) % order.length];
  if (typeof applyProfile === "function") {
    applyProfile(next);
  }
}

// manejo del selector de intervalo de tiempo para la grafica
document.querySelectorAll(".tr-btn").forEach(btn => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".tr-btn").forEach(b => b.classList.remove("active"));
    btn.classList.add("active");
    const range = parseInt(btn.dataset.range) || 30;
    
    // adaptar buffer
    maxPoints = Math.min(120, range);
    if (cpuHistory.length > maxPoints) {
      cpuHistory = cpuHistory.slice(-maxPoints);
      gpuHistory = gpuHistory.slice(-maxPoints);
    } else while (cpuHistory.length < maxPoints) {
      cpuHistory.unshift(null);
      gpuHistory.unshift(null);
    }
    drawLiveChart();
    logConsole(`Escala de gráfica térmica fijada a ${range} segundos.`);
  });
});

// ajuste del tacometro arco svg
// valores de sensores: null = el sensor no existe o no respondio -> se muestra "n/d" (nunca un numero inventado)
const ND = "N/D";
function hasNum(v) {
  return v !== null && v !== undefined && v !== "" && !Number.isNaN(Number(v));
}
function fmtVal(v, unit) {
  return hasNum(v) ? `${v}${unit ? " " + unit : ""}` : ND;
}

function setTachoProgress(pathId, pct) {
  const path = document.getElementById(pathId);
  if (!path) return;
  const totalLength = 235.6; // Pi * 75
  const clamped = Math.min(100, Math.max(0, pct));
  const offset = totalLength - (totalLength * clamped) / 100;
  path.style.strokeDashoffset = offset;
}

function scrollToDeepMonitor() {
  const el = document.getElementById("overview-deep-monitor");
  if (el) el.scrollIntoView({ behavior: "smooth", block: "start" });
}

function formatNetSpeed(bps) {
  if (!hasNum(bps) || bps <= 0) return "0 KB/s";
  if (bps < 1024) return `${Math.round(bps)} B/s`;
  if (bps < 1048576) return `${(bps / 1024).toFixed(1)} KB/s`;
  return `${(bps / 1048576).toFixed(2)} MB/s`;
}

function formatNetTotal(mb) {
  if (!hasNum(mb) || mb <= 0) return "0 MB";
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return `${Number(mb).toFixed(1)} MB`;
}

let _lastCoreCount = -1;
function resolveCoreTempForThread(i, logicalCount, physCount, coreTemps) {
  if (!coreTemps.length) return null;
  if (coreTemps.length === logicalCount) return coreTemps[i] || null;
  if (logicalCount === coreTemps.length * 2) return coreTemps[Math.floor(i / 2)] || null;
  if (physCount && coreTemps.length === physCount && logicalCount > physCount) {
    const nP = logicalCount - physCount;
    const coreIdx = i < nP * 2 ? Math.floor(i / 2) : nP + (i - nP * 2);
    return coreTemps[coreIdx] || null;
  }
  return null;
}

async function openSensorApp(appKey) {
  try {
    await fetch(`${API_BASE}/api/open_sensor_app`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ app: appKey })
    });
  } catch (e) {}
}

let _pawnioActionBusy = false;
async function installPawnIODriver() {
  if (_pawnioActionBusy) return;
  _pawnioActionBusy = true;
  const btn = document.getElementById("btn-install-pawnio");
  if (btn) {
    btn.disabled = true;
    btn.textContent = "Instalando PawnIO…";
  }
  showToast({ icon: "cpu", title: "Sensores por núcleo", message: "Instalando controlador PawnIO…", type: "info" });
  try {
    const res = await fetch(`${API_BASE}/api/install_pawnio`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({})
    });
    const out = await res.json();
    showToast({
      icon: res.ok ? "check-circle" : "alert",
      title: res.ok ? "PawnIO listo" : "Aviso PawnIO",
      message: out.message || "Operación completada.",
      type: res.ok ? "success" : "error",
      duration: 5000
    });
  } catch (e) {
    showToast({ icon: "alert", title: "Error", message: "No se pudo iniciar la instalación de PawnIO.", type: "error" });
  } finally {
    _pawnioActionBusy = false;
  }
}

async function relaunchAsAdmin() {
  if (_pawnioActionBusy) return;
  _pawnioActionBusy = true;
  const btn = document.getElementById("btn-relaunch-admin");
  if (btn) {
    btn.disabled = true;
    btn.textContent = "Elevando privilegios…";
  }
  try {
    await fetch(`${API_BASE}/api/relaunch_admin`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({})
    });
    showToast({ icon: "shield", title: "Elevación UAC", message: "Acepta el aviso de Windows para activar sensores por núcleo.", type: "info", duration: 5000 });
  } catch (e) {
    showToast({ icon: "alert", title: "Error", message: "No se pudo solicitar elevación.", type: "error" });
    _pawnioActionBusy = false;
  }
}

function renderCoreDetails(d) {
  const grid = document.getElementById("cpu-cores-grid");
  if (!grid) return;

  const metaEl = document.getElementById("cpu-cores-meta");
  const phys = hasNum(d.cpu_cores_phys) ? Number(d.cpu_cores_phys) : null;
  const log = hasNum(d.cpu_cores_log) ? Number(d.cpu_cores_log) : null;
  if (metaEl) metaEl.textContent = `${phys ?? "--"} núcleos · ${log ?? "--"} hilos`;

  const cores = Array.isArray(d.cpu_per_core) ? d.cpu_per_core : [];
  const coreTemps = Array.isArray(d.cpu_core_temps) ? d.cpu_core_temps : [];
  const acpiZones = Array.isArray(d.cpu_acpi_zones) ? d.cpu_acpi_zones : [];

  if (!cores.length) {
    if (_lastCoreCount !== 0) {
      grid.replaceChildren();
      const hint = document.createElement("div");
      hint.className = "vc-empty-hint";
      hint.textContent = "Sin lecturas por hilo disponibles en este equipo.";
      grid.appendChild(hint);
      _lastCoreCount = 0;
    }
  } else {
    if (_lastCoreCount !== cores.length) {
      grid.replaceChildren();
      for (let i = 0; i < cores.length; i++) {
        const tile = document.createElement("div");
        tile.className = "core-tile";
        tile.innerHTML = `
          <div class="core-tile-head">
            <span class="core-label">CPU ${i}</span>
            <span class="core-temp"></span>
          </div>
          <div class="core-tile-foot">
            <div class="core-bar-track"><div class="core-bar-fill" style="width:0%"></div></div>
            <span class="core-val">0%</span>
          </div>`;
        grid.appendChild(tile);
      }
      _lastCoreCount = cores.length;
    }

    const tiles = grid.children;
    for (let i = 0; i < cores.length && i < tiles.length; i++) {
      const pct = Math.min(100, Math.max(0, Math.round(Number(cores[i]) || 0)));
      const tile = tiles[i];
      tile.classList.toggle("warm", pct >= 60 && pct < 85);
      tile.classList.toggle("hot", pct >= 85);
      const fill = tile.querySelector(".core-bar-fill");
      if (fill) fill.style.width = `${pct}%`;
      const valEl = tile.querySelector(".core-val");
      if (valEl) valEl.textContent = `${pct}%`;
      const tempEl = tile.querySelector(".core-temp");
      if (tempEl) {
        const matched = resolveCoreTempForThread(i, cores.length, phys, coreTemps);
        if (matched && hasNum(matched.temp_c)) {
          tempEl.textContent = `${Math.round(matched.temp_c)} °C`;
          tempEl.classList.add("has-temp");
          tempEl.style.display = "";
        } else {
          tempEl.textContent = "";
          tempEl.classList.remove("has-temp");
          tempEl.style.display = "none";
        }
      }
    }
  }

  const tzBox = document.getElementById("cpu-thermal-zones-box");
  if (tzBox && !_pawnioActionBusy) {
    tzBox.replaceChildren();
    const lbl = document.createElement("span");
    lbl.className = "tz-label";
    lbl.textContent = coreTemps.length ? `Temp. por núcleo (${d.cpu_temp_source || "Sensor"}):` : "Sensores térmicos reales:";
    tzBox.appendChild(lbl);

    if (hasNum(d.cpu_temp) && d.cpu_temp > 0) {
      const pkg = document.createElement("span");
      pkg.className = "tz-pill";
      pkg.textContent = `Paquete CPU: ${d.cpu_temp} °C`;
      tzBox.appendChild(pkg);
    }

    const pills = [...coreTemps, ...acpiZones];
    pills.slice(0, 16).forEach((z) => {
      const pill = document.createElement("span");
      pill.className = "tz-pill";
      pill.textContent = `${z.name}: ${Math.round(z.temp_c)} °C`;
      tzBox.appendChild(pill);
    });

    if (!coreTemps.length) {
      const msr = d.cpu_msr_status || {};
      const note = document.createElement("span");
      note.className = "tz-note";
      if (!msr.pawnio_installed) {
        note.textContent = "Activa el controlador seguro PawnIO (compatible con HVCI) para leer °C por núcleo sin programas externos:";
        tzBox.appendChild(note);
        const btn = document.createElement("button");
        btn.type = "button";
        btn.id = "btn-install-pawnio";
        btn.className = "tz-helper-btn";
        btn.textContent = "Activar °C por núcleo (Instalar PawnIO)";
        btn.onclick = installPawnIODriver;
        tzBox.appendChild(btn);
      } else if (!msr.is_admin) {
        note.textContent = "PawnIO listo · abre VortexCore como Administrador para activar °C por núcleo:";
        tzBox.appendChild(note);
        const btn = document.createElement("button");
        btn.type = "button";
        btn.id = "btn-relaunch-admin";
        btn.className = "tz-helper-btn";
        btn.textContent = "Reiniciar como Administrador";
        btn.onclick = relaunchAsAdmin;
        tzBox.appendChild(btn);
      } else {
        note.textContent = "Esperando lectura nativa de sensores PawnIO…";
        tzBox.appendChild(note);
      }
    }
  }
}

function renderNetworkStats(d) {
  const net = d.network || {};
  const badge = document.getElementById("net-iface-badge");
  if (badge) {
    badge.textContent = net.iface
      ? (hasNum(net.link_mbps) ? `${net.iface} · ${net.link_mbps} Mbps` : net.iface)
      : "Sin conexión";
  }
  const dlEl = document.getElementById("net-dl-speed");
  if (dlEl) dlEl.textContent = formatNetSpeed(net.rx_bps);
  const ulEl = document.getElementById("net-ul-speed");
  if (ulEl) ulEl.textContent = formatNetSpeed(net.tx_bps);
  const pingEl = document.getElementById("net-ping-ms");
  if (pingEl) pingEl.textContent = hasNum(net.ping_ms) ? `${net.ping_ms} ms` : ND;
}

// consumo por app y ping al servidor del juego
let netAppsBusy = false;

function netEscape(s) {
  return String(s ?? "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function netAppTitle(name) {
  return String(name || "").replace(/\.exe$/i, "");
}

function netPingQuality(g) {
  if (!hasNum(g.ping_ms)) return null;
  const j = g.jitter_ms || 0, l = g.loss_pct || 0;
  if (g.ping_ms < 60 && l === 0 && j < 10) return { label: "Conexión buena", color: "#34d399" };
  if (g.ping_ms < 120 && l <= 2 && j < 25) return { label: "Conexión regular", color: "#fbbf24" };
  return { label: "Conexión mala", color: "#f87171" };
}

async function loadNetworkApps() {
  if (netAppsBusy || !document.getElementById("tab-overview")?.classList.contains("active")) return;
  netAppsBusy = true;
  try {
    const res = await fetch(`${API_BASE}/api/network/apps`);
    if (res.ok) renderNetworkApps(await res.json());
  } catch (e) {
  } finally {
    netAppsBusy = false;
  }
}

function renderNetworkApps(st) {
  const gameBox = document.getElementById("net-game");
  const appsBox = document.getElementById("net-apps");
  if (!gameBox || !appsBox) return;
  if (!st || !st.available) {
    const msg = st && st.error === "requiere admin"
      ? "Abre VortexCore como administrador para ver qué apps usan la red y el ping de tu juego."
      : "No se pudo leer el tráfico de red de Windows.";
    gameBox.innerHTML = `<div class="net-empty">${msg}</div>`;
    appsBox.innerHTML = "";
    return;
  }
  const g = st.game;
  if (g) {
    const q = netPingQuality(g);
    let pingHtml, chips = [];
    if (g.responds === false) {
      pingHtml = `<strong style="color:var(--text-tertiary)">--</strong><span>el servidor no responde ping</span>`;
    } else if (!hasNum(g.ping_ms)) {
      pingHtml = `<strong style="color:var(--text-tertiary)">…</strong><span>midiendo</span>`;
    } else {
      pingHtml = `<strong style="color:${q.color}">${g.approx ? "≈" : ""}${g.ping_ms} ms</strong><span>${g.approx ? "ping aproximado" : "ping"}</span>`;
      chips.push(`<span class="net-chip" style="color:${q.color}">${q.label}</span>`);
      chips.push(`<span class="net-chip muted" title="Cuánto varía el ping entre mediciones; más de 10 ms se nota como tirones">Variación ± ${Math.round(g.jitter_ms || 0)} ms</span>`);
      chips.push(`<span class="net-chip muted" title="Mediciones que no recibieron respuesta">Pérdida ${g.loss_pct || 0}%</span>`);
      if (g.approx) chips.push(`<span class="net-chip muted" title="El servidor del juego bloquea el ping, así que se mide hasta el último equipo de red antes del servidor (${netEscape(g.via)}). Suele quedar a pocos ms del ping real.">Medido hasta la entrada del servidor</span>`);
    }
    gameBox.innerHTML = `
      <div class="net-game-box">
        <div class="net-game-name">${netEscape(netAppTitle(g.name))}</div>
        <div class="net-game-ping">${pingHtml}</div>
        <div class="net-game-server">Servidor ${netEscape(g.ip)}:${g.port}</div>
        ${chips.length ? `<div class="net-game-metrics">${chips.join("")}</div>` : ""}
      </div>`;
  } else {
    gameBox.innerHTML = `<div class="net-empty">Abre un juego en línea y aquí verás el ping real a su servidor.</div>`;
  }
  const apps = st.apps || [];
  if (!apps.length) {
    appsBox.innerHTML = `<div class="net-empty">Ninguna app está usando la red ahora.</div>`;
    return;
  }
  const top = Math.max(...apps.map(a => a.down_bps + a.up_bps), 1);
  appsBox.innerHTML = apps.map(a => `
    <div class="net-app" title="${netEscape(a.name)}">
      <span class="net-app-name">${netEscape(netAppTitle(a.name))}</span>
      <span class="net-app-rate down">↓ ${formatNetSpeed(a.down_bps)}</span>
      <span class="net-app-rate">↑ ${formatNetSpeed(a.up_bps)}</span>
      <span class="net-app-bar"><i style="width:${Math.max(3, Math.round(((a.down_bps + a.up_bps) / top) * 100))}%"></i></span>
    </div>`).join("");
}

// 1. telemetria ultra-rapida (500 ms)
let _telemetryBusy = false;
const _sparkHist = { cpu: [], gpu: [] };

function _pushSparkline(kind, val) {
  const arr = _sparkHist[kind];
  if (!arr || !Number.isFinite(val)) return;
  arr.push(val);
  if (arr.length > 45) arr.shift();
  const line = document.getElementById(`${kind}-spark-line`);
  const area = document.getElementById(`${kind}-spark-area`);
  if (!line || !area || arr.length < 2) return;

  const wrap = line.closest(".vc-spark-wrap");
  if (wrap) {
    wrap.classList.remove("temp-warm", "temp-hot");
    if (val >= 82) wrap.classList.add("temp-hot");
    else if (val >= 65) wrap.classList.add("temp-warm");
  }

  const w = 220, h = 34;
  const lo = Math.min(35, ...arr) - 2;
  const hi = Math.max(lo + 15, ...arr) + 2;
  const step = w / Math.max(1, arr.length - 1);
  const pts = arr.map((v, i) => {
    const x = +(i * step).toFixed(1);
    const y = +(h - 3 - ((v - lo) / (hi - lo)) * (h - 7)).toFixed(1);
    return `${x},${y}`;
  });
  const dLine = `M ${pts.join(" L ")}`;
  line.setAttribute("d", dLine);
  area.setAttribute("d", `${dLine} L ${w},${h} L 0,${h} Z`);
}

async function updateTelemetry() {
  if (document.hidden || _telemetryBusy) return;
  _telemetryBusy = true;
  try {
    const res = await fetch(`${API_BASE}/api/telemetry`);
    if (!res.ok) return;
    const d = await res.json();
    overlayTelemetry = d;
    if (document.getElementById("tab-game")?.classList.contains("active")) renderOverlayPreview();

    // 0. deteccion dinamica de hardware real
    if (d.system_specs) {
      const s = d.system_specs;
      const mTitle = document.getElementById("hero-model-title");
      if (mTitle) mTitle.textContent = s.model || s.manufacturer || "Equipo";

      const mSub = document.getElementById("hero-specs-sub");
      if (mSub) mSub.textContent = [s.cpu, s.gpu, s.ram].filter(Boolean).join(" · ");

      const acCpuLine = document.getElementById("ac-cpu-line");
      if (acCpuLine) acCpuLine.textContent = s.cpu || "Procesador: N/D";

      const acGpuLine = document.getElementById("ac-gpu-line");
      if (acGpuLine) acGpuLine.textContent = [s.gpu, s.ram].filter(Boolean).join(" · ") || "Gráficos: N/D";

      const mfgTag = document.getElementById("hsc-tag-mfg");
      if (mfgTag) mfgTag.textContent = s.manufacturer || "";

      deviceLine = [s.model_short || s.manufacturer, s.os].filter(Boolean).join(" · ");
      updateBreadcrumb();

      const fanSub = document.getElementById("hero-fan-sub");
      if (fanSub) {
        fanSub.textContent = s.is_hp
          ? "HP BIOS WMI Activo"
          : s.is_acer
            ? "Acer Nitro / Predator WMI Activo"
            : s.is_lenovo
              ? "Lenovo Gamezone WMI Activo"
              : s.is_asus
                ? "ASUS ATK Thermal WMI Activo"
                : s.is_dell
                  ? "Dell / Alienware AWCC WMI Activo"
                  : `Control Térmico (${s.manufacturer})`;
      }

      const coolLabel = document.getElementById("cooling-hero-label");
      if (coolLabel) {
        coolLabel.textContent = s.is_hp
          ? "Control por BIOS (HP WMI)"
          : s.is_acer
            ? "Control por BIOS (Acer Gaming WMI)"
            : s.is_lenovo
              ? "Control por BIOS (Lenovo Gamezone)"
              : s.is_asus
                ? "Control por BIOS (ASUS WMI)"
                : s.is_dell
                  ? "Control por BIOS (Dell / AWCC)"
                  : `Modo de energía Windows (${s.manufacturer})`;
      }

      const coolDesc = document.getElementById("cooling-hero-desc");
      if (coolDesc) {
        coolDesc.textContent = s.is_hp
          ? 'Llamada directa mediante Opcode 0x27 en `root\\wmi:hpqBIntM` con firma de seguridad "SECU". Compatible nativamente con HP Victus y OMEN.'
          : s.is_acer
            ? 'Control directo mediante `root\\wmi:AcerGamingFunction` (SetGamingFanBehavior / SetGamingFanSpeed). Compatible con Acer Nitro y Predator.'
            : s.is_lenovo
              ? 'Perfil térmico mediante `root\\wmi:LENOVO_GAMEZONE_DATA` (SetSmartFanMode) + modo de energía Windows Modern Standby.'
              : s.is_asus
                ? 'Perfil térmico mediante `root\\wmi:AsusAtkWmi_WMNB` (DEVS/DSTS) + modo de energía Windows Modern Standby.'
                : s.is_dell
                  ? 'Control térmico mediante `root\\wmi:AWCCWmiMethodFunction` (Thermal_Control) + modo de energía Windows Modern Standby.'
                  : `Control universal mediante Windows Power Overlay (Modern Standby), límites de CPU y Turbo Boost sincronizados para ${s.manufacturer}.`;
      }
    }

    // 1. cpu
    const cTemp = hasNum(d.cpu_temp) && d.cpu_temp > 0 ? d.cpu_temp : null;
    const cpuTempEl = document.getElementById("cpu-temp-text");
    if (cpuTempEl) cpuTempEl.textContent = cTemp !== null ? `${cTemp}` : "--";

    const cpuFreqEl = document.getElementById("cpu-freq-text");
    if (cpuFreqEl) cpuFreqEl.textContent = fmtVal(d.cpu_freq, "GHz");

    const cMhz = hasNum(d.cpu_freq_mhz) ? d.cpu_freq_mhz : null;
    const acCpuFreqMhz = document.getElementById("ac-cpu-freq-mhz");
    if (acCpuFreqMhz) acCpuFreqMhz.textContent = fmtVal(cMhz, "MHz");

    const acCpuFreqBar = document.getElementById("ac-cpu-freq-bar");
    if (acCpuFreqBar) acCpuFreqBar.style.width = cMhz !== null ? `${Math.min(100, Math.round((cMhz / 5200) * 100))}%` : "0%";

    const acCpuVolt = document.getElementById("ac-cpu-volt");
    if (acCpuVolt) acCpuVolt.textContent = fmtVal(d.cpu_volt_mv, "mV");

    const cpuLoadEl = document.getElementById("cpu-load-text");
    if (cpuLoadEl) cpuLoadEl.textContent = fmtVal(d.cpu_usage, "%");

    const cpuBarEl = document.getElementById("cpu-progress-bar");
    if (cpuBarEl) cpuBarEl.style.width = `${Math.min(100, Math.max(0, d.cpu_usage || 0))}%`;

    const cpuTachoPct = cTemp !== null ? Math.min(100, Math.max(0, ((cTemp - 30) / (95 - 30)) * 100)) : 0;
    setTachoProgress("cpu-tacho-fill", cpuTachoPct);

    renderCoreDetails(d);
    renderNetworkStats(d);

    // 2. gpu
    const gTemp = hasNum(d.gpu_temp) && d.gpu_temp > 0 ? d.gpu_temp : null;
    const gpuTempEl = document.getElementById("gpu-temp-text");
    if (gpuTempEl) gpuTempEl.textContent = gTemp !== null ? `${gTemp}` : "--";

    // acento termico vivo (frio -> calido -> caliente)
    const peakTemp = Math.max(cTemp || 0, gTemp || 0);
    const thCls = peakTemp >= 78 ? "thermal-hot" : (peakTemp >= 62 ? "thermal-warm" : "thermal-cool");
    if (!document.body.classList.contains(thCls)) {
      document.body.classList.remove("thermal-cool", "thermal-warm", "thermal-hot");
      document.body.classList.add(thCls);
    }

    const gpuLoadEl = document.getElementById("gpu-load-text");
    if (gpuLoadEl) gpuLoadEl.textContent = fmtVal(d.gpu_usage, "%");

    const gpuPowerEl = document.getElementById("gpu-power-text");
    if (gpuPowerEl) gpuPowerEl.textContent = fmtVal(d.gpu_power, "W");

    const gMhz = hasNum(d.gpu_freq_mhz) ? d.gpu_freq_mhz : null;
    const acGpuFreqMhz = document.getElementById("ac-gpu-freq-mhz");
    if (acGpuFreqMhz) acGpuFreqMhz.textContent = fmtVal(gMhz, "MHz");

    const acGpuFreqBar = document.getElementById("ac-gpu-freq-bar");
    if (acGpuFreqBar) acGpuFreqBar.style.width = gMhz !== null ? `${Math.min(100, Math.round((gMhz / 2600) * 100))}%` : "0%";

    const acGpuMemFreq = document.getElementById("ac-gpu-mem-freq");
    if (acGpuMemFreq) acGpuMemFreq.textContent = fmtVal(d.gpu_mem_freq_mhz, "MHz");

    const acGpuVolt = document.getElementById("ac-gpu-volt");
    if (acGpuVolt) acGpuVolt.textContent = fmtVal(d.gpu_volt_mv, "mV");
    const gpuVoltRow = document.getElementById("gpu-volt-row");
    if (gpuVoltRow) gpuVoltRow.hidden = !hasNum(d.gpu_volt_mv);

    const gpuPwrMax = document.getElementById("gpu-power-max");
    if (gpuPwrMax) gpuPwrMax.textContent = fmtVal(d.gpu_power_limit, "W");
    const gpuPwrSep = document.getElementById("gpu-power-sep");
    if (gpuPwrSep) gpuPwrSep.hidden = !hasNum(d.gpu_power_limit);

    const gpuPwrSummary = document.getElementById("gpu-pwr-summary");
    if (gpuPwrSummary) gpuPwrSummary.textContent = fmtVal(d.gpu_power, "W");

    const gpuBarEl = document.getElementById("gpu-progress-bar");
    if (gpuBarEl) gpuBarEl.style.width = `${Math.min(100, Math.max(0, d.gpu_usage || 0))}%`;

    const gpuTachoPct = gTemp !== null ? Math.min(100, Math.max(0, ((gTemp - 30) / (90 - 30)) * 100)) : 0;
    setTachoProgress("gpu-tacho-fill", gpuTachoPct);

    // 3. memoria ram & almacenamiento
    const ramInst = hasNum(d.ram_installed) ? d.ram_installed : null;

    const ramPctEl = document.getElementById("ram-pct-text");
    if (ramPctEl) ramPctEl.textContent = hasNum(d.ram_pct) ? d.ram_pct : "--";

    const hdrRamLbl = document.getElementById("header-ram-label");
    if (hdrRamLbl) hdrRamLbl.textContent = hasNum(d.ram_pct) ? `RAM ${d.ram_pct}% · Liberar` : "Liberar RAM";

    const hdrCpu = document.getElementById("hdr-cpu-temp");
    if (hdrCpu) {
      hdrCpu.textContent = cTemp !== null ? `${cTemp}°` : "--°";
      hdrCpu.className = "hs-value hdr-temp-val" + (cTemp >= 85 ? " hot" : cTemp >= 70 ? " warm" : "");
    }
    const hdrGpu = document.getElementById("hdr-gpu-temp");
    if (hdrGpu) {
      hdrGpu.textContent = gTemp !== null ? `${gTemp}°` : "--°";
      hdrGpu.className = "hs-value hdr-temp-val" + (gTemp >= 85 ? " hot" : gTemp >= 70 ? " warm" : "");
    }
    const hdrPower = document.getElementById("hdr-power-chip");
    if (hdrPower) {
      if (d.power_online === true) {
        hdrPower.textContent = (hasNum(d.battery_pct) && d.battery_pct < 100) ? `AC · ${d.battery_pct}%` : "AC";
      } else if (d.power_online === false) {
        hdrPower.textContent = hasNum(d.battery_pct) ? `Bat ${d.battery_pct}%` : "Batería";
      } else {
        hdrPower.textContent = hasNum(d.battery_pct) ? `${d.battery_pct}%` : "--";
      }
    }

    const ramUsedEl = document.getElementById("ram-used-text");
    if (ramUsedEl) ramUsedEl.textContent = fmtVal(d.ram_used, "GB");

    const ramFreeEl = document.getElementById("ram-free-text");
    if (ramFreeEl) ramFreeEl.textContent = fmtVal(d.ram_free, "GB");

    const acRamRatio = document.getElementById("ac-ram-ratio");
    if (acRamRatio) acRamRatio.textContent = hasNum(d.ram_used) && hasNum(d.ram_total) ? `${d.ram_used} / ${d.ram_total} GB` : ND;

    const acRamSpeed = document.getElementById("ac-ram-speed");
    if (acRamSpeed) acRamSpeed.textContent = fmtVal(d.ram_speed_mts, "MT/s");
    const acRamCached = document.getElementById("ac-ram-cached");
    if (acRamCached) acRamCached.textContent = fmtVal(d.ram_cached, "GB");

    const acDiskText = document.getElementById("ac-disk-text");
    if (acDiskText) {
      acDiskText.textContent = hasNum(d.disk_used_gb) && hasNum(d.disk_total_gb) ? `${d.disk_used_gb} / ${d.disk_total_gb} GB` : ND;
    }

    const acDiskBar = document.getElementById("ac-disk-bar");
    if (acDiskBar) acDiskBar.style.width = hasNum(d.disk_pct) ? `${Math.min(100, Math.max(0, d.disk_pct))}%` : "0%";

    const ramFreeSum = document.getElementById("ram-free-summary");
    if (ramFreeSum) ramFreeSum.textContent = hasNum(d.ram_free) ? `${d.ram_free} GB Libres` : ND;

    const ramBarEl = document.getElementById("ram-progress-bar");
    if (ramBarEl) ramBarEl.style.width = `${d.ram_pct || 0}%`;

    setTachoProgress("ram-tacho-fill", d.ram_pct || 0);

    // detalles en tab booster
    const rInstDeep = document.getElementById("ram-installed-deep");
    if (rInstDeep) rInstDeep.textContent = fmtVal(ramInst, "GB");
    const rUsedDeep = document.getElementById("ram-used-deep");
    if (rUsedDeep) rUsedDeep.textContent = fmtVal(d.ram_used, "GB");
    const rAvailDeep = document.getElementById("ram-avail-deep");
    if (rAvailDeep) rAvailDeep.textContent = fmtVal(d.ram_free, "GB");
    const rCachedDeep = document.getElementById("ram-cached-deep");
    if (rCachedDeep) rCachedDeep.textContent = fmtVal(d.ram_cached, "GB");

    // 4. ventiladores
    // rpm reales leidas del bios (hp). en otras marcas windows no expone los ventiladores -> n/d
    const f1 = hasNum(d.fan1_rpm) && d.fan1_rpm > 0 ? d.fan1_rpm : null;
    const f2 = hasNum(d.fan2_rpm) && d.fan2_rpm > 0 ? d.fan2_rpm : null;
    if (f1 !== null) maxFanRpmSeen = Math.max(maxFanRpmSeen, f1);
    if (f2 !== null) maxFanRpmSeen = Math.max(maxFanRpmSeen, f2);

    const fan1El = document.getElementById("fan1-rpm-text");
    if (fan1El) fan1El.textContent = f1 !== null ? f1 : "--";
    const fan1SubEl = document.getElementById("fan1-rpm-sub");
    if (fan1SubEl) fan1SubEl.textContent = fmtVal(f1, "RPM");

    const fan2El = document.getElementById("fan2-rpm-text");
    if (fan2El) fan2El.textContent = fmtVal(f2, "RPM");

    // escala de la barra: maximo real observado (minimo 5600 rpm, tipico de turbina al 100%)
    const fanPct = f1 !== null ? Math.min(100, Math.round((f1 / maxFanRpmSeen) * 100)) : 0;
    const fan2Pct = f2 !== null ? Math.min(100, Math.round((f2 / maxFanRpmSeen) * 100)) : 0;
    setTachoProgress("fan-tacho-fill", fanPct);
    const fanRingPct = document.getElementById("fan-ring-pct");
    if (fanRingPct) fanRingPct.textContent = f1 !== null ? `${fanPct}%` : "--%";

    const fanBarEl = document.getElementById("fan-progress-bar");
    if (fanBarEl) fanBarEl.style.width = `${fanPct}%`;

    const acFan2Bar = document.getElementById("ac-fan2-bar");
    if (acFan2Bar) acFan2Bar.style.width = `${fan2Pct}%`;

    const acFanDba = document.getElementById("ac-fan-dba");
    if (acFanDba) acFanDba.textContent = fmtVal(d.fan_dba, "dBA");

    const isTurbo = !!(d.fan_mode && (d.fan_mode.includes("TURBO") || d.fan_mode.includes("MAX")));

    const fanChip = document.getElementById("fan-chip");
    const fanChipText = document.getElementById("fan-chip-text");
    const fanCurveText = document.getElementById("fan-curve-text");
    const coolingStatusHero = document.getElementById("cooling-status-hero");

    if (isTurbo) {
      if (fanChip) fanChip.classList.add("turbo-active");
      if (fanChipText) fanChipText.textContent = f1 !== null ? `100% · ${f1}` : "100%";
      if (fanCurveText) fanCurveText.textContent = "Máxima (100%)";
      if (coolingStatusHero) coolingStatusHero.textContent = "Ventiladores al 100%";
    } else {
      if (fanChip) fanChip.classList.remove("turbo-active");
      if (fanChipText) fanChipText.textContent = f1 !== null ? `Auto · ${f1}` : "Auto";
      if (fanCurveText) fanCurveText.textContent = "Automática (BIOS)";
      if (coolingStatusHero) coolingStatusHero.textContent = "Curva Automática de Fábrica (BIOS)";
    }

    // indicador en vivo en el panel de curva de ventilador
    const trackerText = document.getElementById("live-curve-tracker-text");
    if (trackerText) {
      const activeTemp = activeManualSubtab === "gpu" ? gTemp : cTemp;
      const targetLabel = activeManualSubtab === "gpu" ? "GPU" : "CPU";
      const tempTxt = activeTemp !== null ? `${activeTemp}°C` : ND;
      trackerText.textContent = `${targetLabel} ${tempTxt}` + (hasNum(d.fan_target_pct) ? ` · ventilador al ${d.fan_target_pct}%` : "") + (f1 !== null ? ` · ${f1} RPM` : "");
    }

    const profChip = document.getElementById("profile-chip");
    if (profChip && d.current_profile) {
      const key = d.current_profile.toUpperCase();
      profChip.textContent = PROFILE_NAMES[key] || d.current_profile;
    }

    // tarjeta de modo activa = perfil real del motor
    if (d.current_profile) {
      const key = d.current_profile.toUpperCase() === "BALANCED" ? "DEFAULT" : d.current_profile.toUpperCase();
      document.querySelectorAll(".profile-card[data-prof]").forEach(c => {
        c.classList.toggle("active", c.dataset.prof === key);
      });
    }

    // pildoras hero: energia/bateria, auto-eco y watts totales
    const pwrPill = document.getElementById("hero-power-pill");
    if (pwrPill) {
      const pct = hasNum(d.battery_pct) ? `${Math.round(d.battery_pct)}%` : "";
      if (d.on_battery) {
        pwrPill.textContent = pct ? `En batería · ${pct}` : "En batería";
        pwrPill.classList.add("on-battery");
      } else {
        pwrPill.textContent = pct ? `Enchufado · ${pct}` : "Enchufado (AC)";
        pwrPill.classList.remove("on-battery");
      }
    }
    const wattsPill = document.getElementById("hero-watts-pill");
    if (wattsPill) {
      const cw = hasNum(d.cpu_power_w) ? `${Math.round(Number(d.cpu_power_w))} W` : "-- W";
      const gw = hasNum(d.gpu_power) ? `${Math.round(Number(d.gpu_power))} W` : "-- W";
      wattsPill.textContent = `CPU ${cw} · GPU ${gw}`;
    }

    // colores termicos dinamicos + sparklines en vivo (cpu y gpu)
    const _tempClass = (v) => v >= 82 ? "temp-hot" : v >= 65 ? "temp-warm" : "temp-cool";
    const _cpuTempNode = document.getElementById("cpu-temp-text");
    if (_cpuTempNode && cTemp !== null) {
      _cpuTempNode.classList.remove("temp-cool", "temp-warm", "temp-hot");
      _cpuTempNode.classList.add(_tempClass(cTemp));
      const rootStyle = document.documentElement.style;
      if (cTemp >= 82) {
        rootStyle.setProperty("--thermal-accent", "#fb7185");
        rootStyle.setProperty("--thermal-glow", "rgba(244, 63, 94, 0.28)");
      } else if (cTemp >= 65) {
        rootStyle.setProperty("--thermal-accent", "#fbbf24");
        rootStyle.setProperty("--thermal-glow", "rgba(245, 158, 11, 0.24)");
      } else {
        rootStyle.setProperty("--thermal-accent", "#22d3ee");
        rootStyle.setProperty("--thermal-glow", "rgba(34, 211, 238, 0.24)");
      }
      _pushSparkline("cpu", cTemp);
    }
    const gTempVal = hasNum(d.gpu_temp) ? Number(d.gpu_temp) : null;
    const _gpuTempNode = document.getElementById("gpu-temp-text");
    if (_gpuTempNode && gTempVal !== null) {
      _gpuTempNode.classList.remove("temp-cool", "temp-warm", "temp-hot");
      _gpuTempNode.classList.add(_tempClass(gTempVal));
      _pushSparkline("gpu", gTempVal);
    }

    // estado de la cpu segun su temperatura real
    const cpuStatus = document.getElementById("cpu-status-pill");
    if (cpuStatus) {
      const [txt, color] = cTemp === null ? [ND, ""]
        : cTemp < 80 ? ["Normal", "var(--accent-green)"]
        : cTemp < 92 ? ["Caliente", "var(--accent-orange)"]
        : ["Muy caliente", "var(--accent-red)"];
      cpuStatus.textContent = txt;
      cpuStatus.style.setProperty("color", color || "var(--text-tertiary)", "important");
    }

    // 5. hardware intelligence & hero health score
    const healthScore = hasNum(d.health_score) ? d.health_score : "--";
    const healthScoreEl = document.getElementById("intel-health-score");
    if (healthScoreEl) healthScoreEl.textContent = healthScore;

    // anillo y estado del diagnostico (con el indice de salud en vivo)
    const ring = document.getElementById("diag-ring");
    const condBadgeLive = document.getElementById("intel-condition-badge");
    if (ring && hasNum(healthScore)) {
      const level = healthScore >= 85 ? "green" : healthScore >= 70 ? "orange" : "red";
      ring.style.setProperty("--p", healthScore);
      ring.dataset.level = level;
      if (condBadgeLive) {
        condBadgeLive.textContent = healthScore >= 85 ? "Buen estado" : healthScore >= 70 ? "Mejorable" : "Requiere atención";
        condBadgeLive.className = `ih-badge ${level}`;
      }
    }

    const htgScore = document.getElementById("htg-score");
    if (htgScore) htgScore.textContent = `${healthScore}%`;

    const htgFill = document.getElementById("htg-fill");
    if (htgFill) htgFill.style.height = `${hasNum(healthScore) ? healthScore : 0}%`;

    const htgNeedle = document.getElementById("htg-needle");
    if (htgNeedle) htgNeedle.style.bottom = `${hasNum(healthScore) ? healthScore : 0}%`;

    const heroTempSub = document.getElementById("hero-temp-sub");
    if (heroTempSub) heroTempSub.textContent = cTemp === null ? "Temperatura N/D" : (cTemp < 80 ? `Rango Normal (${cTemp}°C)` : `Temperatura Elevada (${cTemp}°C)`);

    const heroRamSub = document.getElementById("hero-ram-sub");
    if (heroRamSub) heroRamSub.textContent = hasNum(d.ram_free) ? `${d.ram_free} GB Libres` : ND;

    // diagnosticos dinamicos
    const diagCpu = document.getElementById("diag-cpu-desc");
    if (diagCpu) {
      diagCpu.textContent = cTemp === null
        ? "Temperatura de CPU no disponible en este equipo."
        : cTemp < 70
        ? `La CPU está a ${cTemp} °C: temperatura normal.`
        : cTemp < 85
        ? `La CPU está a ${cTemp} °C: algo caliente, normal si estás jugando o con mucha carga.`
        : `La CPU está a ${cTemp} °C: muy caliente. Revisa las recomendaciones de abajo.`;
    }

    const diagGpu = document.getElementById("diag-gpu-desc");
    if (diagGpu) {
      if (gTemp !== null) {
        diagGpu.textContent = `La GPU está a ${gTemp} °C` + (hasNum(d.gpu_power) ? ` y consume ${d.gpu_power} W.` : ".");
      } else if (hasNum(d.gpu_usage)) {
        const gpuTitle = (d.system_specs && d.system_specs.gpu) ? d.system_specs.gpu : "Gráfica";
        diagGpu.textContent = `${gpuTitle}: carga actual del ${d.gpu_usage}%` + (hasNum(d.gpu_vram_mb) ? ` (${(d.gpu_vram_mb / 1024).toFixed(1)} GB VRAM dedicada).` : ".");
      } else {
        diagGpu.textContent = "Esta GPU no expone sensor térmico directo a Windows; el uso se monitorea por WDDM.";
      }
    }

    // tarjetas de diagnostico (solo datos reales)
    const setStatus = (id, text, color) => {
      const el = document.getElementById(id);
      if (!el) return;
      el.textContent = text;
      el.classList.remove("green", "orange", "red");
      if (color) el.classList.add(color);
    };
    const setText = (id, text) => { const el = document.getElementById(id); if (el) el.textContent = text; };

    if (cTemp === null) setStatus("diag-cpu-status", ND, "");
    else setStatus("diag-cpu-status", cTemp < 75 ? "Normal" : cTemp < 85 ? "Elevada" : "Crítica", cTemp < 75 ? "green" : cTemp < 85 ? "orange" : "red");

    if (gTemp === null) {
      setStatus("diag-gpu-status", hasNum(d.gpu_usage) ? `${d.gpu_usage}% uso` : ND, hasNum(d.gpu_usage) ? "green" : "");
      setText("diag-gpu-meta", hasNum(d.gpu_vram_mb) ? `VRAM dedicada: ${(d.gpu_vram_mb / 1024).toFixed(1)} GB · Lectura WDDM` : "Sin sensor térmico directo");
    } else {
      setStatus("diag-gpu-status", gTemp < 75 ? "Normal" : gTemp < 85 ? "Elevada" : "Crítica", gTemp < 75 ? "green" : gTemp < 85 ? "orange" : "red");
      setText("diag-gpu-meta", `Límite de potencia: ${fmtVal(d.gpu_power_limit, "W")} • Estado: ${d.gpu_pstate || ND}`);
    }

    if (hasNum(d.ram_pct)) {
      setStatus("diag-ram-status", d.ram_pct < 75 ? "Óptima" : d.ram_pct < 90 ? "Elevada" : "Crítica", d.ram_pct < 75 ? "green" : d.ram_pct < 90 ? "orange" : "red");
      setText("diag-ram-desc", `${d.ram_free} GB disponibles de ${d.ram_total} GB utilizables por Windows (${d.ram_pct}% en uso).`);
    }
    setText("diag-ram-meta", `Instalada: ${fmtVal(ramInst, "GB")} • Velocidad: ${fmtVal(d.ram_speed_mts, "MT/s")} • En caché: ${fmtVal(d.ram_cached, "GB")}`);

    if (d.fans_readable) {
      const fansOk = f1 !== null || f2 !== null;
      const sp = d.system_specs || {};
      const proto = sp.is_hp ? "HP BIOS WMI (hpqBIntM)"
        : sp.is_acer ? "Acer Gaming WMI (AcerGamingFunction)"
        : sp.is_lenovo ? "Lenovo Gamezone WMI"
        : sp.is_asus ? "ASUS ATK WMI"
        : sp.is_dell ? "Dell / Alienware AWCC WMI"
        : "Sensor OEM / PawnIO";
      setStatus("diag-fan-status", fansOk ? "Leyendo" : "Control activo", fansOk ? "green" : "orange");
      setText("diag-fan-desc", fansOk
        ? `Tacómetro real del equipo: Fan 1 ${fmtVal(f1, "RPM")}, Fan 2 ${fmtVal(f2, "RPM")}.`
        : "Este modelo aplica perfiles de ventilación OEM, pero el firmware no expone lectura directa de RPM.");
      setText("diag-fan-meta", `Protocolo: ${proto}`);
    } else {
      setStatus("diag-fan-status", ND, "");
      setText("diag-fan-desc", "Este equipo no expone las RPM de los ventiladores a Windows; los controla el firmware del fabricante.");
      setText("diag-fan-meta", "Tacómetro no disponible");
    }

    setText("gpu-spec-model", (d.system_specs && d.system_specs.gpu) || ND);
    setText("gpu-spec-vram", hasNum(d.gpu_vram_mb) ? `${(d.gpu_vram_mb / 1024).toFixed(1)} GB` : ND);
    setText("gpu-spec-bus", d.gpu_pcie || ND);

    // proteccion termica: solo actua con temperaturas realmente altas y devuelve el control
    // al bios cuando el equipo se enfria (si fue ella la que subio los ventiladores).
    const hot = (cTemp !== null && cTemp >= THERMAL_ON_CPU) || (gTemp !== null && gTemp >= THERMAL_ON_GPU);
    const cool = (cTemp === null || cTemp < THERMAL_OFF) && (gTemp === null || gTemp < THERMAL_OFF);
    if (autoTurboSafety && hot && !isTurbo && !thermalProtectionEngaged) {
      thermalProtectionEngaged = true;
      logConsole(`Temperatura alta (CPU ${cTemp ?? ND} °C, GPU ${gTemp ?? ND} °C): ventiladores al máximo hasta que baje de ${THERMAL_OFF} °C.`);
      triggerFan("max");
    } else if (thermalProtectionEngaged && cool) {
      thermalProtectionEngaged = false;
      logConsole("Temperatura normal de nuevo: ventiladores en automático.");
      triggerFan("auto");
    }

    // 6. dispositivos y bateria en \\\ dispositivos
    if (d.battery_devices) {
      updateBatteryDevices(d.battery_devices);
      checkGamepadConnectivityToast(d.battery_devices);
    }

    // 7. buffer de grafica termica
    cpuHistory.shift();
    cpuHistory.push(cTemp);
    gpuHistory.shift();
    gpuHistory.push(gTemp);
    drawLiveChart();

  } catch (err) {
    // backend inicializando
  } finally {
    _telemetryBusy = false;
  }
}

// 1.1 renderizado de \\\ dispositivos (2.4ghz, bluetooth, mandos, bateria)

function escapeHtml(str) {
  if (str === null || str === undefined) return '';
  return String(str).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#039;");
}

// 13. editar modo manual (cpu: spl/sppt/fppt | gpu: clocks/boost/tgp | curva fan 8 puntos)
let activeManualSubtab = "cpu";
const manualCurveTemps = [30, 49, 57, 62, 70, 80, 90, 100];
let manualCurves = {
  cpu: [10, 16, 23, 29, 34, 39, 55, 67],
  gpu: [8, 14, 23, 30, 40, 45, 63, 73]
};
let manualCurveHistory = [];
let draggingNodeIdx = null;


function drawLiveChart() {
  const canvas = document.getElementById("live-chart");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  const w = canvas.width;
  const h = canvas.height;

  ctx.clearRect(0, 0, w, h);

  // cuadricula sutil
  ctx.strokeStyle = "rgba(255, 255, 255, 0.04)";
  ctx.lineWidth = 1;
  ctx.setLineDash([3, 3]);
  for (let y = 15; y < h; y += 28) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }
  ctx.setLineDash([]);

  function plotSeries(arr, color, glowColor) {
    if (!arr || arr.length === 0) return;
    ctx.beginPath();
    ctx.strokeStyle = color;
    ctx.lineWidth = 2.2;
    ctx.shadowColor = glowColor;
    ctx.shadowBlur = 6;

    const step = w / (arr.length - 1);
    let penUp = true;
    for (let i = 0; i < arr.length; i++) {
      if (arr[i] === null || arr[i] === undefined) { penUp = true; continue; }
      const val = Math.max(30, Math.min(95, arr[i]));
      const y = h - ((val - 30) / (95 - 30)) * (h - 20) - 10;
      const x = i * step;
      if (penUp) { ctx.moveTo(x, y); penUp = false; continue; }

      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    ctx.shadowBlur = 0;
  }

  plotSeries(cpuHistory, "#00f0ff", "rgba(0, 240, 255, 0.6)");
  plotSeries(gpuHistory, "#ff7700", "rgba(255, 119, 0, 0.6)");
}

// 3. control de ventiladores hp wmi
async function triggerFan(mode) {
  logConsole(`Enviando instrucción WMI Opcode 0x27: Modo [${mode.toUpperCase()}]...`);
  try {
    const res = await fetch(`${API_BASE}/api/fan`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mode })
    });
    if (res.ok) {
      logConsole(mode === "max" ? "Turbina forzada al 100% vía BIOS." : "Retorno a curva térmica automática de HP BIOS.");
      if (mode === "max") {
        showToast({
          icon: "fan",
          title: "Turbina 100% Forzada",
          message: "Ventiladores acelerados a máxima potencia vía WMI BIOS.",
          type: "warning"
        });
      } else {
        showToast({
          icon: "refresh",
          title: "Ventilación Automática",
          message: "Retorno a la curva térmica inteligente del BIOS de fábrica.",
          type: "info"
        });
      }
      updateTelemetry();
    }
  } catch (err) {
    logConsole(`Error al comunicar con WMI: ${err.message}`);
  }
}

// 4. perfiles de hardware coordinados
async function applyProfile(name) {
  document.querySelectorAll(".profile-card").forEach(c => {
    c.classList.remove("active");
    if (c.dataset.prof === name) c.classList.add("active");
  });

  const profName = PROFILE_NAMES[name] || name;

  logConsole(`Aplicando perfil coordinado [${profName}] en Windows 11...`);
  try {
    const res = await fetch(`${API_BASE}/api/profile`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ profile: name })
    });
    if (res.ok) {
      logConsole(`Perfil [${profName}] aplicado con éxito (CPU Limits + Turbo Boost + Fans).`);
      showToast({
        icon: name === "PERFORMANCE" ? "rocket" : name === "ECO" ? "leaf" : "zap",
        title: `Perfil ${profName} Activado`,
        message: "Perfil de energía aplicado.",
        type: "success"
      });
      updateTelemetry();
    }
  } catch (err) {
    logConsole(`Error aplicando perfil: ${err.message}`);
  }
}

// 8. temporizador de cooldown de turbina
function setTimer(minutes) {
  cancelTimer();
  secondsRemaining = minutes * 60;
  triggerFan("max");

  timerCountdown = setInterval(() => {
    secondsRemaining--;
    const m = Math.floor(secondsRemaining / 60);
    const s = secondsRemaining % 60;
    const padS = s < 10 ? `0${s}` : s;
    const timerLabel = document.getElementById("timer-live-label");
    if (timerLabel) timerLabel.textContent = `Cooldown en curso: ${m}:${padS} restantes`;

    if (secondsRemaining <= 0) {
      cancelTimer();
      triggerFan("auto");
      logConsole("Temporizador de enfriamiento finalizado. Retornando ventiladores a modo AUTO.");
    }
  }, 1000);

  logConsole(`Temporizador iniciado: ${minutes} minutos a máxima refrigeración.`);
}

function cancelTimer() {
  if (timerCountdown) {
    clearInterval(timerCountdown);
    timerCountdown = null;
  }
  const timerLabel = document.getElementById("timer-live-label");
  if (timerLabel) timerLabel.textContent = "Temporizador inactivo.";
}

// 9. liberar memoria ram
async function purgeMemory() {
  logConsole("Liberando memoria en espera...");
  const btn = document.getElementById("btn-purge");
  const btnMini = document.getElementById("btn-purge-mini");
  const textEl = document.getElementById("purge-btn-text");
  const iconEl = document.getElementById("purge-btn-icon");
  const feedbackEl = document.getElementById("purge-feedback-msg");
  const miniText = document.getElementById("purge-mini-text");
  const miniIcon = document.getElementById("purge-mini-icon");

  if (btn) btn.disabled = true;
  if (btnMini) btnMini.disabled = true;
  if (textEl) textEl.textContent = "Liberando...";
  if (miniText) miniText.textContent = "Liberando...";

  try {
    const res = await fetch(`${API_BASE}/api/clean_ram`, { method: "POST" });
    if (res.ok) {
      const data = await res.json();
      const freedRaw = data.cleaned ? data.cleaned.freed_mb : null;
      const freed = Number.isFinite(freedRaw) ? Math.round(freedRaw) : null;
      const summary = freed !== null ? `Se liberaron ${freed} MB de memoria en espera.` : "Memoria en espera liberada.";
      logConsole(summary);
      showToast({
        icon: "check",
        title: "RAM liberada",
        message: summary,
        type: "success"
      });
      const shortLabel = freed !== null ? `${freed} MB liberados` : "Liberada";
      if (textEl) textEl.textContent = shortLabel;
      if (iconEl) iconEl.innerHTML = ic("check");
      if (miniText) miniText.textContent = shortLabel;
      if (miniIcon) miniIcon.innerHTML = ic("check");
      if (feedbackEl) feedbackEl.textContent = summary;
      setTimeout(updateTelemetry, 400);
      refreshTopProcesses();

      setTimeout(() => {
        if (textEl) textEl.textContent = "Liberar RAM";
        if (iconEl) iconEl.innerHTML = ic("zap");
        if (miniText) miniText.textContent = "Liberar RAM";
        if (miniIcon) miniIcon.innerHTML = ic("zap");
      }, 3500);
    } else {
      logConsole(`No se pudo liberar la RAM (error ${res.status}).`);
      if (textEl) textEl.textContent = "Liberar RAM";
      if (miniText) miniText.textContent = "Liberar RAM";
    }
  } catch (err) {
    logConsole(`Error al liberar la RAM: ${err.message}`);
    if (textEl) textEl.textContent = "Liberar RAM";
    if (miniText) miniText.textContent = "Liberar RAM";
  } finally {
    if (btn) btn.disabled = false;
    if (btnMini) btnMini.disabled = false;
  }
}

// 9.1 consulta de procesos con mayor consumo de ram
async function refreshTopProcesses() {
  const container = document.getElementById("top-procs-list");
  if (!container) return;

  try {
    const res = await fetch(`${API_BASE}/api/top_processes`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    const procs = Array.isArray(data) ? data : (Array.isArray(data?.processes) ? data.processes : []);

    container.replaceChildren();
    if (!procs.length) {
      const empty = document.createElement("div");
      empty.className = "dev-item-loading";
      empty.textContent = "No se encontraron procesos activos";
      container.appendChild(empty);
      return;
    }

    const maxProcMb = Math.max(1, ...procs.map(x => Number(x.memory_mb) || 0));
    procs.forEach((p) => {
      const row = document.createElement("div");
      row.className = "proc-row";
      const pct = Math.min(100, Math.round(((Number(p.memory_mb) || 0) / maxProcMb) * 100));
      row.style.setProperty("--proc-pct", `${pct}%`);

      const left = document.createElement("div");
      left.className = "proc-left";
      const nameEl = document.createElement("span");
      nameEl.className = "proc-name";
      nameEl.textContent = p.name || "Proceso";
      nameEl.title = p.name || "";
      const pidEl = document.createElement("span");
      pidEl.className = "proc-pid";
      pidEl.textContent = `PID: ${p.pid ?? "--"}`;
      left.appendChild(nameEl);
      left.appendChild(pidEl);

      const memEl = document.createElement("span");
      memEl.className = "proc-mem";
      const mb = hasNum(p.memory_mb) ? p.memory_mb : (hasNum(p.mem_mb) ? p.mem_mb : 0);
      memEl.textContent = `${mb} MB`;

      row.appendChild(left);
      row.appendChild(memEl);
      container.appendChild(row);
    });
  } catch (err) {
    container.replaceChildren();
    const fail = document.createElement("div");
    fail.className = "dev-item-loading";
    fail.textContent = "Error al cargar procesos";
    container.appendChild(fail);
  }
}

// 10. toggles: latencia y auto-turbo de seguridad
function toggleLatency() {
  latencyTweakActive = !latencyTweakActive;
  const btn = document.getElementById("btn-latency");
  if (btn) {
    btn.classList.toggle("active", latencyTweakActive);
    btn.textContent = latencyTweakActive ? "Latencia 1 ms: sí" : "Latencia 1 ms: no";
  }
  logConsole(`Resolución de temporizador del sistema: ${latencyTweakActive ? "1.0ms (Baja Latencia Activa)" : "15.6ms (Estándar Windows)"}`);
}

function toggleAutoTurboSafety() {
  autoTurboSafety = !autoTurboSafety;
  const btn = document.getElementById("btn-auto-turbo");
  if (btn) {
    btn.classList.toggle("active", autoTurboSafety);
    btn.textContent = autoTurboSafety ? "Protección: activa" : "Protección: inactiva";
  }
  logConsole(`Protección térmica ${autoTurboSafety ? "activada" : "desactivada"}.`);
  if (!autoTurboSafety && thermalProtectionEngaged) { thermalProtectionEngaged = false; triggerFan("auto"); }
}

// 11. auto-inicio con windows (startup & system tray)

window.addEventListener("DOMContentLoaded", () => {
  const splash = document.getElementById("vortex-boot-splash");
  if (splash) {
    setTimeout(() => {
      splash.classList.add("hide");
      setTimeout(() => splash.remove(), 380);
    }, 180);
  }
  logConsole("VortexCore Hub v7.13.17 listo. Leyendo sensores...");
  initAllManualSliders();
  initManualFanCurve();
  loadManualPreset("mode1");
  updateTelemetry();
  loadNetworkApps();
  setInterval(loadNetworkApps, 2000);
  checkAutostart();
  loadOverlayConfig();
  loadUpdateState();
  setInterval(loadUpdateState, 60000);
  loadGameMode();
  setInterval(loadGameMode, 5000);
  loadTrayConfig();
  setInterval(loadOverlayConfig, 5000);
  refreshTopProcesses();
  refreshAudioMixer();
  refreshAudioDevices();
  setInterval(updateTelemetry, 500);
});

// animacion estilo ps5 al conectar o desconectar mandos
let _ps5PadToastTimer = null;
let _ps5PadLastToastKey = "";
let _ps5PadLastToastAt = 0;
let _knownBackendGamepads = null;

function showGamepadConnectionToast(connected, name, subText) {
  const el = document.getElementById("ps5-pad-toast");
  const title = document.getElementById("ps5-pad-toast-title");
  const sub = document.getElementById("ps5-pad-toast-sub");
  if (!el || !title || !sub) return;
  const cleanName = (name || "Mando inalámbrico").replace(/\s*\(STANDARD GAMEPAD.*?\)/i, "").trim();
  const key = `${connected ? "1" : "0"}:${cleanName.toLowerCase().slice(0, 14)}`;
  const now = Date.now();
  if (key === _ps5PadLastToastKey && now - _ps5PadLastToastAt < 2500) return;
  _ps5PadLastToastKey = key;
  _ps5PadLastToastAt = now;

  el.classList.toggle("is-off", !connected);
  title.textContent = connected ? `${cleanName} conectado` : `${cleanName} desconectado`;
  sub.textContent = subText || (connected ? "Perfil de LED y gatillos aplicado" : "Conexión finalizada");
  el.hidden = false;
  clearTimeout(_ps5PadToastTimer);
  requestAnimationFrame(() => el.classList.add("show"));
  _ps5PadToastTimer = setTimeout(() => {
    el.classList.remove("show");
    setTimeout(() => { if (!el.classList.contains("show")) el.hidden = true; }, 380);
  }, 3400);
}

function checkGamepadConnectivityToast(devs) {
  const pads = (devs || []).filter(d => d.type === "gamepad");
  const currentMap = new Map(pads.map(d => [d.name || "Mando", d]));
  if (_knownBackendGamepads === null) {
    _knownBackendGamepads = currentMap;
    return;
  }
  for (const [name, d] of currentMap) {
    if (!_knownBackendGamepads.has(name)) {
      const pct = typeof d.percent === "number" ? `Batería ${d.percent}% · LED aplicado` : "LED y perfil activos";
      showGamepadConnectionToast(true, name, pct);
    }
  }
  for (const [name] of _knownBackendGamepads) {
    if (!currentMap.has(name)) {
      showGamepadConnectionToast(false, name, "Se perdió la conexión del mando");
    }
  }
  _knownBackendGamepads = currentMap;
}

window.addEventListener("gamepadconnected", (e) => {
  const gp = e.gamepad;
  const nm = (gp && gp.id) ? gp.id : "Mando";
  showGamepadConnectionToast(true, nm, "Listo para jugar · LED aplicado");
  updateTelemetry();
  if (typeof refreshDualSenseState === "function") refreshDualSenseState();
});

window.addEventListener("gamepaddisconnected", (e) => {
  const gp = e.gamepad;
  const nm = (gp && gp.id) ? gp.id : "Mando";
  showGamepadConnectionToast(false, nm, "Mando desconectado");
  updateTelemetry();
  if (typeof refreshDualSenseState === "function") refreshDualSenseState();
});
