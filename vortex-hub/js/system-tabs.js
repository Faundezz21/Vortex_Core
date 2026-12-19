// autoinicio, overlay en juego, modo juego, actualizaciones, diagnostico, salud, arranque y limpieza
async function checkAutostart() {
  try {
    const res = await fetch(`${API_BASE}/api/autostart`);
    if (res.ok) {
      const d = await res.json();
      autostartEnabled = !!d.enabled;
      updateAutostartBtn();
    }
  } catch (err) {}
}

function updateAutostartBtn() {
  const btn = document.getElementById("btn-autostart");
  const lbl = document.getElementById("btn-autostart-label");
  if (btn) {
    btn.classList.toggle("active", autostartEnabled);
    btn.setAttribute("aria-checked", autostartEnabled ? "true" : "false");
  }
  if (lbl) {
    lbl.textContent = autostartEnabled ? "Activado" : "Apagado";
  }
}

async function toggleAutostart() {
  const next = !autostartEnabled;
  logConsole(`Configurando auto-inicio con Windows: [${next ? "ACTIVADO" : "DESACTIVADO"}]...`);
  try {
    const res = await fetch(`${API_BASE}/api/autostart`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ enabled: next })
    });
    if (res.ok) {
      const d = await res.json();
      autostartEnabled = !!d.enabled;
      updateAutostartBtn();
      logConsole(autostartEnabled ? "VortexCore Hub iniciará minimizado en la bandeja al encender Windows." : "Auto-inicio con Windows desactivado.");
    }
  } catch (err) {
    logConsole(`Error en auto-inicio: ${err.message}`);
  }
}

// overlay en juego
let overlayCfg = { enabled: false, corner: "tl", size: "m", opacity: 85, only_games: true, style: "integrated", items: [] };
let overlayTelemetry = null;
// colores de la vista previa de cada tema del hud
const HUD_THEMES = {
  ps5: { name: "PlayStation 5", bg: "14,18,30", label: "#94a3b8", accent: "#60a5fa", border: "rgba(255,255,255,.16)", r: 1, font: "'Segoe UI'" },
  vortex: { name: "Vortex", bg: "12,16,24", label: "#8b95a9", accent: "#00e5ff", border: "rgba(255,255,255,.14)", r: 1, font: "'Segoe UI'" },
  tactico: { name: "Táctico", bg: "18,18,16", label: "#f2a900", accent: "#f2a900", border: "rgba(242,169,0,.45)", r: 0.15, font: "Bahnschrift", stripe: "#f2a900" },
  arena: { name: "Arena", bg: "11,18,52", label: "#5cb8ff", accent: "#3b9cff", border: "rgba(127,184,255,.4)", r: 1, font: "Bahnschrift", stripe: "#2e8bff", stripe2: "#ff7a1a" },
  ops: { name: "Operaciones", bg: "28,36,46", label: "#e0a33f", accent: "#e0a33f", border: "rgba(255,255,255,.12)", r: 0.25, font: "Bahnschrift", topline: "#e0a33f" },
  pixel: { name: "Pixel", bg: "30,30,30", label: "#ffff55", accent: "#55ff55", border: "#555", r: 0, font: "Consolas", shadow: "1px 1px 0 #3f3f3f" },
  competitivo: { name: "Competitivo", bg: "15,25,35", label: "#ff4655", accent: "#ff4655", border: "rgba(255,70,85,.4)", r: 0.1, font: "Bahnschrift", stripe: "#ff4655" },
};
const overlayFpsDemo = [138, 142, 140, 144, 139, 131, 136, 143, 141, 144, 137, 140, 128, 135, 142, 144, 141, 139, 143, 140];

let spotifyCfg = { enabled: false, corner: "tr", opacity: 88, only_when_playing: false, track: null, volume: null };

async function loadOverlayConfig() {
  try {
    const res = await fetch(`${API_BASE}/api/overlay`);
    if (res.ok) {
      overlayCfg = await res.json();
      renderOverlayConfig();
    }
  } catch (err) {}
  loadSpotifyOverlayConfig();
}

async function loadSpotifyOverlayConfig() {
  try {
    const res = await fetch(`${API_BASE}/api/spotify_overlay`);
    if (res.ok) {
      spotifyCfg = await res.json();
      renderSpotifyOverlayConfig();
    }
  } catch (err) {}
}

function renderSpotifyOverlayConfig() {
  const btn = document.getElementById("btn-sp-overlay");
  if (!btn) return;
  const on = !!spotifyCfg.enabled;
  btn.setAttribute("aria-checked", on ? "true" : "false");
  btn.classList.toggle("active", on);
  const lbl = document.getElementById("btn-sp-overlay-label");
  if (lbl) lbl.textContent = on ? "Activado" : "Apagado";
  const op = document.getElementById("sp-opacity");
  if (op && document.activeElement !== op) op.value = spotifyCfg.opacity ?? 88;
  const opVal = document.getElementById("sp-opacity-val");
  if (opVal) opVal.textContent = `${spotifyCfg.opacity ?? 88}%`;
  const only = document.getElementById("sp-only-playing");
  if (only) only.checked = !!spotifyCfg.only_when_playing;
  const hideClosed = document.getElementById("sp-hide-closed");
  if (hideClosed) hideClosed.checked = spotifyCfg.hide_when_closed !== false;
  const clickThrough = document.getElementById("sp-click-through");
  if (clickThrough) clickThrough.checked = !!spotifyCfg.click_through_in_games;
  document.querySelectorAll("#sp-overlay-pos [data-corner]").forEach(b => b.classList.toggle("active", b.dataset.corner === spotifyCfg.corner));
  const np = document.getElementById("sp-now-playing");
  if (np && spotifyCfg.track) {
    const t = spotifyCfg.track;
    np.textContent = t.playing ? `${t.title} — ${t.artist}` : (t.title || "Spotify en espera");
  }
  const vv = document.getElementById("sp-vol-val");
  if (vv) {
    vv.textContent = spotifyCfg.muted ? "MUTE" : (spotifyCfg.volume != null ? `${spotifyCfg.volume}%` : "--%");
    vv.style.color = spotifyCfg.muted ? "#f87171" : "";
  }
}

async function setSpotifyOverlay(patch) {
  Object.assign(spotifyCfg, patch);
  renderSpotifyOverlayConfig();
  try {
    const res = await fetch(`${API_BASE}/api/spotify_overlay`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch)
    });
    if (res.ok) {
      spotifyCfg = await res.json();
      renderSpotifyOverlayConfig();
    }
  } catch (err) {}
}

function toggleSpotifyOverlay() {
  setSpotifyOverlay({ enabled: !spotifyCfg.enabled });
}

function spotifyHudAction(action) {
  setSpotifyOverlay({ action });
}

setInterval(() => {
  if (document.visibilityState !== "visible") return;
  const panel = document.getElementById("sp-now-playing");
  if (!panel || !panel.offsetParent) return;
  loadSpotifyOverlayConfig();
}, 2500);

function ovTempColor(t, warn = 80, hot = 90) {
  if (t == null) return "#8b95a8";
  if (t >= hot) return "#f87171";
  if (t >= warn) return "#fbbf24";
  return "#34d399";
}

function ovNum(v) {
  const n = parseFloat(v);
  return Number.isFinite(n) ? n : null;
}

