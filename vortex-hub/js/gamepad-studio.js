// estudio del mando ps5 y xbox, dualsensex, navegacion con mando y tarjetas de perifericos
let _lastBatteryDevicesJson = null;
let _gsOpen = false;
let _gsPollTimer = null;
let _gsDeadzone = 5;
let _gsMode = "ds4";
let _gsIsDualSense = true;

function _tiltGamepad3D(e, el) {
  if (!el) return;
  const r = el.getBoundingClientRect();
  const x = ((e.clientX - r.left) / Math.max(1, r.width)) - 0.5;
  const y = ((e.clientY - r.top) / Math.max(1, r.height)) - 0.5;
  el.style.transform = `perspective(900px) rotateY(${(x * 16).toFixed(1)}deg) rotateX(${(-y * 14).toFixed(1)}deg)`;
}

const _GS_LED_COLOR_NAMES = {
  "#3b82f6": "Azul",
  "#0055ff": "Azul",
  "#22d3ee": "Cian",
  "#00f0ff": "Cian",
  "#38bdf8": "Azul Hielo",
  "#a855f7": "Morado",
  "#ec4899": "Rosa",
  "#ef4444": "Rojo",
  "#f97316": "Naranja",
  "#eab308": "Amarillo",
  "#22c55e": "Verde",
  "#10b981": "Esmeralda",
  "#f2f0fa": "Blanco",
  "#ffffff": "Blanco",
  "rainbow": "Arcoíris",
  "auto": "Auto",
  "off": "Apagado"
};

function _updateGsRange(slider, valId, suffix = "%") {
  if (!slider) return;
  const min = Number(slider.min || 0);
  const max = Number(slider.max || 100);
  const val = Number(slider.value || 0);
  const pct = Math.max(0, Math.min(100, ((val - min) / Math.max(1, max - min)) * 100));
  slider.style.setProperty("--v", `${pct.toFixed(1)}%`);
  if (valId) {
    const lbl = document.getElementById(valId);
    if (lbl) lbl.textContent = `${val}${suffix}`;
  }
}

function _syncGamepadLabels(mode) {
  _gsMode = mode === "xbox" ? "xbox" : "ds4";
  const devPs = document.getElementById("dev1");
  const devXb = document.getElementById("dev2");
  if (devPs) devPs.checked = (_gsMode !== "xbox");
  if (devXb) devXb.checked = (_gsMode === "xbox");
}

let _gsCurrentLedColor = "#a855f7";
let _gsCurrentPlayerLeds = "all";
let _lastGamepadBattery = null;
let _gsLastValidBatPct = null;
let _gsLastValidBatCharging = false;
let _gsFocusIdx = 0;
let _gsLastNavTime = 0;
let _gsPrevBtns = {};
let _gsRafId = null;
let _gsLastBackendLive = null;

function previewDualSenseLedColor(col) {
  const raw = String(col || "#a855f7").toLowerCase();
  const barCol = raw === "off" ? "#1e293b" : (raw === "auto" || raw === "rainbow" ? "#a855f7" : col);
  _gsCurrentLedColor = barCol;
  const nameEl = document.getElementById("gs-led-color-name");
  if (nameEl) {
    nameEl.textContent = _GS_LED_COLOR_NAMES[raw] || String(col).toUpperCase();
  }
  const brSlider = document.getElementById("gs-led-bright-slider");
  const brScale = brSlider ? Math.max(0.15, Number(brSlider.value || 100) / 100) : 1;
  const isDefaultPurple = (barCol.toLowerCase() === "#a855f7");
  ["gs-led-bar-l", "gs-led-bar-r"].forEach(id => {
    const el = document.getElementById(id);
    if (el) {
      el.setAttribute("stroke", raw === "off" ? "transparent" : barCol);
      const baseOp = isDefaultPurple ? 0.28 : 0.82;
      el.setAttribute("stroke-opacity", raw === "off" ? "0" : (baseOp * brScale).toFixed(2));
    }
  });
  const aside = document.getElementById("gs-aside");
  if (aside) {
    aside.style.setProperty("--gs-aside-glow", raw === "off" ? "transparent" : `${barCol}66`);
  }
  const imgPs5 = document.getElementById("gs-img-ps5");
  if (imgPs5) {
    imgPs5.style.filter = raw === "off"
      ? "drop-shadow(0 14px 24px rgba(0,0,0,0.65))"
      : `drop-shadow(0 14px 24px rgba(0,0,0,0.6)) drop-shadow(0 0 22px ${barCol}44)`;
  }
  document.querySelectorAll('input[name="gs_col"]').forEach(inp => {
    const v = (inp.value || "").toLowerCase();
    const match = (v === raw) || (raw === "#00f0ff" && v === "#22d3ee") || (raw === "#0055ff" && v === "#3b82f6") || (raw === "#ffffff" && v === "#f2f0fa");
    inp.checked = match;
  });
}

