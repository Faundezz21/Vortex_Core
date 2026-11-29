// editor de modo manual, curva de ventiladores de 8 puntos, gestion de pantallas y bandeja
function updateRangeFill(inputEl) {
  if (!inputEl) return;
  const min = parseFloat(inputEl.min) || 0;
  const max = parseFloat(inputEl.max) || 100;
  const val = parseFloat(inputEl.value) || 0;
  const pct = Math.min(100, Math.max(0, ((val - min) / (max - min)) * 100));
  inputEl.style.background = `linear-gradient(90deg, #0088ff 0%, #00f0ff ${pct}%, rgba(255, 255, 255, 0.14) ${pct}%)`;
}

function initAllManualSliders() {
  document.querySelectorAll(".ac-range").forEach(slider => {
    updateRangeFill(slider);
  });
}

function switchManualSubtab(sub) {
  activeManualSubtab = sub;
  document.querySelectorAll(".ac-me-subtab").forEach(btn => {
    btn.classList.toggle("active", btn.dataset.subtab === sub);
  });
  document.querySelectorAll(".ac-me-subview").forEach(view => {
    view.classList.remove("active");
  });
  const targetView = document.getElementById(`manual-subview-${sub}`);
  if (targetView) targetView.classList.add("active");

  const fanLabel = document.getElementById("manual-fan-target-label");
  if (fanLabel) {
    fanLabel.textContent = sub === "gpu" ? "(GPU)" : "(CPU)";
  }
  renderManualFanCurve();
}

function onManualSliderInput(key, val, unit) {
  const valEl = document.getElementById(`val-${key}`);
  if (valEl) {
    valEl.textContent = `${val}${unit}`;
  }
  const sliderEl = document.getElementById(`slider-${key}`);
  if (sliderEl) {
    updateRangeFill(sliderEl);
  }
}

function initManualFanCurve() {
  const gridGroup = document.getElementById("manual-curve-grid");
  const svg = document.getElementById("manual-curve-svg");
  if (!gridGroup || !svg) return;

  // coordenadas del area del grafico: x de 42 a 502 (ancho 460), y de 16 a 236 (alto 220)
  const xStart = 42, xEnd = 502, yTop = 16, yBottom = 236;
  const width = xEnd - xStart;
  const height = yBottom - yTop;

  let gridHtml = "";
  // 10 lineas horizontales (10% a 100%)
  for (let i = 0; i <= 10; i++) {
    const pct = 100 - i * 10;
    const y = yTop + (i / 10) * height;
    gridHtml += `<line x1="${xStart}" y1="${y}" x2="${xEnd}" y2="${y}" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>`;
    if (pct >= 10) {
      gridHtml += `<text x="${xStart - 10}" y="${y + 3}" fill="#a1a1aa" font-size="9.5" text-anchor="end">${pct}</text>`;
    }
  }

  // 9 columnas verticales (30°c a 110°c cada 10°c)
  for (let t = 30; t <= 110; t += 10) {
    const x = xStart + ((t - 30) / 80) * width;
    gridHtml += `<line x1="${x}" y1="${yTop}" x2="${x}" y2="${yBottom}" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>`;
    const label = t === 110 ? "110   °C" : `${t}`;
    gridHtml += `<text x="${x}" y="${yBottom + 18}" fill="#a1a1aa" font-size="9.5" text-anchor="middle">${label}</text>`;
  }

  gridGroup.innerHTML = gridHtml;

  // eventos de arrastre en el svg
  svg.addEventListener("pointermove", (e) => {
    if (draggingNodeIdx === null) return;
    const rect = svg.getBoundingClientRect();
    const scaleY = 280 / rect.height;
    const mouseY = (e.clientY - rect.top) * scaleY;
    const rawPct = Math.round(((yBottom - mouseY) / height) * 100);
    const clampedPct = Math.min(100, Math.max(5, rawPct));

    const curveKey = activeManualSubtab === "gpu" ? "gpu" : "cpu";
    manualCurves[curveKey][draggingNodeIdx] = clampedPct;
    renderManualFanCurve();
  });

  window.addEventListener("pointerup", () => {
    draggingNodeIdx = null;
  });

  renderManualFanCurve();
}