// dibuja una replica del overlay real dentro de la pantalla en miniatura
function renderOverlayPreview() {
  const box = document.getElementById("overlay-preview");
  if (!box) return;
  const t = overlayTelemetry || {};
  const items = overlayCfg.items || [];
  const scale = { s: 0.85, m: 1, l: 1.22 }[overlayCfg.size] || 1;
  box.style.setProperty("--ov-alpha", (Math.min(245, overlayCfg.opacity * 2.45) / 255).toFixed(2));
  const centered = ["tc", "bc"].includes(overlayCfg.corner);
  box.style.transform = `${centered ? "translateX(-50%) " : ""}scale(${scale})`;
  const hudStyle = overlayCfg.style || "integrated";
  box.classList.toggle("ovp-compact", hudStyle === "compact" || hudStyle === "integrated");
  box.classList.toggle("ovp-integrated", hudStyle === "integrated");
  const themeKey = (overlayCfg.theme || "auto") === "auto" ? (overlayCfg.active_theme || "vortex") : overlayCfg.theme;
  const th = HUD_THEMES[themeKey] || HUD_THEMES.vortex;
  box.style.setProperty("--hud-bg", th.bg);
  box.style.setProperty("--hud-label", th.label);
  box.style.setProperty("--hud-accent", th.accent);
  box.style.setProperty("--hud-border", th.border);
  box.style.setProperty("--hud-r", th.r);
  box.style.setProperty("--hud-font", th.font);
  box.style.setProperty("--hud-stripe", th.stripe || "transparent");
  box.style.setProperty("--hud-stripe2", th.stripe2 || "transparent");
  box.style.setProperty("--hud-topline", th.topline || "transparent");
  box.style.setProperty("--hud-shadow", th.shadow || "none");
  if (hudStyle === "compact" || hudStyle === "integrated") {
    // franja de una linea con micro-capsulas de cristal igual al overlay real
    const seg = (label, val, color, extra, dotColor, alertColor) => {
      const alertStyle = alertColor ? ` style="--chip-alert:${alertColor}"` : "";
      const dot = dotColor && hudStyle !== "integrated" ? `<span class="ovp-sdot" style="--c:${dotColor}"></span>` : "";
      return `<span class="ovp-seg${alertColor ? " is-alert" : ""}"${alertStyle}>${dot}${label ? `<em>${label}</em>` : ""}<b style="color:${color}">${val}</b>${extra ? `<i>${extra}</i>` : ""}</span>`;
    };
    const parts = [];
    if (items.includes("fps")) parts.push(`<span class="ovp-seg">${hudStyle !== "integrated" ? '<span class="ovp-sdot" style="--c:#34d399"></span>' : ""}<b class="big" style="color:#34d399">144</b><em>FPS</em><i>6.9ms</i></span>`);
    if (items.includes("cpu")) {
      const tc = ovNum(t.cpu_temp), u = ovNum(t.cpu_usage);
      const col = ovTempColor(tc, 85, 95);
      const isAlert = tc != null && tc >= 85;
      parts.push(seg("CPU", tc != null ? `${Math.round(tc)}°` : "--", isAlert ? col : "#f4f6fa", u != null ? `${Math.round(u)}%` : "", col, isAlert ? col : ""));
    }
    if (items.includes("gpu")) {
      const tg = ovNum(t.gpu_temp), u = ovNum(t.gpu_usage);
      const col = ovTempColor(tg, 78, 87);
      const isAlert = tg != null && tg >= 78;
      parts.push(seg("GPU", tg != null ? `${Math.round(tg)}°` : "--", isAlert ? col : "#f4f6fa", u != null ? `${Math.round(u)}%` : "", col, isAlert ? col : ""));
    }
    if (items.includes("vram")) { const vu = ovNum(t.gpu_vram_used_mb), vt = ovNum(t.gpu_vram_total_mb); if (vu != null && vt) { const vp = Math.round(100 * vu / vt); const bc = vp >= 90 ? "#f87171" : vp >= 78 ? "#fbbf24" : th.accent; parts.push(seg("VRAM", `<span class="ovp-bar" style="--bar-pct:${vp}%;--bar-col:${bc}">${(vu / 1024).toFixed(1)}/${Math.round(vt / 1024)}G</span>`, "#f4f6fa")); } }
    if (items.includes("ram")) { const pct = ovNum(t.ram_pct); const rp = pct != null ? Math.round(pct) : 0; const bc = rp >= 90 ? "#f87171" : rp >= 78 ? "#fbbf24" : th.accent; parts.push(seg("RAM", pct != null ? `<span class="ovp-bar" style="--bar-pct:${rp}%;--bar-col:${bc}">${rp}%</span>` : "--", "#f4f6fa")); }
    if (items.includes("fan")) { const r = [ovNum(t.fan1_rpm), ovNum(t.fan2_rpm)].filter(v => v); if (r.length) parts.push(seg("FAN", r.map(v => (v / 1000).toFixed(1) + "k").join(" · "), "#f4f6fa")); }
    if (items.includes("bat")) {
      const devs = (t.battery_devices || []).filter(d => !["battery", "laptop", "desktop"].includes(d.type) && ovNum(d.percent) != null);
      const iconFor = kind => {
        if (kind === "headphone") return '<svg class="ovp-ico" viewBox="0 0 16 16"><path d="M3 9v3a1.5 1.5 0 0 0 3 0V9.5A1.5 1.5 0 0 0 4.5 8H3a5 5 0 0 1 10 0h-1.5A1.5 1.5 0 0 0 10 9.5V12a1.5 1.5 0 0 0 3 0V9"/></svg>';
        if (kind === "mouse") return '<svg class="ovp-ico" viewBox="0 0 16 16"><rect x="4.5" y="2" width="7" height="12" rx="3.5"/><path d="M8 4.5v2.5"/></svg>';
        if (kind === "keyboard") return '<svg class="ovp-ico" viewBox="0 0 16 16"><rect x="1.5" y="4" width="13" height="8" rx="1.5"/><path d="M4 7h1m2 0h2m2 0h1M4.5 9.5h7"/></svg>';
        return '<svg class="ovp-ico" viewBox="0 0 16 16"><path d="M4.5 4.5h7A2.8 2.8 0 0 1 14.3 7l.4 2.8a1.9 1.9 0 0 1-3.4 1.3L10 9.5H6l-1.3 1.6a1.9 1.9 0 0 1-3.4-1.3L1.7 7a2.8 2.8 0 0 1 2.8-2.5Z"/><path d="M4.5 7h2M5.5 6v2"/><circle cx="10.5" cy="6.8" r=".6" fill="currentColor"/><circle cx="11.8" cy="7.8" r=".6" fill="currentColor"/></svg>';
      };
      const kindFor = d => {
        const dt = (d.type || "").toLowerCase(), nm = (d.name || "").toLowerCase();
        if (dt === "gamepad" || /dualsense|dualshock|xbox|controller|gamepad|mando/.test(nm)) return "gamepad";
        if (dt === "headphone" || /head|auric|barracuda|arctis|cloud/.test(nm)) return "headphone";
        if (dt === "mouse") return "mouse";
        if (dt === "keyboard") return "keyboard";
        return "gamepad";
      };
      const list = devs.length ? devs.slice(0, 2).map(d => ({ k: kindFor(d), p: Math.round(ovNum(d.percent)) })) : [{ k: "gamepad", p: 92 }, { k: "headphone", p: 68 }];
      const badges = list.map(x => `<span class="ovp-bat-item">${iconFor(x.k)}<b>${x.p}%</b></span>`).join('<span class="ovp-bat-sep"></span>');
      parts.push(`<span class="ovp-seg ovp-bat-seg">${badges}</span>`);
    }
    if (items.includes("sys")) { const now = new Date(); parts.push(seg(t.on_battery && t.battery_pct != null ? "BAT" : "", t.on_battery && t.battery_pct != null ? `${t.battery_pct}%` : "", "#fbbf24", `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`)); }
    let strip = parts.join("") || `<span class="ovp-seg"><em>Sin datos</em></span>`;
    // en el estilo integrado lo normal va en blanco y solo se colorean las alertas
    if (hudStyle === "integrated") strip = strip.replaceAll("#34d399", "#f4f6fa");
    box.innerHTML = strip;
    _fitOverlayPreview(box, scale, centered);
    return;
  }
  let html = "";
  if (items.includes("fps")) {
    const max = Math.max(...overlayFpsDemo) + 4, min = Math.min(...overlayFpsDemo) - 12;
    const pts = overlayFpsDemo.map((v, i) => `${(i / (overlayFpsDemo.length - 1)) * 100},${14 - ((v - min) / (max - min)) * 14}`).join(" ");
    html += `
      <div class="ovp-head"><span><i class="ovp-dot"></i>VORTEX</span><span>Tu juego</span></div>
      <div class="ovp-fps">
        <div class="ovp-fps-num">144<small>FPS</small></div>
        <div class="ovp-fps-side"><b>6.9 ms</b>1% low 118</div>
      </div>
      <div class="ovp-chart"><svg viewBox="0 0 100 14" preserveAspectRatio="none">
        <polygon points="0,14 ${pts} 100,14" fill="rgba(52,211,153,0.18)"/>
        <polyline points="${pts}" fill="none" stroke="#34d399" stroke-width="1.2" vector-effect="non-scaling-stroke"/>
      </svg></div>`;
  }
  const tiles = [];
  const gauge = (label, main, mainColor, pct, sub) => {
    const frac = pct == null ? 0 : Math.max(0, Math.min(100, pct));
    return `<div class="ovp-tile">
      <div class="ovp-ring" style="--p:${frac}"><span>${pct == null ? "--" : Math.round(pct) + "%"}</span></div>
      <div class="ovp-tile-txt"><em>${label}</em><b style="color:${mainColor}">${main}</b><small>${sub || ""}</small></div>
    </div>`;
  };
  if (items.includes("cpu")) {
    const u = ovNum(t.cpu_usage), tc = ovNum(t.cpu_temp), g = ovNum(t.cpu_freq);
    tiles.push(gauge("CPU", tc != null ? `${Math.round(tc)}°C` : "--", ovTempColor(tc), u, g ? `${g.toFixed(1)} GHz` : ""));
  }
  if (items.includes("gpu")) {
    const u = ovNum(t.gpu_usage), tg = ovNum(t.gpu_temp), w = ovNum(t.gpu_power);
    tiles.push(gauge("GPU", tg != null ? `${Math.round(tg)}°C` : "--", ovTempColor(tg), u, w != null ? `${Math.round(w)} W` : ""));
  }
  if (items.includes("ram")) {
    const used = ovNum(t.ram_used), total = ovNum(t.ram_total), pct = ovNum(t.ram_pct);
    tiles.push(gauge("RAM", used != null ? `${used.toFixed(1)} GB` : "--", "#f4f6fa", pct, total ? `de ${Math.round(total)} GB` : ""));
  }
  if (items.includes("fan")) {
    const fans = [["CPU", ovNum(t.fan1_rpm)], ["GPU", ovNum(t.fan2_rpm)]].filter(f => f[1]);
    if (fans.length) {
      tiles.push(`<div class="ovp-tile ovp-fans"><em>VENTILADORES</em><div class="ovp-fan-list">${fans.map(([n, r]) => `
        <div class="ovp-fan"><span><i>${n}</i><b>${Math.round(r)} rpm</b></span><u><s style="width:${Math.min(100, (r / 6000) * 100)}%"></s></u></div>`).join("")}</div></div>`);
    }
  }
  if (tiles.length % 2 === 1) tiles[tiles.length - 1] = tiles[tiles.length - 1].replace('class="ovp-tile', 'class="ovp-tile ovp-wide');
  if (tiles.length) html += `<div class="ovp-grid">${tiles.join("")}</div>`;
  box.innerHTML = html || `<div class="ovp-head"><span>Sin datos seleccionados</span></div>`;
  _fitOverlayPreview(box, scale, centered);
}

