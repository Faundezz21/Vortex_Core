// suite de audio, ecualizador de 10 bandas, equalizer apo y mezclador por aplicacion
const EQ_FREQUENCIES = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
let currentEqBands = [2, -1, -2, 0, 1, 2, 5, 6, 4, 2];
let activePresetKey = "fps";

// variables web audio api
let webAudioCtx = null;
let eqFilterNodes = [];
let masterGainNode = null;
let synthBeatInterval = null;
let isAudioTestPlaying = false;
let extraBassBoostActive = true;
let voiceClarityActive = true;

const eqPresets = {
  fps: { name: "FPS Competitivo (Pasos)", vals: [2, -1, -2, 0, 1, 2, 5, 6, 4, 2] },
  bass: { name: "Bass Boost Explosivo", vals: [8, 7, 5, 2, 0, 0, 1, 2, 3, 3] },
  music: { name: "Música Hi-Fi (Harman)", vals: [3, 2, 1, 0, 1, 2, 3, 4, 4, 5] },
  movie: { name: "Cine & Diálogos", vals: [4, 3, 1, 2, 4, 4, 3, 2, 2, 1] },
  flat: { name: "Plano / Neutral (Flat)", vals: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }
};

function initWebAudioEngine() {
  if (webAudioCtx) return;
  const AudioContextClass = window.AudioContext || window.webkitAudioContext;
  if (!AudioContextClass) return;

  webAudioCtx = new AudioContextClass();

  // crear los 10 filtros parametricos biquadfilternode en cadena
  eqFilterNodes = EQ_FREQUENCIES.map((freq, idx) => {
    const filter = webAudioCtx.createBiquadFilter();
    filter.type = "peaking";
    filter.frequency.value = freq;
    filter.Q.value = 1.4;
    filter.gain.value = currentEqBands[idx] || 0;
    return filter;
  });

  // conectar filtros en serie
  for (let i = 0; i < eqFilterNodes.length - 1; i++) {
    eqFilterNodes[i].connect(eqFilterNodes[i + 1]);
  }

  // master gain node
  masterGainNode = webAudioCtx.createGain();
  masterGainNode.gain.value = 0.35; // Volumen seguro y agradable

  eqFilterNodes[eqFilterNodes.length - 1].connect(masterGainNode);
  masterGainNode.connect(webAudioCtx.destination);
}

let isEqEnabled = true;
let previousBandsBeforeDisable = [2, -1, -2, 0, 1, 2, 5, 6, 4, 2];
let previousPresetBeforeDisable = "fps";

function toggleEqMaster() {
  setEqEnabled(!isEqEnabled);
}

function setEqEnabled(enable) {
  isEqEnabled = enable;
  const btn = document.getElementById("btn-toggle-eq");
  const badge = document.getElementById("eq-current-preset-label");
  const wrapper = document.querySelector(".eq-bands-wrapper");
  const banner = document.getElementById("eq-bypass-notice");
  const bassBtn = document.getElementById("btn-bass-boost");
  const voiceBtn = document.getElementById("btn-voice-clarity");

  if (!isEqEnabled) {
    previousBandsBeforeDisable = [...currentEqBands];
    previousPresetBeforeDisable = activePresetKey;

    if (btn) {
      btn.className = "toggle-pill eq-off";
      btn.textContent = "Ecualizador desactivado";
    }
    if (badge) {
      badge.textContent = "Estado: DESACTIVADO (Modo Normal / Bypass)";
      badge.classList.add("muted-badge");
    }
    if (wrapper) wrapper.classList.add("eq-bypassed");
    if (banner) banner.style.display = "flex";

    document.querySelectorAll(".audio-preset-card").forEach(c => c.classList.remove("active"));
    const flatCard = document.querySelector('.audio-preset-card[data-preset="flat"]');
    if (flatCard) flatCard.classList.add("active");

    initWebAudioEngine();
    if (webAudioCtx && eqFilterNodes.length > 0) {
      eqFilterNodes.forEach(node => {
        node.gain.setTargetAtTime(0, webAudioCtx.currentTime, 0.05);
      });
    }

    logConsole("Ecualizador DESACTIVADO. Sonido normal original de fábrica restaurado (Modo Bypass).");
  } else {
    if (btn) {
      btn.className = "toggle-pill active";
      btn.textContent = "Ecualizador activado";
    }
    if (badge) badge.classList.remove("muted-badge");
    if (wrapper) wrapper.classList.remove("eq-bypassed");
    if (banner) banner.style.display = "none";

    if (previousPresetBeforeDisable && previousPresetBeforeDisable !== "flat") {
      applyAudioPreset(previousPresetBeforeDisable);
    } else {
      currentEqBands = [...previousBandsBeforeDisable];
      currentEqBands.forEach((val, idx) => {
        const slider = document.querySelector(`.eq-slider[data-band="${idx}"]`);
        if (slider) slider.value = val;
        const dbText = document.getElementById(`db-val-${idx}`);
        if (dbText) dbText.textContent = `${val > 0 ? '+' : ''}${val} dB`;
        updateDspFilterGain(idx, val);
      });
      if (badge) badge.textContent = `Preset Activo: Personalizado`;
    }

    logConsole("Ecualizador ACTIVADO. Perfil acústico en funcionamiento.");
  }

  sendEqToBackend();
}