function renderManualFanCurve() {
  const lineEl = document.getElementById("manual-curve-line");
  const nodesGroup = document.getElementById("manual-curve-nodes");
  if (!lineEl || !nodesGroup) return;

  const xStart = 42, xEnd = 502, yTop = 16, yBottom = 236;
  const width = xEnd - xStart;
  const height = yBottom - yTop;

  const curveKey = activeManualSubtab === "gpu" ? "gpu" : "cpu";
  const pts = manualCurves[curveKey];

  const coords = pts.map((pct, i) => {
    const temp = manualCurveTemps[i];
    const x = xStart + ((temp - 30) / 80) * width;
    const y = yBottom - (pct / 100) * height;
    return { x, y, pct, temp };
  });

  lineEl.setAttribute("points", coords.map(c => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(" "));

  nodesGroup.innerHTML = coords.map((c, idx) => `
    <g>
      <rect x="${(c.x - 4.5).toFixed(1)}" y="${(c.y - 4.5).toFixed(1)}" width="9" height="9"
            class="curve-node-rect ${draggingNodeIdx === idx ? 'dragging' : ''}"
            onpointerdown="startDragManualNode(event, ${idx})">
        <title>${c.temp} °C → ${c.pct}% Velocidad Fan</title>
      </rect>
    </g>
  `).join("");
}

function startDragManualNode(e, idx) {
  e.preventDefault();
  const curveKey = activeManualSubtab === "gpu" ? "gpu" : "cpu";
  manualCurveHistory.push({
    key: curveKey,
    values: [...manualCurves[curveKey]]
  });
  if (manualCurveHistory.length > 20) manualCurveHistory.shift();
  draggingNodeIdx = idx;
}

function undoManualFanCurve() {
  if (manualCurveHistory.length === 0) {
    logConsole("ℹ️ No hay cambios recientes en la curva de ventiladores para deshacer.");
    return;
  }
  const last = manualCurveHistory.pop();
  manualCurves[last.key] = last.values;
  renderManualFanCurve();
  logConsole("↩️ Último ajuste de curva de ventilador deshecho.");
}

function setSliderValueAndFill(id, val, unit) {
  const s = document.getElementById(`slider-${id}`);
  if (s) {
    s.value = val;
    onManualSliderInput(id, val, unit);
  }
}

function selectPresetCard(preset) {
  document.querySelectorAll(".preset-card").forEach(c => c.classList.remove("active"));
  const card = document.getElementById(`pcard-${preset}`);
  if (card) card.classList.add("active");

  const sel = document.getElementById("manual-profile-select");
  if (sel) sel.value = preset;

  loadManualPreset(preset);

  const presetNames = {
    mode1: "Equilibrado",
    mode2: "eSports Extremo",
    mode3: "Silencio Frío"
  };
  showToast({
    icon: preset === "mode2" ? "rocket" : preset === "mode3" ? "leaf" : "scale",
    title: `Preset ${presetNames[preset] || preset} Seleccionado`,
    message: "Valores óptimos cargados en los deslizadores. Pulsa 'Aplicar' para fijarlos.",
    type: "info"
  });
}

function applyQuickCurve(type) {
  const curveKey = activeManualSubtab === "gpu" ? "gpu" : "cpu";
  manualCurveHistory.push({
    key: curveKey,
    values: [...manualCurves[curveKey]]
  });
  if (manualCurveHistory.length > 20) manualCurveHistory.shift();

  if (type === "quiet") {
    manualCurves[curveKey] = [10, 15, 20, 26, 32, 42, 58, 70];
    showToast({ icon: "leaf", title: "Curva Silenciosa", message: `Curva acústica de bajo ruido configurada para la ${curveKey.toUpperCase()}.`, type: "info" });
  } else if (type === "balanced") {
    manualCurves[curveKey] = [15, 22, 30, 38, 48, 60, 75, 88];
    showToast({ icon: "scale", title: "Curva Balanceada", message: `Curva equilibrada cargada para la ${curveKey.toUpperCase()}.`, type: "info" });
  } else if (type === "aggressive") {
    manualCurves[curveKey] = [25, 38, 52, 65, 80, 92, 100, 100];
    showToast({ icon: "flame", title: "Curva Fría Extrema", message: `Máxima disipación de calor cargada para la ${curveKey.toUpperCase()}.`, type: "warning" });
  }
  renderManualFanCurve();
}

function loadManualPreset(preset, ignoreSaved = false) {
  // sincronizar tarjetas visuales
  document.querySelectorAll(".preset-card").forEach(c => c.classList.remove("active"));
  const activeCard = document.getElementById(`pcard-${preset}`);
  if (activeCard) activeCard.classList.add("active");

  const sel = document.getElementById("manual-profile-select");
  if (sel && sel.value !== preset) sel.value = preset;

  if (!ignoreSaved) {
    try {
      const savedMap = JSON.parse(localStorage.getItem("vortex_manual_presets_v1") || "{}");
      if (savedMap[preset]) {
        const p = savedMap[preset];
        setSliderValueAndFill("cpu-spl", p.spl ?? 35, " W");
        setSliderValueAndFill("cpu-sppt", p.sppt ?? 45, " W");
        setSliderValueAndFill("cpu-fppt", p.fppt ?? 60, " W");
        setSliderValueAndFill("gpu-base", p.gpuBase ?? 50, " MHz");
        setSliderValueAndFill("gpu-mem", p.gpuMem ?? 100, " MHz");
        setSliderValueAndFill("gpu-boost", p.gpuBoost ?? 25, " W");
        setSliderValueAndFill("gpu-temp", p.gpuTemp ?? 87, " °C");
        setSliderValueAndFill("gpu-tgp", p.gpuTgp ?? 115, "");
        if (Array.isArray(p.cpuCurve) && p.cpuCurve.length === 8) manualCurves.cpu = [...p.cpuCurve];
        if (Array.isArray(p.gpuCurve) && p.gpuCurve.length === 8) manualCurves.gpu = [...p.gpuCurve];
        renderManualFanCurve();
        logConsole(`Perfil personalizado "${preset}" cargado desde memoria.`);
        return;
      }
    } catch (e) {}
  }

  if (preset === "mode1") {
    setSliderValueAndFill("cpu-spl", 35, " W");
    setSliderValueAndFill("cpu-sppt", 45, " W");
    setSliderValueAndFill("cpu-fppt", 60, " W");
    setSliderValueAndFill("gpu-base", 50, " MHz");
    setSliderValueAndFill("gpu-mem", 100, " MHz");
    setSliderValueAndFill("gpu-boost", 25, " W");
    setSliderValueAndFill("gpu-temp", 87, " °C");
    setSliderValueAndFill("gpu-tgp", 115, "");
    manualCurves.cpu = [10, 16, 23, 29, 34, 39, 55, 67];
    manualCurves.gpu = [8, 14, 23, 30, 40, 45, 63, 73];
  } else if (preset === "mode2") {
    setSliderValueAndFill("cpu-spl", 55, " W");
    setSliderValueAndFill("cpu-sppt", 70, " W");
    setSliderValueAndFill("cpu-fppt", 90, " W");
    setSliderValueAndFill("gpu-base", 120, " MHz");
    setSliderValueAndFill("gpu-mem", 200, " MHz");
    setSliderValueAndFill("gpu-boost", 25, " W");
    setSliderValueAndFill("gpu-temp", 87, " °C");
    setSliderValueAndFill("gpu-tgp", 115, "");
    manualCurves.cpu = [25, 35, 50, 65, 78, 90, 100, 100];
    manualCurves.gpu = [25, 35, 50, 65, 80, 92, 100, 100];
  } else if (preset === "mode3") {
    setSliderValueAndFill("cpu-spl", 25, " W");
    setSliderValueAndFill("cpu-sppt", 32, " W");
    setSliderValueAndFill("cpu-fppt", 40, " W");
    setSliderValueAndFill("gpu-base", 0, " MHz");
    setSliderValueAndFill("gpu-mem", 0, " MHz");
    setSliderValueAndFill("gpu-boost", 10, " W");
    setSliderValueAndFill("gpu-temp", 78, " °C");
    setSliderValueAndFill("gpu-tgp", 80, "");
    manualCurves.cpu = [15, 22, 30, 38, 45, 55, 65, 75];
    manualCurves.gpu = [15, 22, 30, 38, 45, 55, 65, 75];
  }
  renderManualFanCurve();
  logConsole(`Perfil manual "${preset}" cargado en el editor.`);
}

function resetManualModeDefaults() {
  const sel = document.getElementById("manual-profile-select");
  const cur = sel ? sel.value : "mode1";
  try {
    const savedMap = JSON.parse(localStorage.getItem("vortex_manual_presets_v1") || "{}");
    delete savedMap[cur];
    localStorage.setItem("vortex_manual_presets_v1", JSON.stringify(savedMap));
  } catch (e) {}
  loadManualPreset(cur, true);
  logConsole("Valores predeterminados de fábrica restablecidos en el Modo Manual.");
  showToast({
    icon: "refresh",
    title: "Valores Predeterminados",
    message: "Ajustes de fábrica restablecidos correctamente.",
    type: "info"
  });
}

function saveManualModeConfig() {
  const sel = document.getElementById("manual-profile-select");
  const cur = sel ? sel.value : "mode1";
  const cfg = {
    spl: parseInt(document.getElementById("slider-cpu-spl")?.value || 35, 10),
    sppt: parseInt(document.getElementById("slider-cpu-sppt")?.value || 45, 10),
    fppt: parseInt(document.getElementById("slider-cpu-fppt")?.value || 60, 10),
    gpuBase: parseInt(document.getElementById("slider-gpu-base")?.value || 50, 10),
    gpuMem: parseInt(document.getElementById("slider-gpu-mem")?.value || 100, 10),
    gpuBoost: parseInt(document.getElementById("slider-gpu-boost")?.value || 25, 10),
    gpuTemp: parseInt(document.getElementById("slider-gpu-temp")?.value || 87, 10),
    gpuTgp: parseInt(document.getElementById("slider-gpu-tgp")?.value || 115, 10),
    cpuCurve: [...manualCurves.cpu],
    gpuCurve: [...manualCurves.gpu]
  };
  try {
    const savedMap = JSON.parse(localStorage.getItem("vortex_manual_presets_v1") || "{}");
    savedMap[cur] = cfg;
    localStorage.setItem("vortex_manual_presets_v1", JSON.stringify(savedMap));
  } catch (e) {}

  const saveBtn = document.querySelector(".ac-me-footer-btn.save");
  if (saveBtn) {
    const oldText = saveBtn.textContent;
    saveBtn.textContent = "Guardado";
    setTimeout(() => { saveBtn.textContent = oldText; }, 1600);
  }
  logConsole(`Configuración del perfil "${cur}" guardada permanentemente.`);
  showToast({
    icon: "save",
    title: "Perfil Guardado",
    message: `La calibración personalizada de "${cur}" se guardó en memoria permanente.`,
    type: "success"
  });
}

async function applyManualModeConfig() {
  const spl = parseInt(document.getElementById("slider-cpu-spl")?.value || 35, 10);
  const sppt = parseInt(document.getElementById("slider-cpu-sppt")?.value || 45, 10);
  const fppt = parseInt(document.getElementById("slider-cpu-fppt")?.value || 60, 10);
  const gpuBase = parseInt(document.getElementById("slider-gpu-base")?.value || 50, 10);
  const gpuMem = parseInt(document.getElementById("slider-gpu-mem")?.value || 100, 10);
  const gpuBoost = parseInt(document.getElementById("slider-gpu-boost")?.value || 25, 10);
  const gpuTemp = parseInt(document.getElementById("slider-gpu-temp")?.value || 87, 10);
  const gpuTgp = parseInt(document.getElementById("slider-gpu-tgp")?.value || 115, 10);

  const applyBtn = document.querySelector(".ac-me-footer-btn.apply");
  if (applyBtn) applyBtn.textContent = "Aplicando...";

  logConsole(`Aplicando Modo Manual: SPL ${spl}W | SPPT ${sppt}W | FPPT ${fppt}W | GPU +${gpuBase}MHz (${gpuTgp}W)...`);
  try {
    const res = await fetch(`${API_BASE}/api/manual_mode`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        spl, sppt, fppt,
        gpu_base: gpuBase,
        gpu_mem: gpuMem,
        gpu_boost: gpuBoost,
        gpu_temp: gpuTemp,
        gpu_tgp: gpuTgp,
        fan_curve: manualCurves.cpu,
        gpu_fan_curve: manualCurves.gpu
      })
    });
    if (res.ok) {
      document.querySelectorAll(".profile-card").forEach(c => {
        c.classList.toggle("active", c.dataset.prof === "MANUAL");
      });
      const pChip = document.getElementById("profile-chip");
      if (pChip) pChip.textContent = PROFILE_NAMES.MANUAL;
      if (applyBtn) {
        applyBtn.textContent = "Aplicado";
        setTimeout(() => { applyBtn.textContent = "Aplicar"; }, 1800);
      }
      logConsole(`Modo Manual aplicado con éxito (SPL ${spl}W, FPPT ${fppt}W, TGP ${gpuTgp}W y Curva Fan activa).`);
      showToast({
        icon: "check-circle",
        title: "Modo Manual Activado",
        message: `SPL ${spl}W • TGP ${gpuTgp}W • Curva de refrigeración vinculada en tiempo real.`,
        type: "success"
      });
    }
  } catch (err) {
    if (applyBtn) applyBtn.textContent = "Aplicar";
    logConsole(`Error aplicando modo manual: ${err.message}`);
  }
}