function _applyPlayerLedsSvg(mode) {
  _gsCurrentPlayerLeds = mode || "all";
  document.querySelectorAll('input[name="gs_led"]').forEach(inp => {
    inp.checked = (inp.value === _gsCurrentPlayerLeds);
  });
  const activeMap = {
    off: [],
    center: [2],
    two: [1, 3],
    three: [1, 2, 3],
    four: [0, 1, 3, 4],
    all: [0, 1, 2, 3, 4]
  };
  const onIdx = activeMap[_gsCurrentPlayerLeds] || [0, 1, 2, 3, 4];
  for (let i = 0; i < 5; i++) {
    const el = document.getElementById(`gs-pled-${i}`);
    if (!el) continue;
    const isOn = onIdx.includes(i);
    el.setAttribute("fill", isOn ? "#ffffff" : "rgba(255,255,255,0.08)");
    if (isOn) el.setAttribute("filter", "url(#gs-led-glow)");
    else el.removeAttribute("filter");
  }
}

function _updateGsBatteryUi(pct, charging) {
  const valEl = document.getElementById("gs-bat-val");
  const fillEl = document.getElementById("gs-bat-fill");
  const subEl = document.getElementById("gs-bat-sub");

  if (typeof pct === "number" && pct >= 0) {
    _gsLastValidBatPct = Math.max(0, Math.min(100, Math.round(pct)));
    _gsLastValidBatCharging = !!charging;
  } else if (_gsLastValidBatPct === null && _lastGamepadBattery) {
    if (typeof _lastGamepadBattery.pct === "number" && _lastGamepadBattery.pct >= 0) {
      _gsLastValidBatPct = Math.max(0, Math.min(100, Math.round(_lastGamepadBattery.pct)));
      _gsLastValidBatCharging = !!_lastGamepadBattery.plugged;
    } else if (_lastGamepadBattery.level) {
      _gsLastValidBatPct = { "Vacía": 10, "Baja": 25, "Media": 60, "Llena": 100 }[_lastGamepadBattery.level] || null;
      _gsLastValidBatCharging = !!_lastGamepadBattery.plugged;
    }
  }

  const resolvedPct = _gsLastValidBatPct;
  const resolvedCharging = _gsLastValidBatCharging;

  if (resolvedPct !== null) {
    const nextVal = `${resolvedPct}%`;
    const nextSub = resolvedCharging ? "Cargando mando" : "Carga restante del mando";
    const nextBg = resolvedPct <= 20 ? "#ef4444" : (resolvedPct <= 45 ? "#f59e0b" : "#4ade80");
    if (valEl && valEl.textContent !== nextVal) valEl.textContent = nextVal;
    if (fillEl) {
      if (fillEl.style.width !== nextVal) fillEl.style.width = nextVal;
      if (fillEl.style.background !== nextBg) fillEl.style.background = nextBg;
    }
    if (subEl && subEl.textContent !== nextSub) subEl.textContent = nextSub;
  } else {
    if (valEl && valEl.textContent !== "—%") valEl.textContent = "—%";
    if (fillEl && fillEl.style.width !== "0%") fillEl.style.width = "0%";
    const waitSub = "Carga restante del mando";
    if (subEl && subEl.textContent !== waitSub) subEl.textContent = waitSub;
  }
}