// ajusta automaticamente la escala de la vista previa para que el hud completo quepa dentro del monitor
function _fitOverlayPreview(box, baseScale, centered) {
  const stage = box.parentElement;
  if (!stage || !stage.clientWidth || !stage.clientHeight) return;
  const maxW = stage.clientWidth * 0.94;
  const maxH = stage.clientHeight * 0.90;
  const fitW = box.scrollWidth > 0 ? maxW / box.scrollWidth : baseScale;
  const fitH = box.scrollHeight > 0 ? maxH / box.scrollHeight : baseScale;
  const eff = Math.max(0.45, Math.min(baseScale, fitW, fitH));
  box.style.transform = `${centered ? "translateX(-50%) " : ""}scale(${eff.toFixed(3)})`;
}

function previewOverlayOpacity(val) {
  overlayCfg.opacity = Number(val);
  const lbl = document.getElementById("overlay-opacity-val");
  if (lbl) lbl.textContent = `${val}%`;
  renderOverlayPreview();
}

function renderOverlayConfig() {
  const btn = document.getElementById("btn-overlay");
  if (!btn) return;
  btn.classList.toggle("active", !!overlayCfg.enabled);
  btn.setAttribute("aria-checked", overlayCfg.enabled ? "true" : "false");
  document.getElementById("btn-overlay-label").textContent = overlayCfg.enabled ? "Encendido" : "Apagado";
  const stage = document.getElementById("overlay-stage");
  stage.dataset.corner = overlayCfg.corner;
  stage.classList.toggle("is-off", !overlayCfg.enabled);
  const themeKey = (overlayCfg.theme === "auto" ? overlayCfg.active_theme : overlayCfg.theme) || "vortex";
  const themeObj = HUD_THEMES[themeKey] || HUD_THEMES.vortex;
  const frame = stage.closest(".ps5-monitor-frame");
  if (frame) frame.style.setProperty("--stage-glow", `${themeObj.accent}44`);
  const heroBadge = document.getElementById("ov-hero-mode-badge");
  if (heroBadge) {
    heroBadge.classList.toggle("is-active", !!overlayCfg.enabled);
    heroBadge.textContent = overlayCfg.enabled ? `HUD activo · ${themeObj.name}` : "HUD en espera";
  }
  document.querySelectorAll("#overlay-theme [data-theme]").forEach(b => b.classList.toggle("active", b.dataset.theme === (overlayCfg.theme || "auto")));
  const hint = document.getElementById("overlay-theme-hint");
  if (hint && (overlayCfg.theme || "auto") === "auto" && overlayCfg.active_theme) {
    hint.dataset.active = `Ahora: ${(HUD_THEMES[overlayCfg.active_theme] || HUD_THEMES.vortex).name}`;
  }
  document.querySelectorAll("#overlay-style [data-style]").forEach(b => b.classList.toggle("active", b.dataset.style === (overlayCfg.style || "integrated")));
  document.querySelectorAll("#overlay-size [data-size]").forEach(b => b.classList.toggle("active", b.dataset.size === overlayCfg.size));
  document.querySelectorAll("#overlay-items [data-item]").forEach(b => b.classList.toggle("active", (overlayCfg.items || []).includes(b.dataset.item)));
  const op = document.getElementById("overlay-opacity");
  if (op && document.activeElement !== op) op.value = overlayCfg.opacity;
  document.getElementById("overlay-opacity-val").textContent = `${overlayCfg.opacity}%`;
  document.getElementById("overlay-only-games").checked = !!overlayCfg.only_games;
  const hk = document.getElementById("overlay-hotkey");
  if (hk && overlayCfg.hotkey) hk.innerHTML = overlayCfg.hotkey.split("+").map(k => `<kbd>${k}</kbd>`).join("+");
  const hkKeys = document.getElementById("overlay-hk-keys");
  if (hkKeys && overlayCfg.hotkey && !hotkeyRecording) hkKeys.innerHTML = overlayCfg.hotkey.split("+").map(k => `<kbd>${k}</kbd>`).join("+");
  document.querySelectorAll("#overlay-pos [data-corner]").forEach(b => b.classList.toggle("active", b.dataset.corner === overlayCfg.corner));
  const st = document.getElementById("overlay-status");
  if (st) {
    const notes = [];
    if (!overlayCfg.fps_available) notes.push(`<span class="warn">Medidor de FPS no encontrado</span>`);
    else if (overlayCfg.fps_error) notes.push(`<span class="warn">FPS: ${overlayCfg.fps_error.toLowerCase().includes("access") ? "abre la app como administrador" : overlayCfg.fps_error}</span>`);
    else notes.push(`<span class="ok">Medidor de FPS listo</span>`);
    if (overlayCfg.hotkey_ok === false) notes.push(`<span class="warn">Otro programa usa el atajo</span>`);
    st.innerHTML = notes.join("");
  }
  renderOverlayPreview();
}

async function setOverlay(patch) {
  // el atajo se muestra recien cuando el servidor lo valida
  const { hotkey, ...local } = patch;
  Object.assign(overlayCfg, local);
  renderOverlayConfig();
  try {
    const res = await fetch(`${API_BASE}/api/overlay`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch)
    });
    if (res.ok) {
      overlayCfg = await res.json();
      renderOverlayConfig();
    }
  } catch (err) {
    logConsole(`Error en overlay: ${err.message}`);
  }
}

function toggleOverlay() {
  setOverlay({ enabled: !overlayCfg.enabled }).then(() => {
    logConsole(overlayCfg.enabled ? `Overlay en juego activado (${overlayCfg.hotkey || "atajo"} para ocultarlo).` : "Overlay en juego desactivado.");
  });
}

// graba un atajo nuevo presionando la combinacion en la ventana
let hotkeyRecording = false;