function updateDspFilterGain(idx, dbVal) {
  if (eqFilterNodes[idx] && webAudioCtx) {
    if (!isEqEnabled) {
      eqFilterNodes[idx].gain.setTargetAtTime(0, webAudioCtx.currentTime, 0.05);
      return;
    }
    let effectiveDb = parseFloat(dbVal);
    // aplicar realce adicional si bass boost esta activo en sub-graves
    if (extraBassBoostActive && (idx === 0 || idx === 1)) {
      effectiveDb += 4;
    }
    // aplicar realce adicional de claridad vocal en 1khz - 2khz
    if (voiceClarityActive && (idx === 5 || idx === 6)) {
      effectiveDb += 2.5;
    }
    eqFilterNodes[idx].gain.setTargetAtTime(effectiveDb, webAudioCtx.currentTime, 0.05);
  }
}

function applyAudioPreset(presetKey) {
  const preset = eqPresets[presetKey];
  if (!preset) return;
  activePresetKey = presetKey;
  currentEqBands = [...preset.vals];

  // si se selecciona un perfil y el ecualizador estaba apagado, encenderlo
  if (!isEqEnabled && presetKey !== "flat") {
    isEqEnabled = true;
    const btn = document.getElementById("btn-toggle-eq");
    const wrapper = document.querySelector(".eq-bands-wrapper");
    const banner = document.getElementById("eq-bypass-notice");
    const badge = document.getElementById("eq-current-preset-label");
    if (btn) {
      btn.className = "toggle-pill active";
      btn.textContent = "Ecualizador activado";
    }
    if (badge) badge.classList.remove("muted-badge");
    if (wrapper) wrapper.classList.remove("eq-bypassed");
    if (banner) banner.style.display = "none";
  }

  initWebAudioEngine();

  document.querySelectorAll(".audio-preset-card").forEach(c => {
    c.classList.toggle("active", c.dataset.preset === presetKey);
  });

  const lbl = document.getElementById("eq-current-preset-label");
  if (lbl) {
    if (presetKey === "flat") {
      lbl.textContent = `Preset Activo: Plano / Normal (Bypass 0 dB)`;
    } else {
      lbl.textContent = `Preset Activo: ${preset.name}`;
    }
  }

  preset.vals.forEach((val, idx) => {
    const slider = document.querySelector(`.eq-slider[data-band="${idx}"]`);
    if (slider) slider.value = val;
    const dbText = document.getElementById(`db-val-${idx}`);
    if (dbText) dbText.textContent = `${val > 0 ? '+' : ''}${val} dB`;
    updateDspFilterGain(idx, val);
  });

  // enviar curva al backend para persistencia y sincronizacion con equalizer apo
  sendEqToBackend();
  logConsole(`Perfil Acústico [${preset.name}] aplicado.`);
}

function updateEqBand(idx, val) {
  initWebAudioEngine();

  if (!isEqEnabled) {
    isEqEnabled = true;
    const btn = document.getElementById("btn-toggle-eq");
    const wrapper = document.querySelector(".eq-bands-wrapper");
    const banner = document.getElementById("eq-bypass-notice");
    const badge = document.getElementById("eq-current-preset-label");
    if (btn) {
      btn.className = "toggle-pill active";
      btn.textContent = "Ecualizador activado";
    }
    if (badge) badge.classList.remove("muted-badge");
    if (wrapper) wrapper.classList.remove("eq-bypassed");
    if (banner) banner.style.display = "none";
  }

  const dbVal = parseFloat(val);
  currentEqBands[idx] = dbVal;

  const dbText = document.getElementById(`db-val-${idx}`);
  if (dbText) dbText.textContent = `${dbVal > 0 ? '+' : ''}${dbVal} dB`;

  updateDspFilterGain(idx, dbVal);

  document.querySelectorAll(".audio-preset-card").forEach(c => c.classList.remove("active"));
  const lbl = document.getElementById("eq-current-preset-label");
  if (lbl) lbl.textContent = `Preset Activo: Personalizado (${dbVal > 0 ? '+' : ''}${dbVal} dB en ${EQ_FREQUENCIES[idx]} Hz)`;

  sendEqToBackend();
}