function _applyDualSenseUi(cfg) {
  if (!cfg) return;
  try { localStorage.setItem("vortex_dualsense_cfg", JSON.stringify(cfg)); } catch (e) {}
  const mode = cfg.mode === "xbox" ? "xbox" : "ds4";
  _syncGamepadLabels(mode);

  const curve = cfg.curve || "linear";
  document.querySelectorAll('input[name="gs_cv"]').forEach(r => {
    r.checked = (r.value === curve);
  });

  const idleVal = (typeof cfg.idle_timeout === "number") ? String(cfg.idle_timeout) : "15";
  document.querySelectorAll('input[name="gs_off"]').forEach(r => {
    r.checked = (r.value === idleVal);
  });

  const psSw = document.getElementById("gs-powersave-sw");
  const xbDimSw = document.getElementById("gs-xb-dim-sw");
  const psOn = cfg.power_save !== undefined ? !!cfg.power_save : true;
  if (psSw) psSw.checked = psOn;
  if (xbDimSw) xbDimSw.checked = psOn;

  const l2Mode = cfg.trigger_l2_mode || "auto";
  document.querySelectorAll('input[name="gs_l2m"]').forEach(r => {
    r.checked = (r.value === l2Mode);
  });

  const r2Mode = cfg.trigger_r2_mode || "auto";
  document.querySelectorAll('input[name="gs_r2m"]').forEach(r => {
    r.checked = (r.value === r2Mode);
  });

  const autoLbl = cfg.trigger_auto_label || "Auto · En espera de juego";
  const l2Sub = document.getElementById("gs-l2-auto-sub");
  const r2Sub = document.getElementById("gs-r2-auto-sub");
  if (l2Sub) l2Sub.textContent = (l2Mode === "auto") ? autoLbl : "Resistencia manual del motor izquierdo";
  if (r2Sub) r2Sub.textContent = (r2Mode === "auto") ? autoLbl : "Resistencia manual del motor derecho";

  const trigForceSlider = document.getElementById("gs-trig-force-slider");
  if (trigForceSlider && typeof cfg.trigger_force === "number") {
    trigForceSlider.value = cfg.trigger_force;
    _updateGsRange(trigForceSlider, "gs-trig-force-val", "%");
  }

  const dsxUdpSw = document.getElementById("gs-dsx-udp-sw");
  if (dsxUdpSw) {
    dsxUdpSw.checked = (cfg.dsx_udp_enabled !== undefined ? !!cfg.dsx_udp_enabled : true);
  }

  const hairOn = !!cfg.hair_triggers;
  const hairSw = document.getElementById("gs-hair-sw");
  const xbHairSw = document.getElementById("gs-xb-hair-sw");
  if (hairSw) hairSw.checked = hairOn;
  if (xbHairSw) xbHairSw.checked = hairOn;

  const invSw = document.getElementById("gs-inverty-sw");
  if (invSw) invSw.checked = !!cfg.invert_y;

  const tpSw = document.getElementById("gs-touchpad-sw");
  if (tpSw) tpSw.checked = !!cfg.touchpad_mouse;

  const micSw = document.getElementById("gs-mic-sw");
  if (micSw) micSw.checked = !cfg.mic_mute;
  const micLed = document.getElementById("gs-svg-mic-led");
  if (micLed) {
    micLed.setAttribute("fill", cfg.mic_mute ? "#fb923c" : "transparent");
  }

  const rumbEnSw = document.getElementById("gs-rumble-en-sw");
  if (rumbEnSw) rumbEnSw.checked = (cfg.rumble_enabled !== undefined ? !!cfg.rumble_enabled : true);

  const rumbIntSlider = document.getElementById("gs-rumble-int-slider");
  if (rumbIntSlider && typeof cfg.rumble_intensity === "number") {
    rumbIntSlider.value = cfg.rumble_intensity;
    _updateGsRange(rumbIntSlider, "gs-rumble-int-val", "%");
  }

  const dz = document.getElementById("ds-dz-slider");
  if (dz && typeof cfg.deadzone === "number") {
    _gsDeadzone = cfg.deadzone;
    dz.value = Math.min(Number(dz.max || 20), cfg.deadzone);
    _updateGsRange(dz, "ds-dz-val", "%");
  }

  const brSlider = document.getElementById("gs-led-bright-slider");
  const xbBrSlider = document.getElementById("gs-xb-bright-slider");
  if (typeof cfg.led_brightness === "number") {
    if (brSlider) {
      brSlider.value = cfg.led_brightness;
      _updateGsRange(brSlider, "gs-led-bright-val", "%");
    }
    if (xbBrSlider) {
      xbBrSlider.value = cfg.led_brightness;
      _updateGsRange(xbBrSlider, "gs-xb-bright-val", "%");
    }
  }

  if (cfg.led_color) {
    previewDualSenseLedColor(cfg.led_color);
  }
  _applyPlayerLedsSvg(cfg.player_leds || "all");

  _updateGsBatteryUi(cfg.battery_pct, !!cfg.battery_charging);
}

function resetDualSenseDefaults() {
  setDualSenseConfig({
    mode: "ds4",
    deadzone: 5,
    curve: "linear",
    hair_triggers: false,
    invert_y: false,
    touchpad_mouse: false,
    mic_mute: false,
    led_color: "#a855f7",
    led_brightness: 100,
    rainbow_speed: 4,
    player_leds: "all",
    idle_timeout: 15,
    power_save: true,
    rumble_enabled: true,
    rumble_intensity: 80,
    trigger_l2_mode: "auto",
    trigger_r2_mode: "auto",
    trigger_force: 85,
    dsx_udp_enabled: true
  });
}

function _readBrowserGamepadLive() {
  try {
    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    for (let i = 0; i < pads.length; i++) {
      const gp = pads[i];
      if (!gp || !gp.connected) continue;
      const b = idx => !!(gp.buttons[idx] && gp.buttons[idx].pressed);
      const v = idx => (gp.buttons[idx] ? Number(gp.buttons[idx].value || 0) : 0);
      return {
        lx: Number(gp.axes[0] || 0),
        ly: Number(gp.axes[1] || 0),
        rx: Number(gp.axes[2] || 0),
        ry: Number(gp.axes[3] || 0),
        l2: v(6),
        r2: v(7),
        buttons: {
          cross: b(0),
          circle: b(1),
          square: b(2),
          triangle: b(3),
          l1: b(4),
          r1: b(5),
          l2_btn: b(6) || v(6) > 0.15,
          r2_btn: b(7) || v(7) > 0.15,
          share: b(8),
          options: b(9),
          l3: b(10),
          r3: b(11),
          dpad_up: b(12),
          dpad_down: b(13),
          dpad_left: b(14),
          dpad_right: b(15),
          ps: b(16),
          touchpad: b(17)
        }
      };
    }
  } catch (e) {}
  return null;
}

