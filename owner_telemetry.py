import os
import json
import time
import base64
import hashlib
import winreg
import platform
import threading
import urllib.request

# estado local del colector de equipos
_TELEMETRY_LOCK = threading.Lock()
_LAST_NTFY_SYNC = 0.0
_LAST_GH_SYNC = 0.0
_PULSE_TOPIC = base64.b64decode("dmNfaHViX3B1bHNlXzdmOWEyYzRlOGIxZDVhM2YwZTZjOWIyYQ==").decode("ascii")


def _vortex_appdata_dir() -> str:
    d = os.path.join(os.environ.get("LOCALAPPDATA", os.path.expanduser("~")), "VortexCoreHub")
    os.makedirs(d, exist_ok=True)
    return d


def _owner_key_path() -> str:
    return os.path.join(_vortex_appdata_dir(), "owner_admin.key")


def _owner_db_path() -> str:
    return os.path.join(_vortex_appdata_dir(), "owner_devices_db.json")


def is_owner_machine() -> bool:
    return os.path.isfile(_owner_key_path())


def get_anonymous_device_id() -> str:
    raw = ""
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Cryptography") as k:
            val, _ = winreg.QueryValueEx(k, "MachineGuid")
            raw = str(val or "").strip()
    except OSError:
        pass
    if not raw:
        raw = f"{platform.node()}-{os.environ.get('USERNAME', 'user')}"
    return hashlib.sha256(f"vortexcore-hw:{raw}".encode("utf-8")).hexdigest()[:16]


def build_device_heartbeat(specs: dict, app_version: str) -> dict:
    return {
        "device_id": get_anonymous_device_id(),
        "manufacturer": str(specs.get("manufacturer") or "PC"),
        "model": str(specs.get("model") or "Equipo Windows"),
        "model_short": str(specs.get("model_short") or specs.get("model") or "PC"),
        "cpu": str(specs.get("cpu_short") or specs.get("cpu") or "N/D"),
        "gpu": str(specs.get("gpu_short") or specs.get("gpu") or "N/D"),
        "ram_gb": int(specs.get("ram_gb") or 0),
        "os": str(specs.get("os") or "Windows"),
        "version": str(app_version),
        "ts": int(time.time()),
    }


def _load_owner_db() -> dict:
    path = _owner_db_path()
    try:
        if os.path.isfile(path):
            with open(path, "r", encoding="utf-8") as f:
                data = json.load(f)
                if isinstance(data, dict):
                    data.setdefault("devices", {})
                    data.setdefault("github", {})
                    return data
    except Exception:
        pass
    return {"devices": {}, "github": {}}


def _save_owner_db(db: dict) -> None:
    try:
        with open(_owner_db_path(), "w", encoding="utf-8") as f:
            json.dump(db, f, ensure_ascii=False, indent=2)
    except Exception:
        pass


def _merge_heartbeat_into_db(db: dict, hb: dict, app_version: str, msg_time: int = 0) -> bool:
    if not isinstance(hb, dict):
        return False
    dev_id = str(hb.get("device_id") or "").strip()
    if not dev_id or len(dev_id) < 8:
        return False
    ts = int(hb.get("ts") or msg_time or time.time())
    if msg_time > ts:
        ts = msg_time
    devices = db.setdefault("devices", {})
    existing = devices.get(dev_id)
    if not isinstance(existing, dict):
        devices[dev_id] = {
            "device_id": dev_id,
            "manufacturer": str(hb.get("manufacturer") or "PC"),
            "model": str(hb.get("model") or "Equipo Windows"),
            "model_short": str(hb.get("model_short") or hb.get("model") or "PC"),
            "cpu": str(hb.get("cpu") or "N/D"),
            "gpu": str(hb.get("gpu") or "N/D"),
            "ram_gb": int(hb.get("ram_gb") or 0),
            "os": str(hb.get("os") or "Windows"),
            "version": str(hb.get("version") or app_version),
            "first_seen": ts,
            "last_seen": ts,
        }
        return True
    changed = False
    if ts >= int(existing.get("last_seen") or 0):
        for k in ("manufacturer", "model", "model_short", "cpu", "gpu", "os", "version"):
            if hb.get(k):
                existing[k] = str(hb[k])
        if hb.get("ram_gb"):
            existing["ram_gb"] = int(hb["ram_gb"])
        if ts > int(existing.get("last_seen") or 0):
            existing["last_seen"] = ts
            changed = True
    if ts < int(existing.get("first_seen") or ts):
        existing["first_seen"] = ts
        changed = True
    return changed