async function sendEqToBackend() {
  try {
    await fetch(`${API_BASE}/api/set_eq`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        enabled: isEqEnabled,
        bands: isEqEnabled ? currentEqBands : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        preset: isEqEnabled ? activePresetKey : "flat",
        bass_boost: isEqEnabled ? extraBassBoostActive : false,
        voice_clarity: isEqEnabled ? voiceClarityActive : false
      })
    });
  } catch (err) {}
}

// sintetizador de prueba en vivo (ritmo, graves y pasos)
function toggleAudioTest() {
  initWebAudioEngine();
  if (webAudioCtx.state === "suspended") {
    webAudioCtx.resume();
  }

  const btn = document.getElementById("btn-audio-test");
  const statusLbl = document.getElementById("test-audio-status");

  if (isAudioTestPlaying) {
    // detener reproduccion
    clearInterval(synthBeatInterval);
    synthBeatInterval = null;
    isAudioTestPlaying = false;
    if (btn) btn.innerHTML = `${ic("play")}<span>Reproducir prueba</span>`;
    if (statusLbl) {
      statusLbl.textContent = "En pausa";
      statusLbl.classList.remove("playing");
    }
    logConsole("Monitor de prueba de audio detenido.");
    return;
  }

  // iniciar reproduccion
  isAudioTestPlaying = true;
  if (btn) btn.innerHTML = `${ic("stop")}<span>Detener</span>`;
  if (statusLbl) {
    statusLbl.textContent = "Reproduciendo";
    statusLbl.classList.add("playing");
  }

  logConsole("Reproduciendo señal de prueba. Mueve los sliders para escuchar el cambio en tiempo real.");

  let step = 0;
  const playStep = () => {
    if (!isAudioTestPlaying || !webAudioCtx) return;
    const now = webAudioCtx.currentTime;

    // 1. kick 808 sub-bass potente (cada 2 pasos) -> sensible a 31hz - 125hz
    if (step % 2 === 0) {
      const osc = webAudioCtx.createOscillator();
      const gain = webAudioCtx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(140, now);
      osc.frequency.exponentialRampToValueAtTime(38, now + 0.14);
      gain.gain.setValueAtTime(0.8, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.28);
      osc.connect(gain);
      gain.connect(eqFilterNodes[0]);
      osc.start(now);
      osc.stop(now + 0.29);
    }

    // 2. ruido de pisadas / recarga (pasos 1 y 3) -> sensible a 2khz - 6khz (fps pasos)
    if (step % 2 === 1) {
      const noiseBuffer = webAudioCtx.createBuffer(1, webAudioCtx.sampleRate * 0.08, webAudioCtx.sampleRate);
      const output = noiseBuffer.getChannelData(0);
      for (let i = 0; i < noiseBuffer.length; i++) {
        output[i] = Math.random() * 2 - 1;
      }
      const noise = webAudioCtx.createBufferSource();
      noise.buffer = noiseBuffer;
      const noiseFilter = webAudioCtx.createBiquadFilter();
      noiseFilter.type = "bandpass";
      noiseFilter.frequency.value = 3200; // Frecuencia típica de pasos
      noiseFilter.Q.value = 2.0;

      const noiseGain = webAudioCtx.createGain();
      noiseGain.gain.setValueAtTime(0.35, now);
      noiseGain.gain.exponentialRampToValueAtTime(0.01, now + 0.07);

      noise.connect(noiseFilter);
      noiseFilter.connect(noiseGain);
      noiseGain.connect(eqFilterNodes[0]);
      noise.start(now);
    }

    // 3. acorde armonico musical -> sensible a 500hz - 2khz
    const chordFreqs = [261.63, 329.63, 392.00, 523.25]; // C Major
    chordFreqs.forEach(freq => {
      const osc = webAudioCtx.createOscillator();
      const gain = webAudioCtx.createGain();
      osc.type = "triangle";
      osc.frequency.setValueAtTime(freq, now);
      gain.gain.setValueAtTime(0.06, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.22);
      osc.connect(gain);
      gain.connect(eqFilterNodes[0]);
      osc.start(now);
      osc.stop(now + 0.24);
    });

    step = (step + 1) % 4;
  };

  playStep();
  synthBeatInterval = setInterval(playStep, 260); // ~115 BPM
}