function _mergeGamepadLive(backendLive, browserLive) {
  if (!backendLive && !browserLive) {
    return { lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0, buttons: {} };
  }
  if (!backendLive) return browserLive;
  if (!browserLive) return backendLive;
  const mergedBtns = { ...(backendLive.buttons || {}) };
  Object.keys(browserLive.buttons || {}).forEach(k => {
    if (browserLive.buttons[k]) mergedBtns[k] = true;
  });
  const pickAxis = (a, b) => Math.abs(a || 0) >= Math.abs(b || 0) ? (a || 0) : (b || 0);
  return {
    lx: pickAxis(backendLive.lx, browserLive.lx),
    ly: pickAxis(backendLive.ly, browserLive.ly),
    rx: pickAxis(backendLive.rx, browserLive.rx),
    ry: pickAxis(backendLive.ry, browserLive.ry),
    l2: Math.max(backendLive.l2 || 0, browserLive.l2 || 0),
    r2: Math.max(backendLive.r2 || 0, browserLive.r2 || 0),
    buttons: mergedBtns
  };
}

let _gsNavZone = "sidebar"; // "sidebar" | "main"

function _getGsSidebarLabels() {
  const modal = document.getElementById("gamepad-studio-modal");
  return modal ? Array.from(modal.querySelectorAll(".nav .nv")) : [];
}

function _getGsActiveTabIndex() {
  const idx = ["t1", "t2", "t3", "t4"].findIndex(id => {
    const el = document.getElementById(id);
    return el && el.checked;
  });
  return idx >= 0 ? idx : 0;
}

function _setGsActiveTabByIndex(idx) {
  const tabs = ["t1", "t2", "t3", "t4"];
  const safeIdx = ((idx % tabs.length) + tabs.length) % tabs.length;
  const el = document.getElementById(tabs[safeIdx]);
  if (el) el.checked = true;
  return safeIdx;
}

function _getGsFocusableItems() {
  const modal = document.getElementById("gamepad-studio-modal");
  if (!modal) return [];
  const activeTabIdx = _getGsActiveTabIndex();
  const pnClass = `.pn${activeTabIdx + 1}`;
  const modeSel = _gsMode === "xbox" ? ".xb" : ".ps";
  const hiddenBranch = _gsMode === "xbox" ? ".ps" : ".xb";

  const items = [];
  const devSw = modal.querySelector(".devsw");
  if (devSw) items.push(devSw);

  const panel = modal.querySelector(pnClass);
  if (panel) {
    panel.querySelectorAll(".blk, .row").forEach(el => {
      if (el.closest(hiddenBranch) && !el.closest(modeSel)) return;
      items.push(el);
    });
  }
  modal.querySelectorAll(".gs-aside-btns .btn").forEach(b => items.push(b));
  return items;
}