function recordHotkey() {
  if (hotkeyRecording) return;
  hotkeyRecording = true;
  const btn = document.getElementById("btn-hk-record");
  const keys = document.getElementById("overlay-hk-keys");
  const hint = document.getElementById("overlay-hk-hint");
  const defaultHint = "Usa Ctrl, Alt o Shift con otra tecla, o una tecla sola como F8, Insert o Inicio";
  btn.textContent = "Cancelar";
  btn.onclick = () => finish(null);
  keys.classList.add("listening");
  hint.textContent = "Mantén Ctrl, Alt o Shift y presiona otra tecla. Esc para cancelar.";
  hint.classList.remove("warn");
  const modOnly = ["Control", "Shift", "Alt", "Meta", "AltGraph"];
  // teclas que sirven solas (iguales a las que acepta el motor)
  const soloKeys = new Set([0x13, 0x21, 0x22, 0x23, 0x24, 0x2D, 0x91, ...Array.from({ length: 16 }, (_, i) => 0x60 + i)]);
  // vista en vivo de lo que se esta presionando
  function preview(e) {
    const parts = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Win");
    keys.innerHTML = parts.length
      ? parts.map(k => `<kbd>${k}</kbd>`).join("+") + `+<span class="ov-hk-listen">…</span>`
      : `<span class="ov-hk-listen">Presiona la combinación…</span>`;
  }
  preview({});
  function finish(hotkey) {
    document.removeEventListener("keydown", onKey, true);
    document.removeEventListener("keyup", onKeyUp, true);
    hotkeyRecording = false;
    keys.classList.remove("listening");
    btn.textContent = "Cambiar";
    btn.onclick = recordHotkey;
    hint.textContent = defaultHint;
    hint.classList.remove("warn");
    if (hotkey) setOverlay({ hotkey }).then(() => {
      if (overlayCfg.hotkey_ok === false) { hint.textContent = "Otro programa ya usa ese atajo; prueba con otra combinación"; hint.classList.add("warn"); }
      else logConsole(`Atajo del overlay cambiado a ${overlayCfg.hotkey}.`);
    });
    else renderOverlayConfig();
  }
  function warn(msg) {
    // avisa sin cancelar: sigue escuchando hasta una combinacion valida
    hint.textContent = msg;
    hint.classList.add("warn");
  }
  function onKeyUp(e) {
    if (modOnly.includes(e.key)) preview(e);
  }
  function onKey(e) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return finish(null);
    if (modOnly.includes(e.key)) return preview(e);
    const mods = (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
    const vk = e.keyCode;
    const isF = vk >= 0x70 && vk <= 0x87;
    if (vk === 0x7B) return warn("F12 la reserva Windows; elige otra tecla");
    if (!mods && !isF && !soloKeys.has(vk)) return warn(`"${e.key.length === 1 ? e.key.toUpperCase() : e.key}" sola interfiere con el juego: mantén Ctrl, Alt o Shift y presiónala de nuevo`);
    finish({ mods, vk });
  }
  document.addEventListener("keydown", onKey, true);
  document.addEventListener("keyup", onKeyUp, true);
}

function toggleOverlayItem(item) {
  const items = new Set(overlayCfg.items || []);
  if (items.has(item)) items.delete(item); else items.add(item);
  setOverlay({ items: ["fps", "cpu", "gpu", "vram", "ram", "fan", "bat", "sys"].filter(i => items.has(i)) });
}

// informe de ventiladores para equipos sin soporte
async function runFanDiagnose() {
  const btn = document.getElementById("btn-fan-diag");
  const out = document.getElementById("fan-diag-out");
  const sum = document.getElementById("fan-diag-summary");
  const det = document.getElementById("fan-diag-details");
  btn.disabled = true;
  btn.textContent = "Generando…";
  try {
    const res = await fetch(`${API_BASE}/api/fans/diagnose`);
    const data = await res.json();
    if (sum) {
      sum.replaceChildren();
      const rpm = data.rpm_actuales || {};
      const rpmTxt = (rpm.cpu || rpm.gpu)
        ? `CPU ${rpm.cpu ?? "--"} · GPU ${rpm.gpu ?? "--"} RPM`
        : "No detectadas";
      const tiles = [
        { k: "Estado", v: data.ventiladores_soportados ? "Control activo" : "Sin soporte WMI", cls: data.ventiladores_soportados ? "ok" : "warn" },
        { k: "Equipo", v: data.modelo || data.marca_detectada || "Equipo", cls: "" },
        { k: "Ventiladores", v: rpmTxt, cls: "" },
        { k: "Permisos", v: data.es_admin ? "Administrador" : "Estándar", cls: data.es_admin ? "ok" : "warn" },
      ];
      tiles.forEach(t => {
        const box = document.createElement("div");
        box.className = "fan-diag-tile";
        const sp = document.createElement("span");
        sp.textContent = t.k;
        const st = document.createElement("strong");
        if (t.cls) st.className = t.cls;
        st.textContent = t.v;
        box.appendChild(sp);
        box.appendChild(st);
        sum.appendChild(box);
      });
      sum.hidden = false;
    }
    out.textContent = JSON.stringify(data, null, 2);
    if (det) {
      det.hidden = false;
      det.open = false;
    }
    const extra = document.getElementById("fan-diag-extra");
    if (extra) extra.hidden = false;
  } catch (e) {
    out.textContent = `No se pudo generar el informe: ${e.message}`;
    if (det) {
      det.hidden = false;
      det.open = true;
    }
  } finally {
    btn.disabled = false;
    btn.textContent = "Comprobar ventiladores";
  }
}

async function sendFanReport(action) {
  try {
    const res = await fetch(`${API_BASE}/api/fans/report`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action })
    });
    const d = await res.json();
    if (!res.ok) throw new Error(d.message || "error");
    showToast(action === "save"
      ? { icon: "check-circle", title: "Informe guardado", message: `Quedó en tu Escritorio: ${d.path.split(/[\\/]/).pop()}`, type: "success", duration: 6000 }
      : { icon: "check-circle", title: "Reporte abierto", message: "Revisa el texto en GitHub y presiona Submit para enviarlo.", type: "success", duration: 6000 });
  } catch (e) {
    showToast({ icon: "alert", title: "Informe", message: `No se pudo completar: ${e.message}`, type: "error" });
  }
}

async function copyFanDiagnose() {
  const text = document.getElementById("fan-diag-out").textContent;
  try {
    await navigator.clipboard.writeText(text);
    showToast({ icon: "check-circle", title: "Informe copiado", message: "Pégalo en un mensaje o en un issue de GitHub.", type: "success" });
  } catch (e) {
    showToast({ icon: "alert", title: "No se pudo copiar", message: "Selecciona el texto y cópialo a mano.", type: "error" });
  }
}

// modo juego automatico
let gameModeState = { enabled: false, active: false };

function renderGameMode(st) {
  if (!st) return;
  gameModeState = st;
  const btn = document.getElementById("btn-gamemode");
  if (!btn) return;
  btn.classList.toggle("active", !!st.enabled);
  btn.setAttribute("aria-checked", st.enabled ? "true" : "false");
  document.getElementById("btn-gamemode-label").textContent = st.enabled ? "Encendido" : "Apagado";
  const status = document.getElementById("gm-status");
  if (!st.enabled) status.textContent = "Desactivado: el modo de energía no cambia al jugar.";
  else if (st.active) status.innerHTML = `Activo con <b>${updEscape(st.game || "un juego")}</b> · al cerrarlo vuelve a tu modo anterior`;
  else status.textContent = "Esperando un juego…";
}

async function loadGameMode() {
  try {
    const res = await fetch(`${API_BASE}/api/gamemode`);
    if (res.ok) renderGameMode(await res.json());
  } catch (e) {}
}

async function toggleGameMode() {
  try {
    const res = await fetch(`${API_BASE}/api/gamemode`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ enabled: !gameModeState.enabled })
    });
    if (res.ok) {
      renderGameMode(await res.json());
      logConsole(gameModeState.enabled ? "Modo juego automático activado." : "Modo juego automático desactivado.");
    }
  } catch (e) {}
}

// aviso de nuevas versiones
let updateState = null;