async function openSoundSettings() {
  logConsole("Abriendo panel de propiedades y mejoras de sonido de Windows...");
  try {
    await fetch(`${API_BASE}/api/open_sound_settings`, { method: "POST" });
  } catch (e) {
    logConsole("Error al abrir panel de sonido.");
  }
}

async function refreshApoStatus() {
  const apoBar = document.getElementById("eq-apo-bar");
  const pill = document.getElementById("apo-status-pill");
  const installBtn = document.getElementById("btn-apo-install");
  const cfgBtn = document.getElementById("btn-apo-configurator");
  const cfgLbl = document.getElementById("btn-apo-cfg-label");
  const applyBtn = document.getElementById("btn-apo-apply");
  const descEl = document.getElementById("apo-helper-desc");
  if (!pill) return;
  try {
    const res = await fetch(`${API_BASE}/api/apo_status`);
    if (!res.ok) return;
    const d = await res.json();
    if (d.installed && d.configured) {
      if (apoBar) apoBar.hidden = true;
      pill.textContent = "● Activo y listo";
      pill.className = "apo-status-pill ok";
    } else if (d.installed) {
      if (apoBar) apoBar.hidden = false;
      pill.textContent = "Falta elegir dispositivo";
      pill.className = "apo-status-pill missing";
      if (installBtn) installBtn.hidden = true;
      if (cfgBtn) { cfgBtn.hidden = false; cfgBtn.disabled = !d.configurator_exists; }
      if (cfgLbl) cfgLbl.textContent = "Elegir auriculares / altavoces";
      if (applyBtn) applyBtn.hidden = true;
      if (descEl) descEl.textContent = "Equalizer APO ya está instalado. Solo abre el configurador una vez, marca tus auriculares/altavoces y reinicia si te lo pide.";
    } else {
      if (apoBar) apoBar.hidden = false;
      pill.textContent = "No instalado";
      pill.className = "apo-status-pill missing";
      if (installBtn) installBtn.hidden = false;
      if (cfgBtn) cfgBtn.hidden = true;
      if (applyBtn) applyBtn.hidden = true;
      if (descEl) descEl.textContent = "Instala el motor gratuito Equalizer APO en 1 clic desde aquí para aplicar el EQ a todos tus juegos.";
    }
  } catch (e) {}
}

async function installEqualizerAPO() {
  const btn = document.getElementById("btn-apo-install");
  if (btn) {
    btn.disabled = true;
    btn.querySelector("span").textContent = "Instalando Equalizer APO...";
  }
  try {
    const res = await fetch(`${API_BASE}/api/install_apo`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{}"
    });
    const d = await res.json().catch(() => ({}));
    if (res.ok && d.status === "ok") {
      showToast({
        icon: "check-circle",
        title: "Equalizer APO instalado",
        message: "Ahora marca tus auriculares/altavoces en la ventana que se abrió y reinicia si lo pide.",
        type: "success",
        duration: 6000
      });
      await refreshApoStatus();
      openApoAction("configurator");
    } else {
      showToast({
        icon: "alert-triangle",
        title: "No se pudo instalar automático",
        message: d.message || "Abriendo página oficial para descarga manual.",
        type: "error",
        duration: 5000
      });
      if (!d.needs_admin) openApoAction("download");
    }
  } catch (e) {
    openApoAction("download");
  } finally {
    if (btn) {
      btn.disabled = false;
      btn.querySelector("span").textContent = "Instalar Equalizer APO (1 clic)";
    }
  }
}

async function openApoAction(action) {
  try {
    const res = await fetch(`${API_BASE}/api/open_apo_setup`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action })
    });
    if (res.ok) {
      if (action === "download") {
        showToast({
          icon: "globe",
          title: "Descarga de Equalizer APO",
          message: "Se abrió la página oficial en tu navegador. Instálalo, abre Configurator, marca tus auriculares y reinicia si lo pide.",
          type: "info",
          duration: 5500
        });
      } else if (action === "configurator") {
        showToast({
          icon: "sliders",
          title: "Configurator abierto",
          message: "Marca tu dispositivo de salida en Playback devices, pulsa OK y reinicia Windows si te lo solicita.",
          type: "info",
          duration: 5000
        });
      }
    } else {
      const err = await res.json().catch(() => ({}));
      showToast({
        icon: "alert",
        title: "Equalizer APO no encontrado",
        message: err.message || "Descarga e instala Equalizer APO primero.",
        type: "warning"
      });
    }
  } catch (e) {
    logConsole("Error al ejecutar acción de Equalizer APO.");
  }
}