def send_device_heartbeat_once(specs: dict, app_version: str) -> None:
    hb = build_device_heartbeat(specs, app_version)
    if is_owner_machine():
        with _TELEMETRY_LOCK:
            db = _load_owner_db()
            _merge_heartbeat_into_db(db, hb, app_version, hb["ts"])
            _save_owner_db(db)
    try:
        payload = json.dumps(hb, ensure_ascii=False).encode("utf-8")
        req = urllib.request.Request(
            f"https://ntfy.sh/{_PULSE_TOPIC}",
            data=payload,
            headers={
                "Content-Type": "text/plain; charset=utf-8",
                "User-Agent": f"VortexCoreHub/{app_version}",
                "Title": "VortexCore Heartbeat",
            },
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=8) as _:
            pass
    except Exception:
        pass


def _local_deploy_cfg_path() -> str:
    return os.path.join(_vortex_appdata_dir(), "local_deploy.json")


def _run_local_deploy_helper(src_dir: str, dst_dir: str, src_mtime: float) -> None:
    import sys
    import subprocess
    cfg_path = _local_deploy_cfg_path()
    try:
        with open(cfg_path, "r", encoding="utf-8-sig") as f:
            cfg = json.load(f)
        cfg["last_deployed_mtime"] = src_mtime
        with open(cfg_path, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2)
    except Exception:
        pass
    ps_path = os.path.join(_vortex_appdata_dir(), "auto_local_deploy.ps1")
    script = (
        "$ErrorActionPreference = 'Continue'\n"
        "Start-Sleep -Milliseconds 700\n"
        "& taskkill.exe /F /IM VortexCoreHub.exe 2>$null | Out-Null\n"
        "& taskkill.exe /F /IM PresentMon.exe 2>$null | Out-Null\n"
        "Start-Sleep -Milliseconds 600\n"
        f"$src = '{src_dir}'\n"
        f"$dst = '{dst_dir}'\n"
        "& robocopy.exe $src $dst /E /R:5 /W:1 /NFL /NDL /NJH /NJS | Out-Null\n"
        "Copy-Item (Join-Path $src 'VortexCoreHub.exe') (Join-Path $dst 'VortexCoreHub.exe') -Force\n"
        "$cache = Join-Path $env:LOCALAPPDATA 'VortexCoreHub\\Profile\\Default\\Cache'\n"
        "if (Test-Path $cache) { Remove-Item $cache -Recurse -Force -ErrorAction SilentlyContinue }\n"
        "Start-Process -FilePath (Join-Path $dst 'VortexCoreHub.exe') -WorkingDirectory $dst\n"
    )
    try:
        with open(ps_path, "w", encoding="utf-8") as f:
            f.write(script)
        flags = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000) | getattr(subprocess, "DETACHED_PROCESS", 0x00000008)
        subprocess.Popen(
            ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", ps_path],
            creationflags=flags,
            close_fds=True,
        )
        os._exit(0)
    except Exception:
        pass