function updEscape(s) {
  return String(s ?? "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function updAgo(ts) {
  if (!ts) return "";
  const min = Math.max(0, Math.round((Date.now() / 1000 - ts) / 60));
  if (min < 1) return "revisado recién";
  if (min < 60) return `revisado hace ${min} min`;
  return `revisado hace ${Math.round(min / 60)} h`;
}

function startUpdateProgressPoll() {
  if (updatePoll) return;
  updatePoll = setInterval(async () => {
    try {
      const r = await fetch(`${API_BASE}/api/update`);
      const s = await r.json();
      renderUpdateState(s);
      if (!["downloading", "verifying", "installing"].includes((s.install || {}).phase)) {
        clearInterval(updatePoll);
        updatePoll = null;
      }
    } catch (e) {
      // la app se cerro para instalar y se reabrira sola con la version nueva
      clearInterval(updatePoll);
      updatePoll = null;
      const txt = document.getElementById("ub-progress-text");
      const bar = document.getElementById("ub-bar-fill");
      if (txt) txt.textContent = "Instalando la versión nueva… VortexCore se abrirá sola en unos segundos.";
      if (bar) bar.style.width = "100%";
      const vumMsg = document.getElementById("vum-status-msg");
      const vumBar = document.getElementById("vum-bar-fill");
      const vumPct = document.getElementById("vum-pct");
      if (vumMsg) vumMsg.textContent = "Aplicando actualización… VortexCore se abrirá sola en unos segundos.";
      if (vumBar) vumBar.style.width = "100%";
      if (vumPct) vumPct.textContent = "100%";
    }
  }, 350);
}

function renderUpdateAnimationModal(st, inst, busy) {
  const modal = document.getElementById("vortex-update-modal");
  if (!modal) return;
  modal.hidden = !busy;
  if (!busy) return;

  const oldEl = document.getElementById("vum-ver-old");
  const newEl = document.getElementById("vum-ver-new");
  if (oldEl) oldEl.textContent = `v${st.current || "--"}`;
  if (newEl) newEl.textContent = `v${st.latest || "nueva"}`;

  const pct = inst.phase === "downloading" ? Math.max(4, Math.min(100, Number(inst.progress || 0))) : 100;
  const pctEl = document.getElementById("vum-pct");
  const barEl = document.getElementById("vum-bar-fill");
  const msgEl = document.getElementById("vum-status-msg");
  const titleEl = document.getElementById("vum-title");
  if (pctEl) pctEl.textContent = `${pct}%`;
  if (barEl) barEl.style.width = `${pct}%`;
  if (msgEl) msgEl.textContent = inst.message || "Actualizando…";
  if (titleEl) {
    titleEl.textContent = inst.phase === "verifying"
      ? "Verificando integridad SHA-256"
      : inst.phase === "installing"
      ? "Instalando nueva versión"
      : "Descargando actualización automática";
  }

  const sDown = document.getElementById("vum-step-download");
  const sVer = document.getElementById("vum-step-verify");
  const sInst = document.getElementById("vum-step-install");
  if (sDown) {
    sDown.classList.toggle("active", inst.phase === "downloading");
    sDown.classList.toggle("done", inst.phase === "verifying" || inst.phase === "installing");
  }
  if (sVer) {
    sVer.classList.toggle("active", inst.phase === "verifying");
    sVer.classList.toggle("done", inst.phase === "installing");
  }
  if (sInst) {
    sInst.classList.toggle("active", inst.phase === "installing");
    sInst.classList.toggle("done", false);
  }

  const notesEl = document.getElementById("vum-notes");
  if (notesEl) {
    const notes = (st.notes || []).slice(0, 3);
    notesEl.innerHTML = notes.map(n => `<li>${updEscape(n)}</li>`).join("");
    notesEl.hidden = !notes.length;
  }
}

function renderUpdateState(st) {
  if (!st) return;
  updateState = st;
  const cur = document.getElementById("upd-current");
  if (cur) cur.textContent = st.current || "--";
  const msg = {
    pending: "Aún no se revisa",
    current: `Estás al día${st.latest ? ` (última: ${st.latest})` : ""}`,
    update: `Descargando e instalando automáticamente v${st.latest}…`,
    none: "Todavía no hay versiones publicadas en GitHub",
    error: "No se pudo conectar con GitHub",
  }[st.status] || "";
  const status = document.getElementById("upd-status");
  if (status) status.textContent = [msg, updAgo(st.checked_at)].filter(Boolean).join(" · ");
  const inst = st.install || { phase: "idle" };
  const busy = ["downloading", "verifying", "installing"].includes(inst.phase);
  if (busy) startUpdateProgressPoll();
  renderUpdateAnimationModal(st, inst, busy);
  const instBtn = document.getElementById("btn-upd-install");
  if (instBtn) { instBtn.hidden = st.status !== "update"; instBtn.disabled = busy; }
  const banner = document.getElementById("update-banner");
  if (!banner) return;
  // durante la instalacion el aviso se muestra aunque la version estuviera omitida
  const show = (st.status === "update" && !st.dismissed) || busy || inst.phase === "error";
  const prog = document.getElementById("ub-progress");
  prog.hidden = inst.phase === "idle";
  banner.classList.toggle("is-error", inst.phase === "error");
  document.getElementById("ub-bar-fill").style.width = `${inst.phase === "error" ? 0 : (inst.progress || 0)}%`;
  document.getElementById("ub-progress-text").textContent = inst.message || "";
  document.getElementById("ub-actions").hidden = busy;
  banner.hidden = !show;
  if (show) {
    document.getElementById("ub-title").textContent = `Nueva versión ${st.latest} disponible`;
    document.getElementById("ub-sub").textContent = `Tienes la ${st.current}. Se descarga desde GitHub, se verifica y se instala sola; tu configuración se mantiene.`;
    document.getElementById("ub-notes").innerHTML = (st.notes || []).slice(0, 4).map(n => `<li>${updEscape(n)}</li>`).join("");
  }
}

async function loadUpdateState() {
  try {
    const res = await fetch(`${API_BASE}/api/update`);
    if (res.ok) renderUpdateState(await res.json());
  } catch (e) {}
}

async function updatePost(action) {
  const res = await fetch(`${API_BASE}/api/update`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ action })
  });
  return res.ok ? res.json() : null;
}

async function checkUpdates() {
  const btn = document.getElementById("btn-upd-check");
  if (btn) { btn.disabled = true; btn.textContent = "Buscando…"; }
  try {
    const st = await updatePost("check");
    renderUpdateState(st);
    if (st) {
      showToast({
        icon: st.status === "update" ? "zap" : (st.status === "error" ? "alert" : "check-circle"),
        title: "Actualizaciones",
        message: st.status === "update" ? `Hay una versión nueva: ${st.latest}` : (st.status === "current" ? "Ya tienes la última versión." : (st.status === "none" ? "Todavía no hay versiones publicadas." : "No se pudo conectar con GitHub.")),
        type: st.status === "error" ? "error" : (st.status === "update" ? "info" : "success")
      });
    }
  } catch (e) {
  } finally {
    if (btn) { btn.disabled = false; btn.textContent = "Buscar ahora"; }
  }
}

let updatePoll = null;

// descarga, verifica e instala la version nueva desde la app
async function installUpdate() {
  try {
    const res = await fetch(`${API_BASE}/api/update`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "install" })
    });
    const st = await res.json();
    if (!res.ok) {
      showToast({ icon: "alert", title: "Actualización", message: st.message || "No se pudo iniciar la actualización.", type: "error" });
      return;
    }
    renderUpdateState(st);
    clearInterval(updatePoll);
    updatePoll = setInterval(async () => {
      try {
        const r = await fetch(`${API_BASE}/api/update`);
        const s = await r.json();
        renderUpdateState(s);
        if (!["downloading", "verifying", "installing"].includes((s.install || {}).phase)) clearInterval(updatePoll);
      } catch (e) {
        // la app se cerro para instalar: se reabrira sola con la version nueva
        clearInterval(updatePoll);
        document.getElementById("ub-progress-text").textContent = "Instalando la versión nueva… VortexCore se abrirá sola en unos segundos.";
        document.getElementById("ub-bar-fill").style.width = "100%";
      }
    }, 1000);
  } catch (e) {
    showToast({ icon: "alert", title: "Actualización", message: "No se pudo iniciar la actualización.", type: "error" });
  }
}

async function openUpdate() {
  try { await updatePost("open"); } catch (e) {}
}

async function dismissUpdate() {
  try { renderUpdateState(await updatePost("dismiss")); } catch (e) {}
}

// 12. audio suite & motor dsp de ecualizacion real (web audio api)