async function syncEqualizerAPO() {
  logConsole("Exportando curva de 10 bandas a Equalizer APO...");
  try {
    const res = await fetch(`${API_BASE}/api/set_eq`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        enabled: isEqEnabled,
        bands: isEqEnabled ? currentEqBands : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        preset: isEqEnabled ? activePresetKey : "flat",
        bass_boost: isEqEnabled ? extraBassBoostActive : false,
        voice_clarity: isEqEnabled ? voiceClarityActive : false
      })
    });
    if (res.ok) {
      const d = await res.json();
      refreshApoStatus();
      if (d.apo_synced) {
        logConsole("Curva sincronizada en vivo con Equalizer APO (config.txt).");
        showToast({
          icon: "check-circle",
          title: "Curva aplicada en Equalizer APO",
          message: "Se actualizó config.txt. Si es la primera vez que lo instalas, recuerda marcar tus auriculares en Configurator.",
          type: "success",
          duration: 4500
        });
      } else {
        logConsole("Equalizer APO no detectado en C:\\Program Files\\EqualizerAPO.");
        showToast({
          icon: "alert",
          title: "Falta instalar Equalizer APO",
          message: "Tu curva se guardó aquí, pero para aplicarla en juegos debes descargar Equalizer APO, marcar tus auriculares en Configurator y volver a pulsar Aplicar.",
          type: "warning",
          duration: 6000
        });
      }
    }
  } catch (err) {
    logConsole("Error al sincronizar con APO.");
  }
}

function toggleAudioEnhance(type) {
  initWebAudioEngine();
  const btnId = type === 'bass' ? 'btn-bass-boost' : type === 'voice' ? 'btn-voice-clarity' : 'btn-loudness-eq';
  const btn = document.getElementById(btnId);
  if (!btn) return;

  if (type === 'bass') {
    extraBassBoostActive = !extraBassBoostActive;
    btn.classList.toggle("active", extraBassBoostActive);
    btn.textContent = extraBassBoostActive ? "Activo (+4 dB)" : "Desactivado";
    updateDspFilterGain(0, currentEqBands[0]);
    updateDspFilterGain(1, currentEqBands[1]);
    logConsole(`Realce de graves (Bass Boost): ${extraBassBoostActive ? "ACTIVADO (+4dB en sub)" : "DESACTIVADO"}.`);
  } else if (type === 'voice') {
    voiceClarityActive = !voiceClarityActive;
    btn.classList.toggle("active", voiceClarityActive);
    btn.textContent = voiceClarityActive ? "Activo" : "Desactivado";
    updateDspFilterGain(5, currentEqBands[5]);
    updateDspFilterGain(6, currentEqBands[6]);
    logConsole(`Claridad vocal: ${voiceClarityActive ? "ACTIVADA" : "DESACTIVADA"}.`);
  } else if (type === 'loudness') {
    const active = btn.classList.toggle("active");
    btn.textContent = active ? "Activo (compresión)" : "Desactivado";
    logConsole(active 
      ? "Loudness EQ: Para activar la compresión de pasos en todo el sistema, marca 'Loudness Equalization' en las propiedades de Windows." 
      : "Loudness EQ desactivado."
    );
    if (active) openSoundSettings();
  }
  sendEqToBackend();
}

// mezclador de audio por aplicacion (eartrumpet suite)
let audioMixerInterval = null;
let currentMasterMuted = false;
let currentMasterVolume = 50;
let masterDebounceTimer = null;
let appDebounceTimers = {};
let isUserInteractingWithAudio = false;
let userInteractionTimeout = null;

function markAudioInteraction() {
  isUserInteractingWithAudio = true;
  clearTimeout(userInteractionTimeout);
  userInteractionTimeout = setTimeout(() => {
    isUserInteractingWithAudio = false;
  }, 1200);
}

function getAppIcon(name) {
  const n = (name || "").toLowerCase();
  if (n.includes("spotify") || n.includes("music") || n.includes("música")) return "music";
  if (n.includes("discord") || n.includes("teams") || n.includes("whatsapp")) return "message";
  if (["chrome", "brave", "edge", "firefox", "opera"].some(b => n.includes(b))) return "globe";
  if (n.includes("steam") || n.includes("cs2") || n.includes("valorant") || n.includes("game")) return "gamepad";
  if (n.includes("sistema") || n.includes("system")) return "bell";
  return "volume";
}

function getAppDisplayName(rawName, defaultDisp) {
  if (defaultDisp) return defaultDisp;
  if (!rawName) return "Aplicación";
  if (rawName.toLowerCase().endsWith(".exe")) {
    return rawName.slice(0, -4);
  }
  return rawName;
}