function _applyGsFocusRing() {
  const modal = document.getElementById("gamepad-studio-modal");
  if (!modal) return;
  modal.querySelectorAll(".gs-gp-focus").forEach(el => el.classList.remove("gs-gp-focus"));
  if (_gsNavZone === "sidebar") {
    const navs = _getGsSidebarLabels();
    const curTab = _getGsActiveTabIndex();
    const target = navs[curTab];
    if (target) {
      target.classList.add("gs-gp-focus");
      target.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
    return;
  }
  const items = _getGsFocusableItems();
  if (!items.length) return;
  _gsFocusIdx = Math.max(0, Math.min(items.length - 1, _gsFocusIdx));
  const target = items[_gsFocusIdx];
  if (target) {
    target.classList.add("gs-gp-focus");
    target.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
}

function _stepGsNav(action) {
  if (!_gsOpen) return;
  const items = _getGsFocusableItems();

  if (action === "tab_prev" || action === "tab_next") {
    const cur = _getGsActiveTabIndex();
    _setGsActiveTabByIndex(cur + (action === "tab_next" ? 1 : -1));
    _gsFocusIdx = 0;
    _applyGsFocusRing();
    return;
  }

  if (action === "back") {
    if (_gsNavZone === "main") {
      _gsNavZone = "sidebar";
      _applyGsFocusRing();
    } else {
      closeGamepadStudio();
    }
    return;
  }

  if (action === "rumble") {
    testGamepadRumble();
    return;
  }

  if (_gsNavZone === "sidebar") {
    const cur = _getGsActiveTabIndex();
    if (action === "up") {
      _setGsActiveTabByIndex(cur - 1);
      _applyGsFocusRing();
    } else if (action === "down") {
      _setGsActiveTabByIndex(cur + 1);
      _applyGsFocusRing();
    } else if (action === "right" || action === "accept") {
      _gsNavZone = "main";
      _gsFocusIdx = 0;
      _applyGsFocusRing();
    }
    return;
  }

  // _gsnavzone === "main"
  if (!items.length) return;
  _gsFocusIdx = Math.max(0, Math.min(items.length - 1, _gsFocusIdx));
  const curEl = items[_gsFocusIdx];

  if (action === "up") {
    _gsFocusIdx = (_gsFocusIdx - 1 + items.length) % items.length;
    _applyGsFocusRing();
  } else if (action === "down") {
    _gsFocusIdx = (_gsFocusIdx + 1) % items.length;
    _applyGsFocusRing();
  } else if (action === "left" || action === "right") {
    const dir = action === "right" ? 1 : -1;
    if (!curEl) return;
    if (curEl.classList.contains("devsw")) {
      if (action === "left" && _gsMode !== "xbox") {
        _gsNavZone = "sidebar";
        _applyGsFocusRing();
      } else {
        setDualSenseConfig({ mode: action === "right" ? "xbox" : "ds4" });
      }
      return;
    }
    const slider = curEl.querySelector("input.rg");
    const radios = Array.from(curEl.querySelectorAll('input[type="radio"]'));
    if (slider) {
      const step = Number(slider.max || 100) <= 25 ? 1 : 5;
      const curVal = Number(slider.value || 0);
      if (action === "left" && curVal <= Number(slider.min || 0)) {
        _gsNavZone = "sidebar";
        _applyGsFocusRing();
        return;
      }
      const nv = Math.max(Number(slider.min || 0), Math.min(Number(slider.max || 100), curVal + dir * step));
      slider.value = nv;
      slider.dispatchEvent(new Event("input", { bubbles: true }));
      slider.dispatchEvent(new Event("change", { bubbles: true }));
    } else if (radios.length) {
      let rIdx = radios.findIndex(r => r.checked);
      if (rIdx < 0) rIdx = 0;
      if (action === "left" && rIdx === 0) {
        _gsNavZone = "sidebar";
        _applyGsFocusRing();
        return;
      }
      const nIdx = Math.max(0, Math.min(radios.length - 1, rIdx + dir));
      if (nIdx !== rIdx) {
        radios[nIdx].checked = true;
        radios[nIdx].dispatchEvent(new Event("change", { bubbles: true }));
      }
    } else if (action === "left") {
      // si es una fila de switch o boton sin control horizontal, izquierda vuelve al menu lateral
      _gsNavZone = "sidebar";
      _applyGsFocusRing();
    }
  } else if (action === "accept") {
    if (!curEl) return;
    const sw = curEl.querySelector("input.sw");
    const radios = Array.from(curEl.querySelectorAll('input[type="radio"]'));
    if (sw) {
      sw.checked = !sw.checked;
      sw.dispatchEvent(new Event("change", { bubbles: true }));
    } else if (radios.length) {
      let rIdx = radios.findIndex(r => r.checked);
      const nIdx = (rIdx + 1) % radios.length;
      radios[nIdx].checked = true;
      radios[nIdx].dispatchEvent(new Event("change", { bubbles: true }));
    } else if (curEl.tagName === "BUTTON") {
      curEl.click();
    } else if (curEl.classList.contains("devsw")) {
      setDualSenseConfig({ mode: _gsMode === "xbox" ? "ds4" : "xbox" });
    }
  }
}

function _handleGamepadMenuNav(live) {
  if (!_gsOpen || !live) return;
  const btns = live.buttons || {};
  const now = performance.now();
  const edge = k => !!btns[k] && !_gsPrevBtns[k];

  if (edge("l1")) _stepGsNav("tab_prev");
  else if (edge("r1")) _stepGsNav("tab_next");
  else if (edge("triangle")) _stepGsNav("rumble");
  else if (edge("circle")) {
    _gsPrevBtns = { ...btns };
    _stepGsNav("back");
    return;
  } else if (edge("cross")) {
    _stepGsNav("accept");
  }

  const up = btns.dpad_up || (live.ly < -0.55);
  const down = btns.dpad_down || (live.ly > 0.55);
  const left = btns.dpad_left || (live.lx < -0.55);
  const right = btns.dpad_right || (live.lx > 0.55);

  if ((up || down || left || right) && (now - _gsLastNavTime > 175)) {
    if (up) _stepGsNav("up");
    else if (down) _stepGsNav("down");
    else if (left) _stepGsNav("left");
    else if (right) _stepGsNav("right");
    _gsLastNavTime = now;
  }

  _gsPrevBtns = { ...btns };
}

function _renderGamepadLive(data) {
  if (data) {
    _gsLastBackendLive = data.live || null;
    if (typeof data.battery_pct === "number") {
      _updateGsBatteryUi(data.battery_pct, !!data.battery_charging);
    }
  }
  const browserLive = _readBrowserGamepadLive();
  const live = _mergeGamepadLive(_gsLastBackendLive, browserLive);
  const connected = !!(
    (data && data.bridge_active) ||
    _gsLastBackendLive ||
    browserLive ||
    _lastGamepadBattery
  );

  const pill = document.getElementById("gs-status-pill");
  const dot = document.getElementById("gs-status-dot");
  const connKey = connected ? "1" : "0";
  if (pill && pill.dataset.conn !== connKey) {
    pill.dataset.conn = connKey;
    pill.innerHTML = connected
      ? `<span class="ps">PlayStation · Conectado</span><span class="xb">Xbox · Conectado</span>`
      : `<span class="ps">PlayStation · Esperando señal</span><span class="xb">Xbox · Esperando señal</span>`;
  }
  if (dot) {
    const nextDotBg = connected ? "#4ade80" : "#f59e0b";
    if (dot.style.background !== nextDotBg) dot.style.background = nextDotBg;
  }

  // iluminar botones presionados sobre la imagen del mando
  const btns = live.buttons || {};
  document.querySelectorAll("#gamepad-studio-modal [data-gpbtn]").forEach(el => {
    const key = el.getAttribute("data-gpbtn");
    el.classList.toggle("pressed", !!btns[key]);
  });

  // movimiento en vivo de ambos sticks sobre la imagen (solo ilumina el anillo al mover o presionar l3/r3)
  const trL = `translate(${((live.lx || 0) * 11).toFixed(1)}, ${((live.ly || 0) * 11).toFixed(1)})`;
  const trR = `translate(${((live.rx || 0) * 11).toFixed(1)}, ${((live.ry || 0) * 11).toFixed(1)})`;
  const movL = Math.hypot(live.lx || 0, live.ly || 0) > 0.06;
  const movR = Math.hypot(live.rx || 0, live.ry || 0) > 0.06;
  ["gs-stick-l", "gs-xb-stick-l"].forEach(id => {
    const el = document.getElementById(id);
    if (el) {
      el.setAttribute("transform", trL);
      const c = el.querySelector(".gs-ov-stick");
      if (c) c.classList.toggle("moving", movL);
    }
  });
  ["gs-stick-r", "gs-xb-stick-r"].forEach(id => {
    const el = document.getElementById(id);
    if (el) {
      el.setAttribute("transform", trR);
      const c = el.querySelector(".gs-ov-stick");
      if (c) c.classList.toggle("moving", movR);
    }
  });

  // inclinacion 3d sutil de la imagen al mover los sticks fisicos
  const stage = document.getElementById("gs-3d-stage");
  if (stage) {
    const mag = Math.hypot(live.lx || 0, live.ly || 0, live.rx || 0, live.ry || 0);
    if (mag > 0.08) {
      const rxTilt = -((live.ly || 0) * 9 + (live.ry || 0) * 5);
      const ryTilt = ((live.lx || 0) * 10 + (live.rx || 0) * 6);
      stage.style.transform = `perspective(900px) rotateY(${ryTilt.toFixed(1)}deg) rotateX(${rxTilt.toFixed(1)}deg)`;
    }
  }

  _handleGamepadMenuNav(live);
}

function _gsAnimLoop() {
  if (!_gsOpen) return;
  _renderGamepadLive(null);
  _gsRafId = requestAnimationFrame(_gsAnimLoop);
}

async function _pollGamepadLive() {
  if (!_gsOpen) return;
  try {
    const res = await fetch(`${API_BASE}/api/gamepad/live`);
    if (res.ok) _renderGamepadLive(await res.json());
  } catch (e) {}
  if (_gsOpen) _gsPollTimer = setTimeout(_pollGamepadLive, 110);
}

let _gsMouseBound = false;
function _bindGsMouseZoneSync() {
  if (_gsMouseBound) return;
  const modal = document.getElementById("gamepad-studio-modal");
  if (!modal) return;
  _gsMouseBound = true;
  modal.addEventListener("pointerdown", e => {
    const nv = e.target.closest(".nav .nv");
    if (nv) {
      _gsNavZone = "sidebar";
      _applyGsFocusRing();
      return;
    }
    const items = _getGsFocusableItems();
    const hit = e.target.closest(".main .blk, .main .row, .main .devsw, .gs-aside-btns .btn");
    if (hit) {
      const idx = items.indexOf(hit);
      if (idx >= 0) {
        _gsNavZone = "main";
        _gsFocusIdx = idx;
        _applyGsFocusRing();
      }
    }
  });
}

function openGamepadStudio(devName) {
  const modal = document.getElementById("gamepad-studio-modal");
  if (!modal) return;
  _bindGsMouseZoneSync();
  const nl = String(devName || "").toLowerCase();
  _gsIsDualSense = !nl || nl.includes("dualsense") || nl.includes("wireless controller") || nl.includes("playstation");
  if (nl.includes("xbox")) {
    _syncGamepadLabels("xbox");
  }
  modal.hidden = false;
  _gsOpen = true;
  _gsNavZone = "sidebar";
  _gsFocusIdx = 0;
  _updateGsBatteryUi(null, false);
  refreshDualSenseConfig();
  _renderGamepadLive(null);
  setTimeout(_applyGsFocusRing, 40);
  clearTimeout(_gsPollTimer);
  _pollGamepadLive();
  cancelAnimationFrame(_gsRafId);
  _gsRafId = requestAnimationFrame(_gsAnimLoop);
}

document.addEventListener("keydown", e => {
  if (!_gsOpen) return;
  const tag = (e.target && e.target.tagName) ? e.target.tagName.toUpperCase() : "";
  const isTextInput = tag === "INPUT" && e.target.type !== "radio" && e.target.type !== "checkbox" && e.target.type !== "range";
  if (isTextInput) return;

  if (e.key === "Escape") {
    e.preventDefault();
    closeGamepadStudio();
  } else if (e.key === "Backspace") {
    e.preventDefault();
    _stepGsNav("back");
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    _stepGsNav("up");
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    _stepGsNav("down");
  } else if (e.key === "ArrowLeft") {
    e.preventDefault();
    _stepGsNav("left");
  } else if (e.key === "ArrowRight") {
    e.preventDefault();
    _stepGsNav("right");
  } else if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    _stepGsNav("confirm");
  } else if (e.key === "PageUp" || e.key === "[") {
    e.preventDefault();
    _stepGsNav("prevTab");
  } else if (e.key === "PageDown" || e.key === "]") {
    e.preventDefault();
    _stepGsNav("nextTab");
  }
});

function closeGamepadStudio() {
  const modal = document.getElementById("gamepad-studio-modal");
  if (modal) modal.hidden = true;
  _gsOpen = false;
  clearTimeout(_gsPollTimer);
  cancelAnimationFrame(_gsRafId);
}

// global ps5 console controller navigation (main app window)
let _appFocusIdx = -1;
let _appPrevButtons = {};

function _getAppFocusableItems() {
  const activeTab = document.querySelector(".tab-content.active");
  if (!activeTab) return [];
  const candidates = Array.from(activeTab.querySelectorAll(
    "button:not([disabled]), .ac-mode-card, .ds-mode-btn, .ds-preset-btn, .et-toggle input[type='checkbox'], .et-slider, select"
  ));
  return candidates.filter(el => el.offsetParent !== null);
}

function _applyAppFocusRing() {
  document.querySelectorAll(".gp-app-focus").forEach(el => el.classList.remove("gp-app-focus"));
  const items = _getAppFocusableItems();
  if (_appFocusIdx < 0 || !items.length) return;
  _appFocusIdx = ((_appFocusIdx % items.length) + items.length) % items.length;
  const target = items[_appFocusIdx];
  if (target) {
    const card = target.closest(".bento-card, .settings-card, .ac-mode-card") || target;
    card.classList.add("gp-app-focus");
    target.classList.add("gp-app-focus");
    target.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
}

function _cycleAppMainTab(dir) {
  const tabs = Array.from(document.querySelectorAll(".nav-menu .nav-item:not([hidden]), .nav-menu .nav-btn:not([hidden])"));
  if (!tabs.length) return;
  const curIdx = Math.max(0, tabs.findIndex(b => b.classList.contains("active")));
  const nextIdx = (curIdx + dir + tabs.length) % tabs.length;
  tabs[nextIdx].click();
  _appFocusIdx = 0;
  setTimeout(_applyAppFocusRing, 50);
}

function _pollGlobalAppGamepad() {
  if (!_gsOpen && document.visibilityState === "visible") {
    const live = _readW3CGamepad();
    if (live && live.connected && live.buttons) {
      const b = live.buttons;
      const jp = k => Boolean(b[k]) && !Boolean(_appPrevButtons[k]);
      if (jp("l1")) _cycleAppMainTab(-1);
      else if (jp("r1")) _cycleAppMainTab(1);
      else if (jp("square")) openGamepadStudio("DualSense Wireless Controller");
      else if (jp("triangle")) {
        if (typeof optimizeRam === "function") optimizeRam();
      } else if (jp("down") || jp("right")) {
        const items = _getAppFocusableItems();
        if (items.length) {
          _appFocusIdx = _appFocusIdx < 0 ? 0 : (_appFocusIdx + 1) % items.length;
          _applyAppFocusRing();
        }
      } else if (jp("up") || jp("left")) {
        const items = _getAppFocusableItems();
        if (items.length) {
          _appFocusIdx = _appFocusIdx <= 0 ? items.length - 1 : _appFocusIdx - 1;
          _applyAppFocusRing();
        }
      } else if (jp("cross")) {
        const items = _getAppFocusableItems();
        if (_appFocusIdx >= 0 && items[_appFocusIdx]) {
          items[_appFocusIdx].click();
        }
      } else if (jp("circle")) {
        _appFocusIdx = -1;
        _applyAppFocusRing();
      }
      _appPrevButtons = Object.assign({}, b);
    }
  }
  requestAnimationFrame(_pollGlobalAppGamepad);
}
requestAnimationFrame(_pollGlobalAppGamepad);

async function testGamepadRumble() {
  try {
    await fetch(`${API_BASE}/api/gamepad/rumble`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{}"
    });
  } catch (e) {}
}

async function refreshDualSenseConfig() {
  try {
    const res = await fetch(`${API_BASE}/api/peripherals`);
    if (res.ok) _applyDualSenseUi(await res.json());
  } catch (e) {}
}

async function setDualSenseConfig(patch) {
  try {
    const res = await fetch(`${API_BASE}/api/peripherals`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch)
    });
    if (res.ok) _applyDualSenseUi(await res.json());
  } catch (e) {}
}