async function runHardwareDiagnosis() {
  const scanBtn = document.getElementById("btn-diag-scan");
  const scanText = document.getElementById("scan-text");
  const scanIcon = document.getElementById("scan-icon");
  if (scanBtn) scanBtn.disabled = true;
  if (scanText) scanText.textContent = "Analizando...";
  if (scanIcon) scanIcon.innerHTML = ic("loader", "spin");
  logConsole("Analizando temperaturas, CPU, memoria RAM y batería...");
  loadBatteryHealth();

  try {
    const res = await fetch(`${API_BASE}/api/hardware_diagnose`);
    if (res.ok) {
      const data = await res.json();
      
      // el anillo y el estado se actualizan con la telemetria en vivo; aqui solo las recomendaciones
      const recs = data.recommendations || [];
      const adviceList = document.getElementById("advice-list");
      if (adviceList) {
        adviceList.innerHTML = recs.length === 0
          ? `<li class="advice-empty advice-ok">${ic("check-circle")}<span><strong>Todo en orden.</strong> No hay nada que ajustar ahora mismo.</span></li>`
          : recs.map(r => `
          <li class="advice-item impact-${escapeHtml(String(r.impact || "").toLowerCase())}">
            <span class="advice-icon">${ic(r.action === "clean_ram" ? "memory" : "thermometer")}</span>
            <div class="advice-text">
              <strong>${escapeHtml(r.title)}</strong>
              <span>${escapeHtml(r.desc)}</span>
            </div>
            <button class="clean-btn mini ${r.impact === "Alto" ? "primary" : ""}" onclick="applySingleRecommendation('${escapeHtml(r.action)}')">Aplicar</button>
          </li>`).join("");
      }
      const applyAll = document.getElementById("btn-diag-apply");
      if (applyAll) applyAll.dataset.ready = recs.length > 0 ? "1" : "";

      const diagDesc = document.getElementById("intel-diag-desc");
      if (diagDesc) {
        diagDesc.textContent = recs.length === 0
          ? "Análisis terminado: el equipo está en buen estado."
          : `Análisis terminado: ${recs.length === 1 ? "hay 1 recomendación" : `hay ${recs.length} recomendaciones`} abajo.`;
      }

      logConsole(`Diagnóstico terminado: salud del equipo ${data.health_score}%.`);
      if (scanText) scanText.textContent = "Analizar de nuevo";
      if (scanIcon) scanIcon.innerHTML = ic("refresh");
    }
  } catch (err) {
    logConsole(`Error al ejecutar diagnóstico: ${err.message}`);
    if (scanText) scanText.textContent = "Analizar ahora";
    if (scanIcon) scanIcon.innerHTML = ic("search");
  } finally {
    if (scanBtn) scanBtn.disabled = false;
    const applyAll = document.getElementById("btn-diag-apply");
    if (applyAll) applyAll.disabled = applyAll.dataset.ready !== "1";
  }
}

async function applyHardwareOptimizations() {
  const applyBtn = document.getElementById("btn-diag-apply");
  const applyText = document.getElementById("apply-text");
  if (applyBtn) applyBtn.disabled = true;
  if (applyText) applyText.textContent = "Aplicando optimizaciones...";
  logConsole("Aplicando ajustes recomendados y liberando memoria...");

  try {
    const res = await fetch(`${API_BASE}/api/hardware_apply_optimizations`, { method: "POST" });
    if (res.ok) {
      const data = await res.json();
      logConsole(data.message || "Recomendaciones aplicadas.");
      showToast({ icon: "check-circle", title: "Recomendaciones aplicadas", message: data.message || "", type: "success" });
      if (applyText) applyText.textContent = "Aplicado";
      setTimeout(() => {
        if (applyText) applyText.textContent = "Aplicar recomendaciones";
      }, 3000);
      setTimeout(updateTelemetry, 400);
      setTimeout(runHardwareDiagnosis, 800);
    }
  } catch (err) {
    logConsole(`Error al aplicar optimizaciones: ${err.message}`);
    if (applyText) applyText.textContent = "Aplicar recomendaciones";
  } finally {
    if (applyBtn) applyBtn.disabled = false;
  }
}

async function applySingleRecommendation(action) {
  if (action === "clean_ram") {
    purgeMemory();
  } else if (action === "limit_cpu") {
    setCpuLimit(95);
    logConsole("CPU limitada al 95%.");
  }
  setTimeout(runHardwareDiagnosis, 600);
}

// 10.1 salud real de la bateria (wear level & ciclos)
async function loadBatteryHealth() {
  const pill = document.getElementById("bh-condition-pill");
  const subEl = document.getElementById("bh-subtitle");
  const healthEl = document.getElementById("bh-health-pct");
  const wearEl = document.getElementById("bh-wear-pct");
  const cyclesEl = document.getElementById("bh-cycles");
  const capEl = document.getElementById("bh-capacity");
  const fillEl = document.getElementById("bh-bar-fill");
  if (!pill) return;

  try {
    const res = await fetch(`${API_BASE}/api/battery_health`);
    if (!res.ok) {
      pill.textContent = res.status === 404 ? "Reiniciar app" : ND;
      if (subEl && res.status === 404) {
        subEl.textContent = "Cierra VortexCore Hub desde la bandeja del sistema (Salir) y ábrelo de nuevo para activar el lector de batería.";
      }
      return;
    }
    const d = await res.json();

    if (!d.present) {
      pill.textContent = "Sin batería";
      pill.className = "ic-status";
      if (subEl) subEl.textContent = "Equipo de sobremesa o sin batería interna expuesta por Windows.";
      if (healthEl) healthEl.textContent = ND;
      if (wearEl) wearEl.textContent = ND;
      if (cyclesEl) cyclesEl.textContent = ND;
      if (capEl) capEl.textContent = ND;
      if (fillEl) {
        fillEl.style.width = "0%";
        fillEl.className = "bh-bar-fill";
      }
      return;
    }

    const hp = hasNum(d.health_pct) ? d.health_pct : null;
    const wp = hasNum(d.wear_pct) ? d.wear_pct : null;
    const cls = hp === null ? "" : hp >= 80 ? "green" : hp >= 60 ? "orange" : "red";

    pill.textContent = d.condition || "Detectada";
    pill.className = `ic-status ${cls}`;

    const metaParts = [d.manufacturer, d.chemistry].filter(Boolean);
    if (subEl) {
      subEl.textContent = metaParts.length
        ? `Batería ${metaParts.join(" · ")} · Datos reales de firmware ACPI`
        : "Capacidad y desgaste reales informados por el firmware ACPI";
    }

    if (healthEl) healthEl.textContent = hp !== null ? `${hp}%` : ND;
    if (wearEl) wearEl.textContent = wp !== null ? `${wp}%` : ND;
    if (cyclesEl) cyclesEl.textContent = hasNum(d.cycle_count) ? `${d.cycle_count}` : ND;
    if (capEl) {
      const f = hasNum(d.full_charged_mwh) ? d.full_charged_mwh.toLocaleString() : ND;
      const deg = hasNum(d.design_mwh) ? d.design_mwh.toLocaleString() : ND;
      capEl.textContent = (f !== ND || deg !== ND) ? `${f} / ${deg} mWh` : ND;
    }
    if (fillEl) {
      fillEl.style.width = `${hp !== null ? Math.min(100, Math.max(0, hp)) : 0}%`;
      fillEl.className = `bh-bar-fill ${cls === "orange" ? "orange" : cls === "red" ? "red" : ""}`;
    }
  } catch (e) {
    pill.textContent = ND;
  }
}