async function refreshAudioMixer() {
  try {
    const res = await fetch(`${API_BASE}/api/audio_mixer`);
    if (!res.ok) return;
    const data = await res.json();

    // 1. master volume
    if (data.master && !isUserInteractingWithAudio) {
      currentMasterMuted = !!data.master.muted;
      const masterKnown = hasNum(data.master.volume);
      if (masterKnown) currentMasterVolume = data.master.volume;

      const slider = document.getElementById("master-volume-slider");
      const valText = document.getElementById("master-vol-text");
      const muteBtn = document.getElementById("master-mute-btn");
      const icon = document.getElementById("master-vol-icon");
      const devLbl = document.getElementById("master-device-label");

      if (slider && masterKnown) slider.value = currentMasterVolume;
      if (valText) valText.textContent = masterKnown ? `${currentMasterVolume}%` : ND;
      if (devLbl && data.master.device_name) {
        devLbl.textContent = data.master.device_name;
        const heroDevice = document.getElementById("active-audio-device-name");
        if (heroDevice) heroDevice.textContent = data.master.device_name;
      }
      if (muteBtn) {
        muteBtn.classList.toggle("muted", currentMasterMuted);
        muteBtn.innerHTML = ic(currentMasterMuted ? "volume-x" : "volume");
      }
      if (icon) {
        icon.innerHTML = ic(currentMasterMuted ? "volume-x" : "volume");
      }
    }

    // 1b. estado del microfono predeterminado
    const micRow = document.getElementById("et-mic-row");
    if (micRow && !isUserInteractingWithAudio) {
      if (data.mic) {
        micRow.hidden = false;
        const micSlider = document.getElementById("mic-volume-slider");
        const micText = document.getElementById("mic-vol-text");
        const micMuteBtn = document.getElementById("mic-mute-btn");
        const micIcon = document.getElementById("mic-vol-icon");
        const micLabel = document.getElementById("mic-device-label");
        if (micSlider) micSlider.value = data.mic.volume ?? 80;
        if (micText) micText.textContent = `${data.mic.volume ?? 80}%`;
        if (micLabel) micLabel.textContent = data.mic.name || "Micrófono predeterminado";
        currentMicMuted = !!data.mic.muted;
        if (micMuteBtn) {
          micMuteBtn.classList.toggle("muted", currentMicMuted);
          micMuteBtn.innerHTML = ic("mic");
        }
        if (micIcon) {
          micIcon.style.color = currentMicMuted ? "var(--accent-red)" : "";
        }
      } else {
        micRow.hidden = true;
      }
    }

    // 2. apps sessions (dispositivo predeterminado)
    const grid = document.getElementById("et-apps-grid");
    const otherWrap = document.getElementById("et-other-devices");
    if (!grid) return;

    const apps = data.apps || [];
    if (!isUserInteractingWithAudio) {
      if (apps.length === 0) {
        grid.innerHTML = `<div class="dev-item-loading" style="grid-column: 1 / -1; text-align: center; padding: 14px;">No hay aplicaciones reproduciendo audio en este momento.<br><small style="color: var(--text-secondary); font-size: 11px;">Abre Spotify, YouTube, Discord o un juego para controlar su volumen individual.</small></div>`;
      } else {
        grid.innerHTML = renderAppCardsHtml(apps, null, "main");
      }

      // 3. otros dispositivos activos (colapsado para no saturar la vista principal; 1 clic en tray abre el flyout)
      if (otherWrap) {
        const others = (data.devices || []).filter(d => !d.is_default);
        if (!others.length) {
          otherWrap.innerHTML = "";
        } else {
          const wasOpen = Boolean(otherWrap.querySelector("details[open]"));
          const cardsHtml = others.map((dev, idx) => {
            const devEsc = String(dev.id || "").replace(/\\/g, "\\\\").replace(/'/g, "\\'");
            const nameEsc = String(dev.name || "").replace(/'/g, "\\'");
            const uid = `d${idx}`;
            const devAppsHtml = (dev.apps && dev.apps.length)
              ? `<div class="et-apps-grid et-sub-apps">${renderAppCardsHtml(dev.apps, devEsc, uid)}</div>`
              : "";
            return `
              <div class="et-device-block">
                <div class="et-master-row et-sub-master">
                  <div class="et-master-info">
                    <span class="et-master-icon">${ic(dev.muted ? "volume-x" : "volume")}</span>
                    <div class="et-master-titles">
                      <strong>${dev.name}</strong>
                      <small>${(dev.apps && dev.apps.length) ? `${dev.apps.length} sesión(es) activa(s)` : "Sin aplicaciones activas"}</small>
                    </div>
                  </div>
                  <div class="et-slider-container">
                    <input type="range" min="0" max="100" value="${dev.volume ?? 50}" class="et-slider" oninput="onDeviceMasterVolumeInput('${uid}', '${devEsc}', this.value)">
                    <span class="et-vol-val" id="dev-vol-text-${uid}">${dev.volume ?? 50}%</span>
                  </div>
                  <button class="et-mute-btn ${dev.muted ? "muted" : ""}" id="dev-mute-${uid}" onclick="toggleDeviceMasterMute('${uid}', '${devEsc}', ${!!dev.muted})" title="Silenciar / activar">${ic(dev.muted ? "volume-x" : "volume")}</button>
                  <button class="clean-btn mini" onclick="setDefaultAudioDevice('${devEsc}', '${nameEsc}')">Usar</button>
                </div>
                ${devAppsHtml}
              </div>
            `;
          }).join("");
          otherWrap.innerHTML = `<details class="et-other-collapse"${wasOpen ? " open" : ""}><summary>Otras salidas de audio (${others.length})</summary><div class="et-other-list">${cardsHtml}</div></details>`;
        }
      }
    }
  } catch (err) {
    console.error("Error al obtener mezclador de audio:", err);
  }
}

function renderAppCardsHtml(apps, devEsc, prefix) {
  let html = "";
  apps.forEach(app => {
    const icon = app.icon || getAppIcon(app.name);
    const disp = app.display_name || getAppDisplayName(app.name);
    const vol = app.volume ?? 100;
    const isMuted = !!app.muted;
    const cleanName = (app.name || "").replace(/'/g, "\\'");
    const uid = `${prefix}-${app.pid}`;
    const devArg = devEsc ? `'${devEsc}'` : "null";

    html += `
      <div class="app-volume-card" id="avc-card-${uid}">
        <div class="avc-header">
          <div class="avc-title-box">
            <span class="avc-icon">${ic(icon)}</span>
            <span class="avc-name" title="${app.name} (PID: ${app.pid})">${disp}</span>
          </div>
          <button class="et-mute-btn ${isMuted ? 'muted' : ''}" id="avc-mute-${uid}" onclick="toggleAppMute(${app.pid}, '${cleanName}', ${isMuted}, ${devArg}, '${uid}')" title="Silenciar / Activar">
            ${ic(isMuted ? "volume-x" : "volume")}
          </button>
        </div>
        <div class="avc-slider-wrap">
          <input type="range" min="0" max="100" value="${vol}" class="et-slider" id="avc-slider-${uid}" oninput="onAppVolumeChange(${app.pid}, '${cleanName}', this.value, ${devArg}, '${uid}')">
          <span class="et-vol-val" id="avc-vol-text-${uid}">${vol}%</span>
        </div>
      </div>
    `;
  });
  return html;
}

function onMasterVolumeInput(val) {
  markAudioInteraction();
  const num = parseInt(val) || 0;
  const textEl = document.getElementById("master-vol-text");
  if (textEl) textEl.textContent = `${num}%`;

  const muteBtn = document.getElementById("master-mute-btn");
  const masterIcon = document.getElementById("master-vol-icon");
  if (num === 0) {
    if (muteBtn) muteBtn.classList.add("muted");
    if (masterIcon) masterIcon.innerHTML = ic("volume-x");
  } else if (!currentMasterMuted) {
    if (muteBtn) muteBtn.classList.remove("muted");
    if (masterIcon) masterIcon.innerHTML = ic("volume");
  }

  clearTimeout(masterDebounceTimer);
  masterDebounceTimer = setTimeout(async () => {
    try {
      await fetch(`${API_BASE}/api/set_master_volume`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ volume: num, muted: false })
      });
      currentMasterMuted = false;
    } catch (e) {}
  }, 40);
}