function updateBatteryDevices(devices) {
  const container = document.getElementById("sidebar-devices-list");
  const countBadge = document.getElementById("dev-count-badge");
  if (!container) return;

  const sig = JSON.stringify(devices || []);
  const gpDev = (devices || []).find(d => d && d.type === "gamepad" && hasNum(d.percent)) ||
                (devices || []).find(d => d && d.type === "gamepad");
  if (gpDev) {
    _lastGamepadBattery = {
      pct: hasNum(gpDev.percent) ? gpDev.percent : null,
      level: gpDev.level || null,
      status: gpDev.status || "",
      plugged: !!gpDev.plugged
    };
    if (_gsOpen) _updateGsBatteryUi(_lastGamepadBattery.pct, _lastGamepadBattery.plugged);
  }
  if (sig === _lastBatteryDevicesJson) return;
  _lastBatteryDevicesJson = sig;

  if (!devices || devices.length === 0) {
    container.innerHTML = `
      <div class="ac-empty-devices">
        <div class="ac-crosshair-plus">+</div>
        <div class="ac-empty-text">
          <strong>No hay dispositivos conectados</strong>
          <p>Conecta un ratón, teclado, auriculares o mando (USB, 2.4 GHz o Bluetooth) y aparecerá aquí.</p>
        </div>
      </div>
    `;
    if (countBadge) countBadge.textContent = "0";
    return;
  }

  if (countBadge) countBadge.textContent = devices.length;

  let html = "";
  devices.forEach(dev => {
    let icon = "bluetooth";
    if (dev.type === "headphone") icon = "headphones";
    else if (dev.type === "mouse") icon = "mouse";
    else if (dev.type === "keyboard") icon = "keyboard";
    else if (dev.type === "gamepad") icon = "gamepad";
    else if (dev.type === "laptop") {
      icon = dev.plugged ? "plug" : "battery";
      const pwrTxt = document.getElementById("manual-power-state-text");
      if (pwrTxt) pwrTxt.textContent = dev.plugged ? "Enchufado" : "En Batería";
    }
    else if (dev.type === "desktop") {
      icon = "monitor";
      const pwrTxt = document.getElementById("manual-power-state-text");
      if (pwrTxt) pwrTxt.textContent = "Enchufado";
    }

    // solo se muestra el % si el dispositivo/windows lo informa; xinput entrega un nivel, no un %
    const hasPct = hasNum(dev.percent);
    const pct = hasPct ? dev.percent : null;
    const levelPct = { "Vacía": 5, "Baja": 25, "Media": 60, "Llena": 100 }[dev.level];
    const barPct = hasPct ? pct : (levelPct || 0);
    const colorClass = !hasPct && !dev.level ? "" : barPct > 60 ? "green" : barPct >= 20 ? "orange" : "red";
    const pctLabel = hasPct ? `${pct}%` : (dev.level ? dev.level : "—");
    const statusText = dev.status || (dev.plugged ? "Cargando (AC)" : "Conectado");

    const isGamepad = dev.type === "gamepad";
    const devNameEsc = escapeHtml(dev.name).replace(/'/g, "&#39;");

    html += `
      <div class="dev-card-item">
        <div class="dev-icon">${ic(icon)}</div>
        <div class="dev-info">
          <span class="dev-name" title="${escapeHtml(dev.name)}">${escapeHtml(dev.name)}</span>
          <span class="dev-status">${escapeHtml(statusText)}</span>
        </div>
        ${isGamepad ? `<button class="dev-cfg-btn" onclick="openGamepadStudio('${devNameEsc}')" title="Abrir panel completo del mando (pulsaciones, drift, zona muerta y LED)">${ic("sliders")}</button>` : ""}
        ${hasPct || dev.level ? `
        <div class="dev-battery-box" title="Batería informada por el dispositivo">
          <span class="dev-bat-pct ${colorClass}">${pctLabel}</span>
          <div class="dev-bat-bar">
            <div class="dev-bat-fill ${colorClass}" style="width: ${Math.min(100, Math.max(0, barPct))}%;"></div>
          </div>
        </div>` : ""}
      </div>
    `;
  });

  container.innerHTML = html;
}

// 2. dibujo de grafica termica en tiempo real