async function loadStorageHealth() {
  const pill = document.getElementById("sh-condition-pill");
  const subEl = document.getElementById("sh-subtitle");
  const listEl = document.getElementById("sh-list");
  if (!pill || !listEl) return;

  try {
    const res = await fetch(`${API_BASE}/api/storage_health`);
    if (!res.ok) {
      pill.textContent = ND;
      return;
    }
    const d = await res.json();
    const disks = Array.isArray(d.disks) ? d.disks : [];
    if (!d.present || disks.length === 0) {
      pill.textContent = "Sin datos";
      pill.className = "ic-status";
      listEl.innerHTML = `<div class="sh-drive-meta">No se detectaron unidades físicas compatibles.</div>`;
      return;
    }

    const worst = disks.some(x => x.smart_level === "red")
      ? "red"
      : disks.some(x => x.smart_level === "orange")
      ? "orange"
      : "green";
    pill.textContent = worst === "red" ? "Revisar" : worst === "orange" ? "Advertencia" : "Saludable";
    pill.className = `ic-status ${worst}`;
    if (subEl) {
      subEl.textContent = `${disks.length} ${disks.length === 1 ? "unidad detectada" : "unidades detectadas"} · SMART, temperatura y vida útil`;
    }

    listEl.replaceChildren();
    disks.forEach(disk => {
      const blk = document.createElement("div");
      blk.className = "sh-drive-block";

      const head = document.createElement("div");
      head.className = "sh-drive-head";
      const title = document.createElement("strong");
      title.textContent = disk.name || "SSD";
      const meta = document.createElement("span");
      meta.className = "sh-drive-meta";
      const metaParts = [disk.bus_type, disk.media_type, hasNum(disk.size_gb) ? `${disk.size_gb} GB` : null].filter(Boolean);
      meta.textContent = metaParts.join(" · ");
      head.append(title, meta);

      const grid = document.createElement("div");
      grid.className = "bh-metrics-grid";

      const stats = [
        { lbl: "Temperatura actual", val: hasNum(disk.temp_c) ? `${disk.temp_c} °C` : ND },
        { lbl: "Vida útil restante", val: hasNum(disk.life_remaining_pct) ? `${disk.life_remaining_pct}%` : ND },
        { lbl: "Estado SMART", val: disk.smart_status || ND },
        hasNum(disk.power_on_hours)
          ? { lbl: "Horas encendido", val: `${Number(disk.power_on_hours).toLocaleString()} h` }
          : { lbl: "Capacidad", val: hasNum(disk.size_gb) ? `${Number(disk.size_gb).toLocaleString()} GB` : (disk.bus_type || ND) }
      ];
      stats.forEach(st => {
        const box = document.createElement("div");
        box.className = "bh-stat";
        const sLbl = document.createElement("span");
        sLbl.className = "bh-lbl";
        sLbl.textContent = st.lbl;
        const sVal = document.createElement("strong");
        sVal.className = "bh-val";
        sVal.textContent = st.val;
        box.append(sLbl, sVal);
        grid.appendChild(box);
      });

      const barTrack = document.createElement("div");
      barTrack.className = "bh-bar-track";
      const barFill = document.createElement("div");
      const pct = hasNum(disk.life_remaining_pct) ? Math.min(100, Math.max(0, disk.life_remaining_pct)) : 0;
      const cls = disk.smart_level === "red" ? "red" : disk.smart_level === "orange" ? "orange" : "";
      barFill.className = `bh-bar-fill ${cls}`.trim();
      barFill.style.width = `${pct}%`;
      barTrack.appendChild(barFill);

      blk.append(head, grid, barTrack);
      listEl.appendChild(blk);
    });
  } catch (e) {
    pill.textContent = ND;
  }
}

// 11. gestor de aplicaciones de inicio de windows (nativo startupapproved)
let startupAppsCache = [];

async function loadStartupApps() {
  const container = document.getElementById("startup-apps-container");
  const countBadge = document.getElementById("startup-count-badge");
  if (!container) return;

  container.innerHTML = `<div class="dev-item-loading">Consultando aplicaciones registradas en el inicio de Windows...</div>`;

  try {
    const res = await fetch(`${API_BASE}/api/startup/apps`);
    if (!res.ok) throw new Error("Error al consultar aplicaciones de inicio");
    const data = await res.json();
    const apps = (data.apps || []).slice().sort((a, b) => Number(!!b.enabled) - Number(!!a.enabled));
    startupAppsCache = apps;

    if (countBadge) countBadge.textContent = `${apps.length} aplicaciones detectadas`;

    if (apps.length === 0) {
      container.innerHTML = `<div class="dev-item-loading">No se detectaron aplicaciones de inicio registradas.</div>`;
      return;
    }

    const _cleanStartupName = (raw) => {
      const s = String(raw || "").trim();
      if (/^MicrosoftEdgeAutoLaunch/i.test(s)) return "Microsoft Edge";
      return s || "Programa";
    };
    const _cleanStartupExe = (cmd) => {
      const m = String(cmd || "").match(/([^\\/"']+\.exe)/i);
      return m ? m[1] : String(cmd || "").replace(/^"+|"+$/g, "");
    };

    container.innerHTML = apps.map((app, idx) => {
      const dispName = _cleanStartupName(app.name);
      const exeName = _cleanStartupExe(app.command);
      return `
      <div class="startup-item-card ${app.enabled ? 'enabled' : 'disabled'}" id="startup-card-${idx}">
        <div class="sic-icon" aria-hidden="true">${escapeHtml(dispName.charAt(0).toUpperCase())}</div>
        <div class="sic-info">
          <div class="sic-header">
            <strong class="sic-name" title="${escapeHtml(app.name)}">${escapeHtml(dispName)}</strong>
            <div class="sic-badges">
              <span class="sic-scope-pill ${app.scope}" title="${app.scope === 'system' ? 'Se abre para todos los usuarios del equipo' : 'Se abre solo en tu usuario'}">${app.scope === 'system' ? 'Todos los usuarios' : 'Tu usuario'}</span>
              <span class="sic-impact-pill ${app.enabled ? "on" : "off"}" id="startup-impact-${idx}">${app.enabled ? "Se abre al iniciar" : "Desactivado"}</span>
            </div>
          </div>
          <div class="sic-cmd" title="${escapeHtml(app.command)}">${escapeHtml(exeName)}</div>
        </div>
        <div class="sic-switch-box">
          <label class="switch-ui">
            <input type="checkbox" ${app.enabled ? 'checked' : ''} data-startup-idx="${idx}">
            <span class="slider-round"></span>
          </label>
        </div>
      </div>`;
    }).join("");

    container.querySelectorAll("input[data-startup-idx]").forEach(chk => {
      chk.addEventListener("change", async (e) => {
        const idx = parseInt(e.target.dataset.startupIdx, 10);
        const app = startupAppsCache[idx];
        if (!app) return;
        await toggleStartup(app.name, app.scope, e.target.checked, idx, e.target);
      });
    });
  } catch (err) {
    container.innerHTML = `<div class="dev-item-loading" style="color: var(--accent-red);">Error al cargar aplicaciones: ${err.message}</div>`;
  }
}

async function toggleStartup(name, scope, enable, idx, checkboxEl) {
  const card = document.getElementById(`startup-card-${idx}`);
  const impactEl = document.getElementById(`startup-impact-${idx}`);

  // feedback visual instantaneo
  if (card) {
    card.classList.toggle("enabled", enable);
    card.classList.toggle("disabled", !enable);
  }
  if (impactEl) {
    impactEl.textContent = enable ? "Se abre al iniciar" : "Desactivado";
    impactEl.className = `sic-impact-pill ${enable ? "on" : "off"}`;
  }

  logConsole(`${enable ? 'Habilitando' : 'Deshabilitando'} inicio automático de: ${name}...`);
  try {
    const res = await fetch(`${API_BASE}/api/startup/toggle`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ name, scope, enabled: enable })
    });
    const out = await res.json();
    if (res.ok && out.status === "ok") {
      logConsole(`Aplicación "${name}" ${enable ? 'habilitada' : 'deshabilitada'} en el inicio de Windows.`);
    } else {
      if (checkboxEl) checkboxEl.checked = !enable;
      logConsole(`No se pudo cambiar "${name}". Ejecuta VortexCore Hub como Administrador.`);
      setTimeout(loadStartupApps, 400);
    }
  } catch (err) {
    if (checkboxEl) checkboxEl.checked = !enable;
    logConsole(`Error al cambiar estado de inicio: ${err.message}`);
  }
}

// 12. limpiador de espacio real (temporales + cache de shaders)
function formatBytesMb(mb) {
  if (!hasNum(mb)) return "0 MB";
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return `${mb.toFixed(1)} MB`;
}

function updateCleanupSelection() {
  const checked = document.querySelectorAll(".cleanup-chk:checked").length;
  const btn = document.getElementById("btn-run-cleanup");
  if (!btn) return;
  btn.disabled = checked === 0;
  const span = btn.querySelector("span");
  if (span) span.textContent = checked > 0 ? `Limpiar seleccionadas (${checked})` : "Limpiar seleccionadas";
}

async function _fetchWithRetry(url) {
  try {
    return await fetch(url);
  } catch (err) {
    await new Promise(r => setTimeout(r, 650));
    return await fetch(url);
  }
}

function _friendlyFetchError(err, fallback) {
  const msg = String((err && err.message) || "");
  if (msg.toLowerCase().includes("failed to fetch")) {
    return "No se pudo conectar con el motor de VortexCore (puerto 8765). Abre la app o pulsa reintentar.";
  }
  return msg || fallback;
}