async function toggleMasterMute() {
  markAudioInteraction();
  currentMasterMuted = !currentMasterMuted;
  const muteBtn = document.getElementById("master-mute-btn");
  const masterIcon = document.getElementById("master-vol-icon");
  if (muteBtn) {
    muteBtn.classList.toggle("muted", currentMasterMuted);
    muteBtn.innerHTML = ic(currentMasterMuted ? "volume-x" : "volume");
  }
  if (masterIcon) {
    masterIcon.innerHTML = ic(currentMasterMuted ? "volume-x" : "volume");
  }

  try {
    await fetch(`${API_BASE}/api/set_master_volume`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ muted: currentMasterMuted })
    });
  } catch (e) {}
}

let currentMicMuted = false;
let micDebounceTimer = null;

function onMicVolumeInput(val) {
  markAudioInteraction();
  const num = parseInt(val) || 0;
  const textEl = document.getElementById("mic-vol-text");
  if (textEl) textEl.textContent = `${num}%`;

  const muteBtn = document.getElementById("mic-mute-btn");
  const micIcon = document.getElementById("mic-vol-icon");
  if (num === 0) {
    if (muteBtn) muteBtn.classList.add("muted");
    if (micIcon) micIcon.style.color = "var(--accent-red)";
  } else if (!currentMicMuted) {
    if (muteBtn) muteBtn.classList.remove("muted");
    if (micIcon) micIcon.style.color = "";
  }

  clearTimeout(micDebounceTimer);
  micDebounceTimer = setTimeout(async () => {
    try {
      await fetch(`${API_BASE}/api/set_mic_volume`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ volume: num, muted: false })
      });
      currentMicMuted = false;
    } catch (e) {}
  }, 40);
}