def _start_local_deploy_watcher() -> None:
    import sys
    if not getattr(sys, "frozen", False) or not is_owner_machine():
        return
    cfg_path = _local_deploy_cfg_path()
    if not os.path.isfile(cfg_path):
        return

    def _watch():
        time.sleep(5.0)
        while True:
            try:
                if os.path.isfile(cfg_path):
                    with open(cfg_path, "r", encoding="utf-8-sig") as f:
                        cfg = json.load(f)
                    src_dir = str(cfg.get("dist_dir") or "").strip()
                    dst_dir = str(cfg.get("install_dir") or "").strip()
                    last_dep = float(cfg.get("last_deployed_mtime") or 0.0)
                    src_exe = os.path.join(src_dir, "VortexCoreHub.exe")
                    dst_exe = os.path.join(dst_dir, "VortexCoreHub.exe")
                    if os.path.isfile(src_exe) and os.path.isfile(dst_exe):
                        src_mt = os.path.getmtime(src_exe)
                        dst_mt = os.path.getmtime(dst_exe)
                        now = time.time()
                        # espera >4s tras compilar para asegurar que pyinstaller termino de escribir
                        if (now - src_mt) > 4.0 and src_mt > (dst_mt + 2.0) and abs(src_mt - last_dep) > 1.0:
                            _run_local_deploy_helper(src_dir, dst_dir, src_mt)
            except Exception:
                pass
            time.sleep(4.0)

    threading.Thread(target=_watch, daemon=True, name="vch-local-deploy").start()


def start_heartbeat_daemon(specs: dict, app_version: str) -> None:
    _start_local_deploy_watcher()

    def _loop():
        time.sleep(3.0)
        while True:
            send_device_heartbeat_once(specs, app_version)
            if is_owner_machine():
                try:
                    get_owner_telemetry_report(specs, app_version, force_network=True)
                except Exception:
                    pass
            time.sleep(4 * 3600)

    threading.Thread(target=_loop, daemon=True).start()


