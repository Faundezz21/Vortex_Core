# pruebas del parser de presentmon y de las filas del overlay en juego
import os
import sys
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)

import fps_monitor  # noqa: E402
import game_overlay  # noqa: E402

# encabezado real de presentmon 2.6 con --v1_metrics
HEADER = ("Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,"
          "TimeInSeconds,msInPresentAPI,msBetweenPresents,AllowsTearing")


class PresentMonParsingTests(unittest.TestCase):
    def test_header_and_row(self):
        h = fps_monitor.parse_header(HEADER)
        self.assertIsNotNone(h)
        row = fps_monitor.parse_row("game.exe,4242,0x1,DXGI,0,0,0,12.5,0.1,6.94,1", h)
        self.assertEqual(row, (4242, "game.exe", 12.5, 6.94))

    def test_utf16_stream(self):
        import io
        data = (HEADER + "\r\ngame.exe,1,0x1,DXGI,0,0,0,1.0,0.1,8.0,1\r\n").encode("utf-16")
        lines = list(fps_monitor._text_stream(io.BytesIO(data)))
        h = fps_monitor.parse_header(lines[0])
        self.assertEqual(fps_monitor.parse_row(lines[1], h), (1, "game.exe", 1.0, 8.0))

    def test_header_old_casing(self):
        h = fps_monitor.parse_header("Application,ProcessID,TimeInSeconds,MsBetweenPresents")
        self.assertEqual(h["ms"], 3)

    def test_header_without_metrics(self):
        self.assertIsNone(fps_monitor.parse_header("Application,ProcessID,FrameTime"))

    def test_bad_rows(self):
        h = fps_monitor.parse_header(HEADER)
        self.assertIsNone(fps_monitor.parse_row("game.exe,abc,0x1", h))
        self.assertIsNone(fps_monitor.parse_row("game.exe,1,0x1,DXGI,0,0,1,x,1.0,0,0.1", h))
        self.assertIsNone(fps_monitor.parse_row("game.exe,1,0x1,DXGI,0,0,1,x,1.0,5000,0.1", h))

    def test_stats(self):
        frames = [(i / 144, 1000 / 144) for i in range(144)]
        st = fps_monitor.compute_stats(frames)
        self.assertEqual(st["fps"], 144)
        self.assertEqual(st["frametime_ms"], 6.9)
        self.assertIsNone(fps_monitor.compute_stats([]))

    def test_low1_uses_worst_frames(self):
        frames = [(0, 10.0)] * 99 + [(0, 50.0)]
        st = fps_monitor.compute_stats(frames)
        self.assertEqual(st["low1_fps"], 20)

    def test_pick_pid_same_exe(self):
        apps = {10: "brave.exe", 20: "brave.exe", 30: "game.exe"}
        seen = {10: 99.0, 20: 99.5, 30: 99.9}
        self.assertEqual(fps_monitor.pick_pid(5, "Brave.exe", apps, seen, 100.0), 20)
        self.assertEqual(fps_monitor.pick_pid(30, "game.exe", apps, seen, 100.0), 30)
        self.assertEqual(fps_monitor.pick_pid(5, "otro.exe", apps, seen, 100.0), 5)

    def test_is_game(self):
        self.assertTrue(fps_monitor.is_game({"fps": 144, "app": "RocketLeague.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 120, "app": "Brave.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 60, "app": "claude.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 60, "app": "Antigravity.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 60, "app": "OpenCode.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 60, "app": "Claude Desktop.exe"}))
        self.assertFalse(fps_monitor.is_game({"fps": 8, "app": "juego.exe"}))
        self.assertFalse(fps_monitor.is_game(None))

    def test_find_presentmon_missing(self):
        self.assertIsNone(fps_monitor.find_presentmon(os.path.join(ROOT, "no-existe")))


class OverlayRowsTests(unittest.TestCase):
    TEL = {"cpu_usage": 45, "cpu_temp": 82, "cpu_freq": "4.20", "gpu_usage": 97, "gpu_temp": 70,
           "gpu_power": "95.4", "gpu_freq_mhz": 2550, "ram_used": "12.1", "ram_total": "15.7",
           "ram_pct": 77, "fan1_rpm": 4100, "fan2_rpm": None}

    def test_model_full(self):
        fps = {"fps": 144, "frametime_ms": 6.9, "low1_fps": 101, "app": "Cyberpunk2077.exe"}
        net = {"available": True, "game": {"ping_ms": 34, "jitter_ms": 2.4, "loss_pct": 0, "responds": True}}
        tel = dict(self.TEL, cpu_power_w=45.2, gpu_hotspot=81, gpu_vram_used_mb=5325, gpu_vram_total_mb=8188,
                   battery_pct=72, on_battery=True)
        m = game_overlay.build_model(tel, fps, game_overlay.ITEMS, history=[140, 144], net=net, clock="21:45")
        self.assertEqual(m["fps"]["value"], 144)
        self.assertEqual(m["fps"]["frametime"], "6.9 ms")
        self.assertEqual(m["fps"]["low"], "1% low 101")
        self.assertEqual(m["fps"]["app"], "Cyberpunk2077")
        self.assertEqual(m["fps"]["history"], [140, 144])
        # orden fijo de tarjetas en 3 filas parejas de 2 columnas
        self.assertEqual([t["label"] for t in m["tiles"]], ["CPU", "GPU", "VRAM", "RAM", "VENTILADORES", "SISTEMA"])
        self.assertEqual([t["span"] for t in m["tiles"]], [1, 1, 1, 1, 1, 1])
        tiles = {t["label"]: t for t in m["tiles"]}
        cpu = tiles["CPU"]
        # la cpu de portatil recien se marca en amarillo desde 85 grados
        self.assertEqual((cpu["main"], cpu["main_color"], cpu["ring_text"], cpu["sub"]),
                         ("82°C", game_overlay.C_OK, "45%", "45 W · 4.2 GHz"))
        self.assertAlmostEqual(cpu["ring"], 0.45)
        gpu = tiles["GPU"]
        self.assertEqual((gpu["main_color"], gpu["sub"]), (game_overlay.C_OK, "95 W · hotspot 81°"))
        self.assertEqual((tiles["VRAM"]["main"], tiles["VRAM"]["ring_text"], tiles["VRAM"]["short"]), ("5.2 GB", "65%", "5.2/8G"))
        self.assertEqual((tiles["RAM"]["main"], tiles["RAM"]["sub"], tiles["RAM"]["ring_text"]), ("12.1 GB", "de 16 GB", "77%"))
        self.assertEqual(tiles["VENTILADORES"]["fans"], [("CPU", 4100)])
        self.assertEqual((tiles["SISTEMA"]["main"], tiles["SISTEMA"]["badge"][0], tiles["SISTEMA"]["foot"]),
                         ("21:45", "72%", "jugando con batería"))

    def test_temp_limits_per_device(self):
        m = game_overlay.build_model({"cpu_temp": 96, "gpu_temp": 80}, None, ["cpu", "gpu"])
        cpu, gpu = m["tiles"]
        self.assertEqual((cpu["main_color"], cpu["hot"]), (game_overlay.C_HOT, True))
        self.assertEqual((gpu["main_color"], gpu["hot"]), (game_overlay.C_WARN, False))

    def test_old_config_gets_new_items(self):
        cfg = game_overlay.migrate_items(game_overlay.sanitize_config({"items": ["fps", "cpu"]}), 1)
        self.assertEqual(cfg["items"], ["fps", "cpu", "vram", "bat", "sys"])
        self.assertEqual(cfg["items_version"], game_overlay.ITEMS_VERSION)
        # si el usuario quita un dato nuevo despues de migrar no vuelve a aparecer
        cfg2 = game_overlay.migrate_items(game_overlay.sanitize_config({"items": ["fps"]}), game_overlay.ITEMS_VERSION)
        self.assertEqual(cfg2["items"], ["fps"])

    def test_peripheral_batteries_in_overlay(self):
        tel = {
            "battery_devices": [
                {"name": "Batería HP", "type": "battery", "percent": 80},
                {"name": "Batería HP (OMEN)", "type": "laptop", "percent": 96},
                {"name": "DualSense Wireless Controller", "type": "gamepad", "percent": 35},
                {"name": "Razer Barracuda X 2.4", "type": "headphone", "percent": 73},
            ]
        }
        m = game_overlay.build_model(tel, None, ["bat"])
        self.assertEqual(len(m["tiles"]), 1)
        self.assertEqual(m["tiles"][0]["main"], "PS5 35%")
        self.assertEqual(m["tiles"][0]["compact"], "PS5 35% · AURIC 73%")
        segs = ["".join(r[0] for r in s) for s in game_overlay.compact_segments(m)]
        self.assertEqual(segs, ["PERIF PS5 35% · AURIC 73%"])
        isegs = ["".join(r[0] for r in s) for s in game_overlay.integrated_segments(m)]
        self.assertEqual(isegs, ["PERIF PS5 35% · AURIC 73%"])

    def test_fans_named_cpu_and_gpu(self):
        m = game_overlay.build_model({"fan1_rpm": 5400, "fan2_rpm": 5200}, None, ["fan"])
        self.assertEqual(m["tiles"][0]["fans"], [("CPU", 5400), ("GPU", 5200)])

    def test_model_missing_data(self):
        m = game_overlay.build_model({}, None, ["fps", "cpu", "fan"], fps_note="requiere admin")
        self.assertIsNone(m["fps"]["value"])
        self.assertEqual(m["fps"]["note"], "requiere admin")
        self.assertEqual(len(m["tiles"]), 1)
        t = m["tiles"][0]
        self.assertEqual((t["main"], t["ring"], t["ring_text"], t["span"]), ("--", None, "--", 2))
        self.assertEqual(game_overlay.build_model({}, None, ["fps"])["fps"]["note"], "sin juego activo")

    def test_model_height(self):
        m = game_overlay.build_model(self.TEL, None, game_overlay.ITEMS)
        # fps + 3 filas de tarjetas (cpu/gpu, ram, ventiladores)
        self.assertEqual(game_overlay.model_height(m, 1.0), 24 + 82 + 10 + 58 * 3 + 6 * 2)
        only_fps = game_overlay.build_model({}, None, ["fps"])
        self.assertEqual(game_overlay.model_height(only_fps, 1.0), 24 + 82)

    def test_compact_segments(self):
        fps = {"fps": 144, "frametime_ms": 6.9, "low1_fps": 101, "app": "x.exe"}
        tel = dict(self.TEL, fan2_rpm=5200, cpu_temp=96, cpu_power_w=45, gpu_vram_used_mb=5325, gpu_vram_total_mb=8188,
                   battery_pct=15, on_battery=True)
        model = game_overlay.build_model(tel, fps, game_overlay.ITEMS, clock="21:45")
        segs = game_overlay.compact_segments(model)
        text = ["".join(r[0] for r in seg) for seg in segs]
        self.assertEqual(text, ["144 FPS  6.9ms", "CPU96°  45%  45W", "GPU70°  97%  95W", "VRAM 5.2/8G", "RAM 77%",
                                "FAN 4.1k · 5.2k", "BAT 15%   21:45"])
        # la temperatura va en pastilla y con el color de su limite termico
        self.assertEqual(segs[1][1][3:], (game_overlay.C_HOT, True))
        self.assertEqual(segs[6][1][3], game_overlay.C_HOT)

    def test_integrated_only_colors_alerts(self):
        fps = {"fps": 144, "frametime_ms": 6.9, "low1_fps": 101, "app": "x.exe"}
        tel = dict(self.TEL, cpu_temp=96, gpu_temp=60)
        segs = game_overlay.integrated_segments(game_overlay.build_model(tel, fps, ["fps", "cpu", "gpu"]))
        text = ["".join(r[0] for r in seg) for seg in segs]
        self.assertEqual(text, ["144 FPS", "CPU 96° 45%", "GPU 60° 97%"])
        # fps buenos y gpu normal: blanco; solo la cpu caliente va en rojo
        self.assertEqual(segs[0][0][3], game_overlay.C_TEXT)
        self.assertEqual(segs[1][1][3], game_overlay.C_HOT)
        self.assertEqual(segs[2][1][3], game_overlay.C_TEXT)

    def test_hotkey_validation_and_label(self):
        go = game_overlay
        self.assertEqual(go.hotkey_label(go.HOTKEY_DEFAULT), "Ctrl+Shift+F10")
        self.assertEqual(go.hotkey_label({"mods": go.HK_ALT, "vk": 0x48}), "Alt+H")
        self.assertEqual(go.hotkey_label({"mods": 0, "vk": 0x77}), "F8")
        self.assertEqual(go.sanitize_hotkey({"mods": go.HK_CTRL | go.HK_ALT, "vk": 0x4F}), {"mods": 3, "vk": 0x4F})
        self.assertEqual(go.sanitize_hotkey({"mods": 0, "vk": 0x77}), {"mods": 0, "vk": 0x77})
        # una letra sola o una tecla modificadora no sirven, y f12 la reserva windows
        self.assertIsNone(go.sanitize_hotkey({"mods": 0, "vk": 0x48}))
        self.assertIsNone(go.sanitize_hotkey({"mods": go.HK_CTRL, "vk": 0x11}))
        self.assertIsNone(go.sanitize_hotkey({"mods": go.HK_CTRL, "vk": 0x7B}))
        self.assertIsNone(go.sanitize_hotkey("ctrl+h"))
        cfg = go.sanitize_config({"hotkey": {"mods": 1, "vk": 0x48}})
        self.assertEqual(cfg["hotkey"], {"mods": 1, "vk": 0x48})
        self.assertNotIn("hotkey", go.sanitize_config({"hotkey": {"mods": 0, "vk": 0x48}}))

    def test_overlay_positions(self):
        rect = (0, 0, 1920, 1080)
        pos = lambda c: game_overlay.overlay_position(c, rect, 400, 24, 16)
        self.assertEqual(pos("tl"), (16, 16))
        self.assertEqual(pos("tc"), (760, 16))
        self.assertEqual(pos("tr"), (1504, 16))
        self.assertEqual(pos("bc"), (760, 1040))
        self.assertEqual(pos("br"), (1504, 1040))
        self.assertEqual(game_overlay.sanitize_config({"corner": "bc"})["corner"], "bc")

    def test_only_games_hides_when_fps_unavailable_or_errored(self):
        ov = game_overlay.GameOverlay.__new__(game_overlay.GameOverlay)
        ov.config = dict(game_overlay.DEFAULT_CONFIG, enabled=True, only_games=True)
        ov._game_seen = 0.0
        ov.fps = None
        self.assertFalse(ov._visible_wanted(None))
        ov.fps = type("FpsStub", (), {"available": True, "error": "sin admin"})()
        self.assertFalse(ov._visible_wanted(None))
        ov.config["only_games"] = False
        self.assertTrue(ov._visible_wanted(None))

    def test_theme_for_game(self):
        self.assertEqual(game_overlay.theme_for_app("TslGame.exe"), "tactico")
        self.assertEqual(game_overlay.theme_for_app("RocketLeague.exe"), "arena")
        self.assertEqual(game_overlay.theme_for_app("cs2.exe"), "ops")
        self.assertEqual(game_overlay.theme_for_app("javaw.exe"), "pixel")
        self.assertEqual(game_overlay.theme_for_app("RocketLeague"), "arena")
        self.assertEqual(game_overlay.theme_for_app("juego_raro.exe"), "vortex")
        self.assertEqual(game_overlay.theme_for_app(None), "vortex")

    def test_apply_theme_maps_colors_and_fonts(self):
        try:
            game_overlay.apply_theme("pixel")
            # el fondo y las etiquetas cambian; los colores de estado (temperaturas) se mantienen
            self.assertEqual(game_overlay._argb(game_overlay.C_BG) & 0xFFFFFF, 0x1E1E1E)
            self.assertEqual(game_overlay._argb(game_overlay.C_LABEL) & 0xFFFFFF, 0xFFFF55)
            self.assertEqual(game_overlay._argb(game_overlay.C_HOT) & 0xFFFFFF, 0xF87171)
            self.assertEqual(game_overlay._FONT_MAP["Segoe UI"], "Consolas")
            self.assertEqual(game_overlay._THEME["radius"], 0.0)
        finally:
            game_overlay.apply_theme("vortex")
        self.assertEqual(game_overlay._argb(game_overlay.C_BG) & 0xFFFFFF, 0x0C1018)
        self.assertEqual(game_overlay._FONT_MAP, {})

    def test_theme_config(self):
        self.assertEqual(game_overlay.sanitize_config({})["theme"], "auto")
        self.assertEqual(game_overlay.sanitize_config({"theme": "arena"})["theme"], "arena")
        self.assertEqual(game_overlay.sanitize_config({"theme": "logo"})["theme"], "auto")

    def test_style_default_and_sanitize(self):
        self.assertEqual(game_overlay.sanitize_config({})["style"], "integrated")
        self.assertEqual(game_overlay.sanitize_config({"style": "detailed"})["style"], "detailed")
        self.assertEqual(game_overlay.sanitize_config({"style": "raro"})["style"], "integrated")
        self.assertEqual(game_overlay.sanitize_config({"style": "compact"})["style"], "compact")

    def test_sanitize_config(self):
        cfg = game_overlay.sanitize_config({"corner": "xx", "size": "l", "opacity": 5,
                                            "items": ["gpu", "bad", "fps"], "enabled": 1})
        self.assertEqual(cfg["corner"], "tl")
        self.assertEqual(cfg["size"], "l")
        self.assertEqual(cfg["opacity"], 30)
        self.assertEqual(cfg["items"], ["fps", "gpu"])
        self.assertTrue(cfg["enabled"])
        self.assertEqual(game_overlay.sanitize_config("x"), game_overlay.DEFAULT_CONFIG)

    def test_pad_toast_detection_and_chime(self):
        devs0 = [{"name": "Batería HP", "type": "laptop", "percent": 95}]
        p0 = game_overlay.extract_gamepad_map(devs0)
        self.assertEqual(p0, {})
        self.assertEqual(game_overlay.diff_gamepad_events(None, p0), [])

        devs1 = devs0 + [{"name": "DualSense Wireless Controller", "type": "gamepad", "percent": 88, "plugged": False}]
        p1 = game_overlay.extract_gamepad_map(devs1)
        evs_in = game_overlay.diff_gamepad_events(p0, p1)
        self.assertEqual(len(evs_in), 1)
        self.assertTrue(evs_in[0]["connected"])
        self.assertEqual(evs_in[0]["percent"], 88)

        evs_out = game_overlay.diff_gamepad_events(p1, p0)
        self.assertEqual(len(evs_out), 1)
        self.assertFalse(evs_out[0]["connected"])

        wav_on = game_overlay._build_pad_chime_wav(True)
        wav_off = game_overlay._build_pad_chime_wav(False)
        self.assertTrue(wav_on.startswith(b"RIFF") and b"WAVE" in wav_on[:16])
        self.assertTrue(wav_off.startswith(b"RIFF") and len(wav_off) > 44)


class SpotifyOverlayTests(unittest.TestCase):
    def test_sanitize_and_title_parsing(self):
        import spotify_overlay
        cfg = spotify_overlay.sanitize_config({
            "enabled": 1, "corner": "tr", "opacity": 10,
            "only_when_playing": False, "hide_when_closed": False, "click_through_in_games": True,
        })
        self.assertEqual(cfg, {
            "enabled": True, "corner": "tr", "opacity": 25,
            "only_when_playing": False, "hide_when_closed": False,
            "click_through_in_games": True, "custom_pos": None,
        })
        bad = spotify_overlay.sanitize_config({"corner": "invalid", "opacity": 200})
        self.assertEqual((bad["corner"], bad["opacity"], bad["hide_when_closed"], bad["click_through_in_games"], bad["custom_pos"]),
                         ("tr", 100, True, False, None))
        # posicion libre y reseteo al elegir esquina
        free = spotify_overlay.sanitize_config({"custom_pos": [400, 220]})
        self.assertEqual(free["custom_pos"], [400, 220])
        snapped = spotify_overlay.sanitize_config({"corner": "bl"}, free)
        self.assertIsNone(snapped["custom_pos"])

        st_play = spotify_overlay.parse_spotify_title("Daft Punk - Instant Crush")
        self.assertEqual((st_play["playing"], st_play["artist"], st_play["title"]), (True, "Daft Punk", "Instant Crush"))
        st_pause = spotify_overlay.parse_spotify_title("Spotify Premium")
        self.assertFalse(st_pause["playing"])
        self.assertTrue(st_pause["running"])
        st_closed = spotify_overlay.parse_spotify_title("")
        self.assertFalse(st_closed["running"])

    def test_button_rects_and_visibility(self):
        import spotify_overlay
        rects = spotify_overlay.spotify_button_rects(spotify_overlay.HUD_W, spotify_overlay.HUD_H, 1.0)
        self.assertIn("volmute", rects)
        for name, (rx, ry, rw, rh) in rects.items():
            self.assertEqual(spotify_overlay.hit_test_button(rects, rx + rw / 2, ry + rh / 2), name)
        st = spotify_overlay.parse_spotify_title("Duki - Goteo")
        self.assertIn("cover", st)
        self.assertIn("cover_key", st)

        hud = spotify_overlay.SpotifyOverlay()
        hud.config = dict(spotify_overlay.DEFAULT_CONFIG, enabled=True, hide_when_closed=True)
        hud._state = spotify_overlay.parse_spotify_title("")
        self.assertFalse(hud._visible_wanted())
        hud._state = spotify_overlay.parse_spotify_title("Spotify Premium")
        self.assertTrue(hud._visible_wanted())
        hud.config["hide_when_closed"] = False
        hud._state = spotify_overlay.parse_spotify_title("")
        self.assertTrue(hud._visible_wanted())

        # evita solapamiento si comparte esquina con el hud de juego
        mon = (0, 0, 1920, 1080)
        x0, y0, st0 = spotify_overlay.resolve_spotify_position("tr", mon, 348, 48, 1.0, game_rect=None)
        self.assertEqual((x0, y0, st0), (1920 - 348, 0, False))
        x1, y1, st1 = spotify_overlay.resolve_spotify_position("tr", mon, 348, 48, 1.0, game_rect=("tr", 620, 36))
        self.assertEqual((x1, y1, st1), (1920 - 348, 42, True))
        # esquina distinta: no apila
        x2, y2, st2 = spotify_overlay.resolve_spotify_position("tr", mon, 348, 48, 1.0, game_rect=("tl", 620, 36))
        self.assertEqual((x2, y2, st2), (1920 - 348, 0, False))
        # abajo a la derecha: sube por encima del hud de juego
        x3, y3, st3 = spotify_overlay.resolve_spotify_position("br", mon, 348, 48, 1.0, game_rect=("br", 620, 36))
        self.assertEqual((x3, y3, st3), (1920 - 348, 1080 - 48 - 42, True))
        # posicion libre (drag & drop) con limites del monitor
        x4, y4, st4 = spotify_overlay.resolve_spotify_position("tr", mon, 348, 48, 1.0, custom_pos=[2500, -30])
        self.assertEqual((x4, y4, st4), (1920 - 348, 0, True))
        self.assertIsNone(spotify_overlay.hit_test_button(rects, 5, 5))

        ov = spotify_overlay.SpotifyOverlay.__new__(spotify_overlay.SpotifyOverlay)
        ov.config = {"enabled": True, "corner": "tr", "opacity": 80, "only_when_playing": False}
        ov.fps = None
        self.assertTrue(ov._visible_wanted())
        ov.config["only_when_playing"] = True
        self.assertFalse(ov._visible_wanted())


if __name__ == "__main__":
    unittest.main()