// gestion de pantalla (hz, auto ac/bateria y brillo) y bandeja
let displayState = { available_hz: [], current_hz: 0, displays: [], config: { auto_hz: false, ac_hz: null, battery_hz: null } };
let selectedDisplayId = null;
let trayTempEnabled = false;

function selectDisplay(id) {
  selectedDisplayId = id;
  renderDisplayState(displayState);
}

function renderDisplayState(data) {
  displayState = data || displayState;
  const displays = Array.isArray(displayState.displays) ? displayState.displays : [];
  if (displays.length && (!selectedDisplayId || !displays.some(d => d.id === selectedDisplayId))) {
    selectedDisplayId = displays[0].id;
  }
  const active = displays.find(d => d.id === selectedDisplayId) || displayState;

  const tabsWrap = document.getElementById("disp-monitor-tabs");
  if (tabsWrap) {
    tabsWrap.hidden = true;
  }

  const lblEl = document.getElementById("disp-panel-label");
  if (lblEl) lblEl.textContent = active.name || "Panel principal";

  const attachedCount = displays.filter(d => d.attached !== false).length;
  const isAttached = active.attached !== false;
  const btnPrimary = document.getElementById("btn-disp-primary");
  const btnConnect = document.getElementById("btn-disp-connect");
  const btnDisconnect = document.getElementById("btn-disp-disconnect");
  const projRow = document.getElementById("disp-projection-row");
  if (btnPrimary) btnPrimary.hidden = !(isAttached && !active.is_primary && active.id);
  if (btnConnect) btnConnect.hidden = !(!isAttached && active.id);
  if (btnDisconnect) btnDisconnect.hidden = !(isAttached && attachedCount > 1 && active.id);
  if (projRow) projRow.hidden = (displays.length < 2 && (displayState.physical_count || 0) < 2);
  _renderDisplayLayout(displays, active.id);

  const resEl = document.getElementById("disp-res-title");
  const hzPill = document.getElementById("disp-hz-pill");
  const adpPill = document.getElementById("disp-adapter-pill");
  const dpiPill = document.getElementById("disp-dpi-pill");
  const statusEl = document.getElementById("disp-hz-status");
  const btnsWrap = document.getElementById("disp-hz-buttons");
  const acSel = document.getElementById("disp-ac-hz");
  const batSel = document.getElementById("disp-bat-hz");

  if (resEl) {
    resEl.textContent = active && active.supported ? `${active.width} × ${active.height}` : "No detectado";
  }
  if (hzPill) hzPill.textContent = active && active.current_hz ? `${active.current_hz} Hz` : "-- Hz";
  if (adpPill) adpPill.textContent = (active && active.adapter) ? active.adapter : "Monitor";
  if (dpiPill) dpiPill.textContent = `Escala ${(active && active.dpi_scale) ? active.dpi_scale : 100}%`;

  const list = (active && Array.isArray(active.available_hz)) ? active.available_hz : [];
  if (statusEl) {
    statusEl.textContent = !isAttached
      ? "Pantalla desconectada — pulsa Conectar para activarla."
      : list.length
        ? `Frecuencia activa: ${active.current_hz} Hz (${list.length} opciones disponibles)`
        : "No se detectaron frecuencias adicionales para esta pantalla.";
  }

  if (btnsWrap) {
    btnsWrap.replaceChildren();
    list.forEach(hz => {
      const b = document.createElement("button");
      b.className = "clean-btn" + (hz === active.current_hz ? " primary active" : "");
      b.textContent = `${hz} Hz`;
      b.onclick = () => setDisplayHz(hz, active.id);
      btnsWrap.appendChild(b);
    });
  }

  const resSel = document.getElementById("disp-res-select");
  const resRow = document.getElementById("disp-res-row");
  const resList = (active && Array.isArray(active.available_resolutions)) ? active.available_resolutions : [];
  if (resRow) resRow.hidden = !(isAttached && resList.length > 0);
  if (resSel && resList.length > 0) {
    resSel.replaceChildren();
    resList.forEach(r => {
      const opt = document.createElement("option");
      opt.value = `${r.width}x${r.height}`;
      opt.textContent = r.label || `${r.width} × ${r.height}`;
      if (r.width === active.width && r.height === active.height) opt.selected = true;
      resSel.appendChild(opt);
    });
  }

  const cfg = (data && data.config) || {};
  const primaryList = (displayState && Array.isArray(displayState.available_hz)) ? displayState.available_hz : list;
  if (acSel && batSel) {
    const fillSelect = (sel, selected) => {
      sel.replaceChildren();
      primaryList.forEach(hz => {
        const opt = document.createElement("option");
        opt.value = String(hz);
        opt.textContent = `${hz} Hz`;
        if (hz === selected) opt.selected = true;
        sel.appendChild(opt);
      });
    };
    fillSelect(acSel, cfg.ac_hz);
    fillSelect(batSel, cfg.battery_hz);
  }

  const sw = document.getElementById("btn-auto-hz");
  const swLbl = document.getElementById("btn-auto-hz-label");
  const autoOn = !!cfg.auto_hz;
  if (sw) {
    sw.classList.toggle("active", autoOn);
    sw.setAttribute("aria-checked", autoOn ? "true" : "false");
  }
  if (swLbl) swLbl.textContent = autoOn ? "Encendido" : "Apagado";

  const brightSlider = document.getElementById("disp-brightness-slider");
  const brightVal = document.getElementById("disp-brightness-val");
  const brightDesc = document.getElementById("disp-brightness-desc");
  if (data && typeof data.brightness === "number") {
    if (brightSlider) {
      brightSlider.disabled = false;
      brightSlider.value = data.brightness;
    }
    if (brightVal) brightVal.textContent = `${data.brightness}%`;
    if (brightDesc) brightDesc.textContent = "Ajusta el brillo del panel integrado del notebook en tiempo real.";
  } else {
    if (brightSlider) brightSlider.disabled = true;
    if (brightVal) brightVal.textContent = "No compatible en este monitor";
    if (brightDesc) brightDesc.textContent = "Este monitor externo no expone control de brillo por WMI (usa los botones físicos del monitor o el panel interno del notebook).";
  }
}