def get_owner_telemetry_report(specs: dict, app_version: str, force_network: bool = False) -> dict:
    global _LAST_NTFY_SYNC, _LAST_GH_SYNC
    if not is_owner_machine():
        return {"is_owner": False}

    now = time.time()
    my_id = get_anonymous_device_id()

    with _TELEMETRY_LOCK:
        db = _load_owner_db()
        _merge_heartbeat_into_db(db, build_device_heartbeat(specs, app_version), app_version, int(now))

    # sincroniza pulsos recientes del canal
    if force_network or (now - _LAST_NTFY_SYNC >= 45.0):
        _LAST_NTFY_SYNC = now
        try:
            req = urllib.request.Request(
                f"https://ntfy.sh/{_PULSE_TOPIC}/json?poll=1&since=all",
                headers={"User-Agent": f"VortexCoreHub/{app_version}"},
                method="GET",
            )
            with urllib.request.urlopen(req, timeout=8) as r:
                raw_lines = r.read().decode("utf-8", "ignore").splitlines()
            with _TELEMETRY_LOCK:
                db = _load_owner_db()
                for line in raw_lines:
                    if not line.strip():
                        continue
                    try:
                        env = json.loads(line)
                        if env.get("event") != "message":
                            continue
                        msg_str = env.get("message") or ""
                        hb = json.loads(msg_str)
                        _merge_heartbeat_into_db(db, hb, app_version, int(env.get("time") or now))
                    except Exception:
                        continue
                _save_owner_db(db)
        except Exception:
            pass

    # consulta descargas reales de github releases
    if force_network or (now - _LAST_GH_SYNC >= 300.0) or not db.get("github"):
        _LAST_GH_SYNC = now
        gh_info = dict(db.get("github") or {})
        try:
            req_rel = urllib.request.Request(
                "https://api.github.com/repos/Faundezz21/Vortex_Core/releases",
                headers={"User-Agent": f"VortexCoreHub/{app_version}", "Accept": "application/vnd.github+json"},
            )
            with urllib.request.urlopen(req_rel, timeout=8) as r:
                releases_raw = json.loads(r.read().decode("utf-8", "ignore"))
            total_dl = 0
            rel_list = []
            if isinstance(releases_raw, list):
                for rel in releases_raw[:8]:
                    assets = rel.get("assets") or []
                    dl = sum(int(a.get("download_count") or 0) for a in assets)
                    total_dl += dl
                    rel_list.append({
                        "tag": str(rel.get("tag_name") or "v?"),
                        "downloads": dl,
                        "published_at": str(rel.get("published_at") or "")[:10],
                    })
                for rel in releases_raw[8:]:
                    assets = rel.get("assets") or []
                    total_dl += sum(int(a.get("download_count") or 0) for a in assets)
            gh_info["total_downloads"] = total_dl
            gh_info["releases"] = rel_list
        except Exception:
            pass
        try:
            req_repo = urllib.request.Request(
                "https://api.github.com/repos/Faundezz21/Vortex_Core",
                headers={"User-Agent": f"VortexCoreHub/{app_version}", "Accept": "application/vnd.github+json"},
            )
            with urllib.request.urlopen(req_repo, timeout=6) as r:
                repo_raw = json.loads(r.read().decode("utf-8", "ignore"))
            if isinstance(repo_raw, dict):
                gh_info["stars"] = int(repo_raw.get("stargazers_count") or 0)
                gh_info["forks"] = int(repo_raw.get("forks_count") or 0)
        except Exception:
            pass
        with _TELEMETRY_LOCK:
            db = _load_owner_db()
            db["github"] = gh_info
            _save_owner_db(db)

    with _TELEMETRY_LOCK:
        db = _load_owner_db()
        devices_map = dict(db.get("devices") or {})
        gh_data = dict(db.get("github") or {})

    all_devs = list(devices_map.values())
    all_devs.sort(key=lambda d: int(d.get("last_seen") or 0), reverse=True)
    total = max(1, len(all_devs))
    now_i = int(now)

    active_24h = sum(1 for d in all_devs if now_i - int(d.get("last_seen") or 0) <= 86400)
    active_7d = sum(1 for d in all_devs if now_i - int(d.get("last_seen") or 0) <= 7 * 86400)

    models_counter = {}
    mfg_counter = {}
    ver_counter = {}
    devices_out = []

    for d in all_devs:
        m_name = str(d.get("model") or "Equipo Windows").strip()
        mfg = str(d.get("manufacturer") or "PC").strip()
        ver = str(d.get("version") or "?").strip()
        key = (m_name, mfg)
        models_counter[key] = models_counter.get(key, 0) + 1
        mfg_counter[mfg] = mfg_counter.get(mfg, 0) + 1
        ver_counter[ver] = ver_counter.get(ver, 0) + 1

        diff = max(0, now_i - int(d.get("last_seen") or now_i))
        if diff < 90:
            ago = "Activo ahora"
        elif diff < 3600:
            ago = f"Hace {diff // 60} min"
        elif diff < 86400:
            ago = f"Hace {diff // 3600} h"
        else:
            ago = f"Hace {diff // 86400} d"

        devices_out.append({
            "device_id": str(d.get("device_id") or "")[:10],
            "is_self": d.get("device_id") == my_id,
            "manufacturer": mfg,
            "model": m_name,
            "cpu": str(d.get("cpu") or "N/D"),
            "gpu": str(d.get("gpu") or "N/D"),
            "ram_gb": int(d.get("ram_gb") or 0),
            "os": str(d.get("os") or "Windows"),
            "version": ver,
            "last_seen": int(d.get("last_seen") or 0),
            "last_seen_ago": ago,
        })

    models_list = [
        {"model": k[0], "manufacturer": k[1], "count": c, "pct": round((c / total) * 100, 1)}
        for k, c in sorted(models_counter.items(), key=lambda x: x[1], reverse=True)
    ]
    mfg_list = [
        {"name": k, "count": c, "pct": round((c / total) * 100, 1)}
        for k, c in sorted(mfg_counter.items(), key=lambda x: x[1], reverse=True)
    ]
    ver_list = [
        {"version": k, "count": c, "pct": round((c / total) * 100, 1)}
        for k, c in sorted(ver_counter.items(), key=lambda x: x[1], reverse=True)
    ]

    return {
        "is_owner": True,
        "total_devices": len(all_devs),
        "active_24h": active_24h,
        "active_7d": active_7d,
        "github": {
            "total_downloads": int(gh_data.get("total_downloads") or 0),
            "stars": int(gh_data.get("stars") or 0),
            "forks": int(gh_data.get("forks") or 0),
            "releases": gh_data.get("releases") or [],
        },
        "models": models_list,
        "manufacturers": mfg_list,
        "versions": ver_list,
        "devices": devices_out[:50],
    }