async function toggleMicMute() {
  markAudioInteraction();
  currentMicMuted = !currentMicMuted;
  const muteBtn = document.getElementById("mic-mute-btn");
  const micIcon = document.getElementById("mic-vol-icon");
  if (muteBtn) {
    muteBtn.classList.toggle("muted", currentMicMuted);
  }
  if (micIcon) {
    micIcon.style.color = currentMicMuted ? "var(--accent-red)" : "";
  }
  try {
    await fetch(`${API_BASE}/api/set_mic_volume`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ muted: currentMicMuted })
    });
  } catch (e) {}
}

function onDeviceMasterVolumeInput(uid, deviceId, val) {
  markAudioInteraction();
  const num = parseInt(val, 10) || 0;
  const textEl = document.getElementById(`dev-vol-text-${uid}`);
  if (textEl) textEl.textContent = `${num}%`;
  if (appDebounceTimers[`dev-${uid}`]) clearTimeout(appDebounceTimers[`dev-${uid}`]);
  appDebounceTimers[`dev-${uid}`] = setTimeout(async () => {
    try {
      await fetch(`${API_BASE}/api/set_master_volume`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ volume: num, muted: false, device_id: deviceId })
      });
    } catch (_) {}
  }, 40);
}

async function toggleDeviceMasterMute(uid, deviceId, currentMuted) {
  markAudioInteraction();
  const newMuted = !currentMuted;
  const btn = document.getElementById(`dev-mute-${uid}`);
  if (btn) {
    btn.classList.toggle("muted", newMuted);
    btn.innerHTML = ic(newMuted ? "volume-x" : "volume");
    const devEsc = String(deviceId || "").replace(/\\/g, "\\\\").replace(/'/g, "\\'");
    btn.setAttribute("onclick", `toggleDeviceMasterMute('${uid}', '${devEsc}', ${newMuted})`);
  }
  try {
    await fetch(`${API_BASE}/api/set_master_volume`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ muted: newMuted, device_id: deviceId })
    });
  } catch (_) {}
}

function onAppVolumeChange(pid, name, val, deviceId = null, uid = null) {
  markAudioInteraction();
  const num = parseInt(val) || 0;
  const key = uid || `main-${pid}`;
  const textEl = document.getElementById(`avc-vol-text-${key}`);
  if (textEl) textEl.textContent = `${num}%`;

  if (appDebounceTimers[key]) {
    clearTimeout(appDebounceTimers[key]);
  }
  appDebounceTimers[key] = setTimeout(async () => {
    try {
      const payload = { pid: pid, name: name, volume: num, muted: false };
      if (deviceId) payload.device_id = deviceId;
      await fetch(`${API_BASE}/api/set_app_volume`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload)
      });
    } catch (e) {}
  }, 40);
}

async function toggleAppMute(pid, name, currentMuted, deviceId = null, uid = null) {
  markAudioInteraction();
  const newMuted = !currentMuted;
  const key = uid || `main-${pid}`;
  const btn = document.getElementById(`avc-mute-${key}`);
  if (btn) {
    btn.classList.toggle("muted", newMuted);
    btn.innerHTML = ic(newMuted ? "volume-x" : "volume");
    const devArg = deviceId ? `'${String(deviceId).replace(/\\/g, "\\\\").replace(/'/g, "\\'")}'` : "null";
    btn.setAttribute("onclick", `toggleAppMute(${pid}, '${name}', ${newMuted}, ${devArg}, '${key}')`);
  }

  try {
    const payload = { pid: pid, name: name, muted: newMuted };
    if (deviceId) payload.device_id = deviceId;
    await fetch(`${API_BASE}/api/set_app_volume`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });
  } catch (e) {}
}

// 10. hardware intelligence: analizar y aplicar cambios