async function loadDisplayState() {
  try {
    const res = await fetch(`${API_BASE}/api/display`);
    if (res.ok) renderDisplayState(await res.json());
  } catch (_) {}
}

async function _postDisplayAction(endpoint, body, okTitle, delayMs = 450) {
  try {
    const res = await fetch(`${API_BASE}${endpoint}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body || {})
    });
    const d = await res.json();
    if (res.ok && d.status === "ok") {
      showToast({ icon: "monitor", title: okTitle, message: "Configuración aplicada.", type: "success" });
      setTimeout(loadDisplayState, delayMs);
    } else {
      showToast({ icon: "alert-triangle", title: "Error de pantalla", message: d.message || "No se pudo aplicar.", type: "error" });
    }
  } catch (err) {
    logConsole(`Error de pantalla: ${err.message}`);
  }
}

function setDisplayPrimary() {
  if (selectedDisplayId) _postDisplayAction("/api/display/primary", { device_name: selectedDisplayId }, "Pantalla principal actualizada");
}

function connectSelectedDisplay() {
  if (selectedDisplayId) _postDisplayAction("/api/display/connect", { device_name: selectedDisplayId }, "Pantalla conectada");
}

function disconnectSelectedDisplay() {
  if (selectedDisplayId) _postDisplayAction("/api/display/disconnect", { device_name: selectedDisplayId }, "Pantalla desconectada");
}

function setDisplayProjection(mode) {
  _postDisplayAction("/api/display/projection", { mode }, "Modo de proyección actualizado", 1100);
}

function setDisplayResolution(val) {
  if (!val || !val.includes("x")) return;
  const [w, h] = val.split("x").map(Number);
  if (w > 0 && h > 0) {
    _postDisplayAction("/api/display/resolution", { width: w, height: h, device_name: selectedDisplayId || null }, `Resolución ${w} × ${h}`);
  }
}

let _dispLayoutNodes = [];

function _renderDisplayLayout(displays, activeId) {
  const card = document.getElementById("disp-layout-card");
  const canvas = document.getElementById("disp-arrange-canvas");
  const applyBtn = document.getElementById("btn-disp-apply-layout");
  const all = (displays || []).filter(d => d.width > 0 && d.height > 0);
  if (!card || !canvas) return;
  if (all.length < 2) {
    card.hidden = true;
    return;
  }
  card.hidden = false;
  if (applyBtn) applyBtn.disabled = true;

  const attached = all.filter(d => d.attached !== false);
  let nextDisconnX = attached.length
    ? Math.max(...attached.map(d => (Number.isFinite(d.x) ? d.x : 0) + d.width)) + 160
    : 0;

  _dispLayoutNodes = all.map((d, i) => {
    const isAtt = d.attached !== false;
    const nx = isAtt ? (Number.isFinite(d.x) ? d.x : 0) : nextDisconnX;
    if (!isAtt) nextDisconnX += d.width + 120;
    return {
      id: d.id,
      num: i + 1,
      attached: isAtt,
      name: d.monitor || d.name || `Pantalla ${i + 1}`,
      w: d.width,
      h: d.height,
      x: nx,
      y: isAtt && Number.isFinite(d.y) ? d.y : 0,
    };
  });

  const cw = canvas.clientWidth || 720;
  const ch = canvas.clientHeight || 164;
  const minX = Math.min(..._dispLayoutNodes.map(n => n.x));
  const maxX = Math.max(..._dispLayoutNodes.map(n => n.x + n.w));
  const minY = Math.min(..._dispLayoutNodes.map(n => n.y));
  const maxY = Math.max(..._dispLayoutNodes.map(n => n.y + n.h));
  const spanW = Math.max(1920, maxX - minX);
  const spanH = Math.max(1080, maxY - minY);
  const scale = Math.min((cw - 64) / spanW, (ch - 26) / spanH, 0.11);
  const offX = (cw - (maxX - minX) * scale) / 2 - minX * scale;
  const offY = (ch - (maxY - minY) * scale) / 2 - minY * scale;

  const _overlaps = (ax, ay, aw, ah, bx, by, bw, bh) =>
    ax < bx + bw - 2 && ax + aw > bx + 2 && ay < by + bh - 2 && ay + ah > by + 2;

  canvas.replaceChildren();
  _dispLayoutNodes.forEach(node => {
    const box = document.createElement("div");
    box.className = "disp-arrange-box" + (node.id === activeId ? " active" : "") + (node.attached ? "" : " disconnected");
    box.style.width = `${Math.round(node.w * scale)}px`;
    box.style.height = `${Math.round(node.h * scale)}px`;
    box.style.left = `${Math.round(node.x * scale + offX)}px`;
    box.style.top = `${Math.round(node.y * scale + offY)}px`;

    const num = document.createElement("span");
    num.className = "disp-arrange-num";
    num.textContent = String(node.num);
    const nm = document.createElement("span");
    nm.className = "disp-arrange-name";
    nm.textContent = node.name;
    const rs = document.createElement("span");
    rs.className = "disp-arrange-res";
    rs.textContent = node.attached ? `${node.w}×${node.h}` : "Desconectada";
    box.append(num, nm, rs);

    if (!node.attached) {
      box.addEventListener("click", () => selectDisplay(node.id));
      canvas.appendChild(box);
      return;
    }

    box.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      box.setPointerCapture(ev.pointerId);
      const startX = ev.clientX;
      const startY = ev.clientY;
      const origLeft = parseFloat(box.style.left);
      const origTop = parseFloat(box.style.top);
      let moved = false;
      box.classList.add("dragging");

      const onMove = (me) => {
        const dx = me.clientX - startX;
        const dy = me.clientY - startY;
        if (Math.abs(dx) > 4 || Math.abs(dy) > 4) moved = true;
        let nx = origLeft + dx;
        let ny = origTop + dy;
        const bw = node.w * scale;
        const bh = node.h * scale;
        const snap = 16;
        _dispLayoutNodes.forEach(other => {
          if (other.id === node.id || !other.attached) return;
          const ox = other.x * scale + offX;
          const oy = other.y * scale + offY;
          const ow = other.w * scale;
          const oh = other.h * scale;
          if (Math.abs(nx - (ox + ow)) < snap) nx = ox + ow;
          if (Math.abs((nx + bw) - ox) < snap) nx = ox - bw;
          if (Math.abs(nx - ox) < snap) nx = ox;
          if (Math.abs(ny - oy) < snap) ny = oy;
          if (Math.abs((ny + bh) - (oy + oh)) < snap) ny = oy + oh - bh;
          if (Math.abs(ny - (oy + oh)) < snap) ny = oy + oh;
          if (Math.abs((ny + bh) - oy) < snap) ny = oy - bh;
        });
        box.style.left = `${Math.round(nx)}px`;
        box.style.top = `${Math.round(ny)}px`;
      };

      const onUp = () => {
        box.classList.remove("dragging");
        box.removeEventListener("pointermove", onMove);
        box.removeEventListener("pointerup", onUp);
        if (!moved) {
          selectDisplay(node.id);
          return;
        }
        let fx = parseFloat(box.style.left);
        let fy = parseFloat(box.style.top);
        const bw = node.w * scale;
        const bh = node.h * scale;
        // evitar que una pantalla quede encima de otra al soltar
        for (const other of _dispLayoutNodes) {
          if (other.id === node.id || !other.attached) continue;
          const ox = other.x * scale + offX;
          const oy = other.y * scale + offY;
          const ow = other.w * scale;
          const oh = other.h * scale;
          if (_overlaps(fx, fy, bw, bh, ox, oy, ow, oh)) {
            const cands = [
              { x: ox + ow, y: fy },
              { x: ox - bw, y: fy },
              { x: fx, y: oy + oh },
              { x: fx, y: oy - bh },
            ];
            cands.sort((a, b) => Math.hypot(a.x - fx, a.y - fy) - Math.hypot(b.x - fx, b.y - fy));
            fx = cands[0].x;
            fy = cands[0].y;
          }
        }
        box.style.left = `${Math.round(fx)}px`;
        box.style.top = `${Math.round(fy)}px`;
        node.x = Math.round((fx - offX) / scale);
        node.y = Math.round((fy - offY) / scale);
        if (applyBtn) applyBtn.disabled = false;
      };

      box.addEventListener("pointermove", onMove);
      box.addEventListener("pointerup", onUp);
    });

    canvas.appendChild(box);
  });
}

function applyDisplayLayout() {
  const activeNodes = _dispLayoutNodes.filter(n => n.attached);
  if (activeNodes.length < 2) return;
  const positions = activeNodes.map(n => ({ id: n.id, x: n.x, y: n.y }));
  _postDisplayAction("/api/display/layout", { positions }, "Orden de pantallas aplicado", 700);
}

function identifyDisplays() {
  const btn = document.getElementById("btn-disp-identify");
  if (btn) btn.disabled = true;
  fetch("/api/display/identify", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({})
  })
    .then(r => r.json())
    .then(res => {
      if (res && res.status === "ok") {
        showToast("Identificando pantallas...", "info");
      } else {
        showToast((res && res.message) || "No se pudieron identificar las pantallas", "error");
      }
    })
    .catch(() => showToast("Error de conexión con el motor", "error"))
    .finally(() => {
      setTimeout(() => { if (btn) btn.disabled = false; }, 1200);
    });
}

async function setDisplayHz(hz, deviceName = null) {
  try {
    const res = await fetch(`${API_BASE}/api/display/hz`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ hz, device_name: deviceName })
    });
    const d = await res.json();
    if (res.ok && d.status === "ok") {
      logConsole(`Pantalla cambiada a ${hz} Hz.`);
      showToast({ icon: "monitor", title: `Pantalla a ${hz} Hz`, message: "Tasa de refresco aplicada.", type: "success" });
      await loadDisplayState();
    } else {
      showToast({ icon: "alert-triangle", title: "Error de pantalla", message: d.message || "No se pudo cambiar Hz.", type: "error" });
    }
  } catch (err) {
    logConsole(`Error cambiando Hz: ${err.message}`);
  }
}

async function saveDisplayAutoConfig(nextAuto) {
  const acSel = document.getElementById("disp-ac-hz");
  const batSel = document.getElementById("disp-bat-hz");
  const autoHz = typeof nextAuto === "boolean" ? nextAuto : !!(displayState.config && displayState.config.auto_hz);
  const payload = {
    auto_hz: autoHz,
    ac_hz: acSel && acSel.value ? parseInt(acSel.value, 10) : null,
    battery_hz: batSel && batSel.value ? parseInt(batSel.value, 10) : null
  };
  try {
    const res = await fetch(`${API_BASE}/api/display/config`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });
    if (res.ok) {
      await loadDisplayState();
    }
  } catch (_) {}
}

function toggleAutoHz() {
  const next = !(displayState.config && displayState.config.auto_hz);
  saveDisplayAutoConfig(next);
}

function previewBrightness(val) {
  const el = document.getElementById("disp-brightness-val");
  if (el) el.textContent = `${val}%`;
}

async function applyBrightness(val) {
  try {
    const res = await fetch(`${API_BASE}/api/display/brightness`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ brightness: parseInt(val, 10) })
    });
    const d = await res.json();
    if (!res.ok) {
      showToast({ icon: "alert-triangle", title: "Brillo", message: d.message || "No se pudo ajustar el brillo.", type: "error" });
    }
  } catch (_) {}
}

async function openWindowsDisplaySettings() {
  try {
    await fetch(`${API_BASE}/api/display/settings`, { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" });
  } catch (_) {}
}

function paintTrayConfig(cfg) {
  trayTempEnabled = !!(cfg && cfg.temp_icon);
  const btn = document.getElementById("btn-tray-temp");
  const lbl = document.getElementById("btn-tray-temp-label");
  if (btn) {
    btn.classList.toggle("active", trayTempEnabled);
    btn.setAttribute("aria-checked", trayTempEnabled ? "true" : "false");
  }
  if (lbl) lbl.textContent = trayTempEnabled ? "Encendido" : "Apagado";
}

async function loadTrayConfig() {
  try {
    const res = await fetch(`${API_BASE}/api/tray/config`);
    if (res.ok) paintTrayConfig(await res.json());
  } catch (_) {}
}

async function refreshAudioDevices() {
  const wrap = document.getElementById("audio-output-selector");
  if (!wrap) return;
  try {
    const res = await fetch(`${API_BASE}/api/audio_devices`);
    if (!res.ok) return;
    const data = await res.json();
    const devs = Array.isArray(data.devices) ? data.devices : [];
    wrap.replaceChildren();
    devs.forEach(d => {
      const btn = document.createElement("button");
      btn.className = "clean-btn mini" + (d.is_default ? " primary active" : "");
      btn.textContent = d.name;
      btn.onclick = () => setDefaultAudioDevice(d.id, d.name);
      wrap.appendChild(btn);
    });
  } catch (_) {}
}

async function setDefaultAudioDevice(id, name) {
  try {
    const res = await fetch(`${API_BASE}/api/audio_devices/default`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id })
    });
    if (res.ok) {
      logConsole(`Salida de audio cambiada a: ${name}`);
      await Promise.all([refreshAudioDevices(), refreshAudioMixer()]);
    }
  } catch (_) {}
}

async function toggleTrayTempIcon() {
  try {
    const res = await fetch(`${API_BASE}/api/tray/config`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ temp_icon: !trayTempEnabled })
    });
    if (res.ok) paintTrayConfig(await res.json());
  } catch (_) {}
}

// inicializacion