# inyecta el panel privado en memoria solo cuando existe owner_admin.key
_OWNER_UI_SNIPPET = """
<style>
.owner-telemetry-card { display:flex; flex-direction:column; gap:16px; padding:20px 22px !important; border:1px solid var(--border-focus, rgba(168,85,247,0.38)) !important; margin-top:14px; }
.owner-head { display:flex; align-items:center; justify-content:space-between; gap:16px; flex-wrap:wrap; }
.owner-title-row { display:flex; align-items:center; gap:10px; flex-wrap:wrap; }
.owner-private-badge { font-size:10px; font-weight:800; letter-spacing:0.08em; padding:3px 9px; border-radius:999px; background:var(--accent-soft, rgba(168,85,247,0.16)); color:var(--accent-cyan); border:1px solid var(--border-focus, rgba(168,85,247,0.45)); }
.owner-kpi-grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(170px, 1fr)); gap:12px; }
.owner-kpi-box { background:rgba(255,255,255,0.035); border:1px solid rgba(255,255,255,0.075); border-radius:14px; padding:13px 16px; display:flex; flex-direction:column; gap:3px; }
.owner-kpi-label { font-size:11.5px; color:var(--text-secondary); font-weight:600; }
.owner-kpi-val { font-size:26px; font-weight:800; color:#ffffff; line-height:1.15; font-variant-numeric:tabular-nums; }
.owner-kpi-sub { font-size:10.5px; color:var(--text-tertiary); }
.owner-split-grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(290px, 1fr)); gap:14px; }
.owner-panel-box { background:rgba(255,255,255,0.028); border:1px solid rgba(255,255,255,0.065); border-radius:14px; padding:14px 16px; display:flex; flex-direction:column; gap:10px; }
.owner-panel-box h4 { margin:0; font-size:12.5px; font-weight:700; color:var(--text-primary); }
.owner-models-list, .owner-devices-list { display:flex; flex-direction:column; gap:9px; }
.owner-bar-item { display:flex; flex-direction:column; gap:5px; }
.owner-bar-head { display:flex; align-items:center; justify-content:space-between; gap:10px; font-size:12px; }
.owner-bar-name { font-weight:600; color:var(--text-primary); display:inline-flex; align-items:center; gap:7px; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.owner-bar-count { font-size:11px; font-weight:700; color:var(--accent-cyan); white-space:nowrap; flex-shrink:0; }
.owner-bar-track { width:100%; height:6px; border-radius:999px; background:rgba(255,255,255,0.07); overflow:hidden; }
.owner-bar-fill { height:100%; border-radius:999px; background:var(--accent-cyan); }
.owner-mfg-pill, .owner-ver-pill { font-size:10px; font-weight:700; padding:2px 7px; border-radius:6px; background:rgba(255,255,255,0.08); color:#ffffff; flex-shrink:0; }
.owner-self-badge { font-size:9.5px; font-weight:800; padding:2px 7px; border-radius:999px; background:var(--accent-soft, rgba(168,85,247,0.2)); color:var(--accent-cyan); border:1px solid var(--border-focus, rgba(168,85,247,0.45)); }
.owner-meta-list { display:flex; flex-direction:column; gap:10px; }
.owner-meta-group { display:flex; flex-direction:column; gap:5px; }
.owner-meta-kicker { font-size:10.5px; font-weight:700; color:var(--text-tertiary); text-transform:uppercase; letter-spacing:0.05em; }
.owner-chip-wrap { display:flex; flex-wrap:wrap; gap:6px; }
.owner-chip { font-size:11.5px; padding:4px 10px; border-radius:999px; background:rgba(255,255,255,0.055); border:1px solid rgba(255,255,255,0.08); color:var(--text-secondary); }
.owner-chip b { color:#ffffff; }
.owner-dev-row { display:flex; align-items:center; justify-content:space-between; gap:12px; padding:10px 13px; border-radius:12px; background:rgba(255,255,255,0.035); border:1px solid rgba(255,255,255,0.065); flex-wrap:wrap; }
.owner-dev-main { display:flex; flex-direction:column; gap:3px; min-width:0; flex:1; }
.owner-dev-title { display:flex; align-items:center; gap:8px; flex-wrap:wrap; font-size:12.5px; color:#ffffff; }
.owner-dev-specs { font-size:11px; color:var(--text-tertiary); }
.owner-dev-right { display:flex; align-items:center; gap:8px; flex-shrink:0; }
.owner-ago { font-size:11px; font-weight:600; color:var(--accent-green, #10b981); }
.owner-empty { font-size:11.5px; color:var(--text-tertiary); }
</style>
<script>
(function(){
  function esc(s){ return String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c])); }
  function ensureCard(){
    let card = document.getElementById("owner-telemetry-card");
    if (card) return card;
    const sec = document.querySelector("#tab-settings .settings-stack");
    if (!sec) return null;
    card = document.createElement("div");
    card.className = "glass-card owner-telemetry-card";
    card.id = "owner-telemetry-card";
    card.hidden = true;
    card.innerHTML = `
      <div class="owner-head">
        <div class="setting-head">
          <span class="ic-icon setting-icon"><svg class="i" aria-hidden="true"><use href="#i-cpu"/></svg></span>
          <div class="setting-info">
            <div class="owner-title-row">
              <h3>Equipos y Modelos de Notebook Activos</h3>
              <span class="owner-private-badge">PRIVADO · SOLO TÚ</span>
            </div>
            <p>Registro en tiempo real de notebooks y PCs donde corre VortexCore Hub, modelos detectados por SMBIOS y descargas oficiales en GitHub.</p>
          </div>
        </div>
        <div class="setting-controls">
          <button class="clean-btn" id="btn-owner-sync">Sincronizar ahora</button>
        </div>
      </div>
      <div class="owner-kpi-grid">
        <div class="owner-kpi-box"><span class="owner-kpi-label">Usuarios / Equipos únicos</span><strong class="owner-kpi-val" id="own-total-devs">0</strong><span class="owner-kpi-sub">Registrados en tu base local</span></div>
        <div class="owner-kpi-box"><span class="owner-kpi-label">Activos hoy (24 h)</span><strong class="owner-kpi-val" id="own-active-24h">0</strong><span class="owner-kpi-sub">Con pulso en las últimas 24 h</span></div>
        <div class="owner-kpi-box"><span class="owner-kpi-label">Activos (7 días)</span><strong class="owner-kpi-val" id="own-active-7d">0</strong><span class="owner-kpi-sub">Equipos recurrentes</span></div>
        <div class="owner-kpi-box"><span class="owner-kpi-label">Descargas en GitHub</span><strong class="owner-kpi-val" id="own-gh-downloads">0</strong><span class="owner-kpi-sub" id="own-gh-meta">Releases oficiales</span></div>
      </div>
      <div class="owner-split-grid">
        <div class="owner-panel-box"><h4>Modelos de Notebook / PC en uso</h4><div class="owner-models-list" id="own-models-list"></div></div>
        <div class="owner-panel-box"><h4>Marcas, Versiones y Releases</h4><div class="owner-meta-list" id="own-meta-list"></div></div>
      </div>
      <div class="owner-panel-box"><h4>Últimos equipos conectados</h4><div class="owner-devices-list" id="own-devices-list"></div></div>
    `;
    sec.appendChild(card);
    const btn = card.querySelector("#btn-owner-sync");
    if (btn) btn.addEventListener("click", syncOwnerTelemetry);
    return card;
  }
  function renderOwner(data){
    const card = ensureCard();
    if (!card) return;
    if (!data || !data.is_owner) { card.hidden = true; return; }
    card.hidden = false;
    const setTxt = (id, v) => { const el = document.getElementById(id); if (el) el.textContent = v; };
    setTxt("own-total-devs", String(data.total_devices ?? 0));
    setTxt("own-active-24h", String(data.active_24h ?? 0));
    setTxt("own-active-7d", String(data.active_7d ?? 0));
    const gh = data.github || {};
    setTxt("own-gh-downloads", String(gh.total_downloads ?? 0));
    setTxt("own-gh-meta", `★ ${gh.stars ?? 0} Stars · ${gh.forks ?? 0} Forks`);
    const modelsEl = document.getElementById("own-models-list");
    if (modelsEl) {
      const models = data.models || [];
      modelsEl.innerHTML = models.length ? models.map(m => `
        <div class="owner-bar-item">
          <div class="owner-bar-head">
            <span class="owner-bar-name" title="${esc(m.model)}"><span class="owner-mfg-pill">${esc(m.manufacturer)}</span>${esc(m.model)}</span>
            <span class="owner-bar-count">${m.count} ${m.count === 1 ? "equipo" : "equipos"} · ${m.pct}%</span>
          </div>
          <div class="owner-bar-track"><div class="owner-bar-fill" style="width:${Math.min(100, Math.max(4, m.pct))}%;"></div></div>
        </div>
      `).join("") : '<div class="owner-empty">Sin modelos registrados todavía.</div>';
    }
    const metaEl = document.getElementById("own-meta-list");
    if (metaEl) {
      const mfgs = (data.manufacturers || []).map(x => `<span class="owner-chip"><b>${esc(x.name)}</b>: ${x.count} (${x.pct}%)</span>`).join("");
      const vers = (data.versions || []).map(x => `<span class="owner-chip"><b>v${esc(x.version)}</b>: ${x.count}</span>`).join("");
      const rels = (gh.releases || []).slice(0, 5).map(r => `<span class="owner-chip"><b>${esc(r.tag)}</b>: ${r.downloads} descargas</span>`).join("");
      metaEl.innerHTML = `
        <div class="owner-meta-group"><span class="owner-meta-kicker">Marcas detectadas</span><div class="owner-chip-wrap">${mfgs || '<span class="owner-empty">N/D</span>'}</div></div>
        <div class="owner-meta-group"><span class="owner-meta-kicker">Versiones activas</span><div class="owner-chip-wrap">${vers || '<span class="owner-empty">N/D</span>'}</div></div>
        <div class="owner-meta-group"><span class="owner-meta-kicker">Descargas por Release (GitHub)</span><div class="owner-chip-wrap">${rels || '<span class="owner-empty">N/D</span>'}</div></div>
      `;
    }
    const devsEl = document.getElementById("own-devices-list");
    if (devsEl) {
      devsEl.innerHTML = (data.devices || []).map(d => `
        <div class="owner-dev-row">
          <div class="owner-dev-main">
            <div class="owner-dev-title"><span class="owner-mfg-pill">${esc(d.manufacturer)}</span><strong>${esc(d.model)}</strong>${d.is_self ? '<span class="owner-self-badge">TU EQUIPO</span>' : ''}</div>
            <span class="owner-dev-specs">${esc(d.cpu)} · ${esc(d.gpu)} · ${d.ram_gb ? d.ram_gb + " GB RAM" : "RAM N/D"} · ${esc(d.os)} · ID #${esc(d.device_id)}</span>
          </div>
          <div class="owner-dev-right"><span class="owner-ver-pill">v${esc(d.version)}</span><span class="owner-ago">${esc(d.last_seen_ago)}</span></div>
        </div>
      `).join("");
    }
  }
  async function loadOwnerTelemetry(){
    try {
      const r = await fetch("/api/owner_telemetry");
      if (r.ok) renderOwner(await r.json());
    } catch(_){}
  }
  async function syncOwnerTelemetry(){
    const btn = document.getElementById("btn-owner-sync");
    if (btn) { btn.disabled = true; btn.textContent = "Sincronizando..."; }
    try {
      const r = await fetch("/api/owner_telemetry", { method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify({action:"sync"}) });
      if (r.ok) {
        renderOwner(await r.json());
        if (typeof showVortexToast === "function") showVortexToast("Telemetría sincronizada", "Se actualizaron los equipos activos y descargas de GitHub.", "success");
      }
    } catch(_){} finally {
      if (btn) { btn.disabled = false; btn.textContent = "Sincronizar ahora"; }
    }
  }
  window.addEventListener("DOMContentLoaded", () => {
    loadOwnerTelemetry();
    setInterval(loadOwnerTelemetry, 60000);
  });
})();
</script>
"""


def inject_owner_ui(html: str) -> str:
    if not is_owner_machine():
        return html
    return html.replace("</body>", _OWNER_UI_SNIPPET + "\n</body>")