async function scanDiskCleanup() {
  const container = document.getElementById("cleanup-items-container");
  const totalBadge = document.getElementById("cleanup-total-badge");
  if (!container) return;

  container.innerHTML = `<div class="dev-item-loading">Calculando tamaño real de archivos temporales y caché de shaders...</div>`;
  if (totalBadge) totalBadge.textContent = "Escaneando...";

  try {
    const res = await _fetchWithRetry(`${API_BASE}/api/cleanup/scan`);
    if (!res.ok) {
      if (res.status === 404) {
        throw new Error("El servicio activo en segundo plano es de una versión anterior. Haz clic derecho en el icono de la bandeja -> Salir y vuelve a abrir VortexCore Hub.");
      }
      const errData = await res.json().catch(() => ({}));
      throw new Error(errData.message || `Error HTTP ${res.status} al escanear espacio`);
    }
    const data = await res.json();
    const items = data.items || [];

    if (totalBadge) {
      totalBadge.textContent = `Recuperable: ${formatBytesMb(data.total_mb || 0)}`;
    }

    container.innerHTML = items.map(it => `
      <label class="cleanup-item-card${it.bytes === 0 ? " empty" : ""}">
        <input type="checkbox" class="cleanup-chk" value="${escapeHtml(it.id)}" ${it.default_checked && it.bytes > 0 ? "checked" : ""}>
        <div class="cic-info">
          <div class="cic-head">
            <strong>${escapeHtml(it.name)}</strong>
            <span class="cic-size">${formatBytesMb(it.mb)} · ${it.files} arch.</span>
          </div>
          <span class="cic-desc">${escapeHtml(it.desc)}</span>
        </div>
      </label>
    `).join("");

    container.querySelectorAll(".cleanup-chk").forEach(chk => chk.addEventListener("change", updateCleanupSelection));
    updateCleanupSelection();
  } catch (err) {
    if (totalBadge) totalBadge.textContent = "Sin conexión";
    container.innerHTML = `<div class="dev-item-loading" style="color: var(--accent-red);">${escapeHtml(_friendlyFetchError(err, "Error al escanear espacio"))}</div>`;
  }
}

async function runDiskCleanup() {
  const targets = Array.from(document.querySelectorAll(".cleanup-chk:checked")).map(c => c.value);
  if (targets.length === 0) return;

  const btn = document.getElementById("btn-run-cleanup");
  if (btn) btn.disabled = true;
  logConsole("Limpiando archivos temporales y caché gráfica seleccionada...");

  try {
    const res = await fetch(`${API_BASE}/api/cleanup/clean`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ targets })
    });
    if (res.ok) {
      const data = await res.json();
      const freedTxt = formatBytesMb(data.freed_mb || 0);
      const lockedNote = data.skipped_locked > 0 ? ` (${data.skipped_locked} en uso omitidos)` : "";
      logConsole(`Limpieza completada: ${freedTxt} liberados en ${data.removed_files || 0} archivos.${lockedNote}`);
      showToast({
        icon: "zap",
        title: `Espacio liberado: ${freedTxt}`,
        message: `Se eliminaron ${data.removed_files || 0} archivos innecesarios.${lockedNote}`,
        type: "success",
        duration: 4500
      });
      await scanDiskCleanup();
    }
  } catch (err) {
    logConsole(`Error al limpiar espacio: ${err.message}`);
  } finally {
    updateCleanupSelection();
  }
}

// 13. windows debloater (microsoft edge totalmente protegido)
let debloatCatalogCache = [];

async function loadDebloatApps() {
  const container = document.getElementById("debloat-apps-container");
  const statsBadge = document.getElementById("debloat-stats-badge");
  if (!container) return;

  container.innerHTML = `<div class="dev-item-loading">Escaneando paquetes UWP instalados en Windows...</div>`;

  try {
    const res = await _fetchWithRetry(`${API_BASE}/api/debloat/apps`);
    if (!res.ok) throw new Error("Error al consultar catálogo de debloat");
    const data = await res.json();
    debloatCatalogCache = data.apps || [];

    const installed = debloatCatalogCache.filter(a => a.installed);
    const absent = debloatCatalogCache.filter(a => !a.installed);
    if (statsBadge) {
      statsBadge.textContent = installed.length === 1 ? "1 instalada" : `${installed.length} instaladas`;
    }

    const card = app => `
      <label class="debloat-item-card ${app.installed ? "installed" : "not-installed"}">
        ${app.installed
          ? `<span class="dic-checkbox-label"><input type="checkbox" class="debloat-chk" value="${escapeHtml(app.id)}"><span class="dic-custom-chk"></span></span>`
          : `<span class="dic-absent-icon" title="No está instalada">${ic("check")}</span>`}
        <span class="dic-info">
          <span class="dic-header">
            <strong>${escapeHtml(app.name)}</strong>
            <span class="dic-cat">${escapeHtml(app.category)}</span>
            ${app.installed ? `<span class="dic-size">${escapeHtml(app.size)}</span>` : ""}
          </span>
          <span class="dic-desc">${escapeHtml(app.desc)}</span>
        </span>
      </label>`;

    container.innerHTML = (installed.length
      ? `<div class="debloat-section-title">Puedes quitar</div><div class="debloat-list">${installed.map(card).join("")}</div>`
      : `<div class="debloat-empty">${ic("check-circle")}<div><strong>Tu Windows ya está limpio.</strong><span>Ninguna de las aplicaciones de la lista está instalada en este equipo.</span></div></div>`)
      + (absent.length
      ? `<details class="debloat-absent"><summary>No instaladas en este equipo (${absent.length})</summary><div class="debloat-list">${absent.map(card).join("")}</div></details>`
      : "");

    const recBtn = document.querySelector("[onclick='selectRecommendedDebloat()']");
    if (recBtn) recBtn.disabled = installed.length === 0;
    container.querySelectorAll(".debloat-chk").forEach(chk => chk.addEventListener("change", updateDebloatSelection));
    updateDebloatSelection();
  } catch (err) {
    if (statsBadge) statsBadge.textContent = "Sin conexión";
    container.innerHTML = `<div class="dev-item-loading" style="color: var(--accent-red);">${escapeHtml(_friendlyFetchError(err, "Error al escanear debloat"))}</div>`;
  }
}

// el boton de quitar muestra cuantas hay marcadas y se desactiva si no hay ninguna
function updateDebloatSelection() {
  const n = document.querySelectorAll(".debloat-chk:checked").length;
  const btn = document.getElementById("btn-uninstall-debloat");
  if (!btn) return;
  btn.disabled = n === 0;
  const label = btn.querySelector("span");
  if (label) label.textContent = n > 0 ? `Quitar seleccionadas (${n})` : "Quitar seleccionadas";
}

function selectRecommendedDebloat() {
  const recommendedIds = [
    "Microsoft.BingNews", "Microsoft.BingWeather", "Microsoft.GetHelp",
    "Microsoft.Getstarted", "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.WindowsFeedbackHub", "Clipchamp.Clipchamp", "Microsoft.549981C3F5F10"
  ];

  document.querySelectorAll(".debloat-chk").forEach(chk => {
    if (!chk.disabled && recommendedIds.includes(chk.value)) {
      chk.checked = true;
    }
  });
  updateDebloatSelection();
  logConsole("Aplicaciones recomendadas marcadas.");
}

async function uninstallSelectedDebloat() {
  const selected = Array.from(document.querySelectorAll(".debloat-chk:checked")).map(c => c.value);
  if (selected.length === 0) {
    logConsole("Por favor selecciona al menos una aplicación para desinstalar.");
    return;
  }

  // proteccion triple de microsoft edge y componentes criticos
  const safeSelected = selected.filter(id => !id.toLowerCase().includes("edge"));

  if (!confirm(`¿Deseas desinstalar ${safeSelected.length} aplicaciones seleccionadas de Windows de forma segura? (Microsoft Edge no será afectado)`)) {
    return;
  }

  const btn = document.getElementById("btn-uninstall-debloat");
  if (btn) btn.disabled = true;
  logConsole(`Desinstalando ${safeSelected.length} aplicaciones de Windows...`);

  try {
    const res = await fetch(`${API_BASE}/api/debloat/remove`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ apps: safeSelected })
    });
    if (res.ok) {
      const data = await res.json();
      logConsole(`Desinstalación finalizada: ${data.removed.length} aplicaciones eliminadas con éxito.`);
      setTimeout(loadDebloatApps, 800);
    }
  } catch (err) {
    logConsole(`Error al desinstalar apps: ${err.message}`);
  } finally {
    if (btn) btn.disabled = false;
  }
}

