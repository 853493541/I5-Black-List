"""Run by v1.0.1's own runtime (pythonw: no console, so results go to a file): tools/upgrade_check.py and the Windows 10
check (tools/win10/upgrade.ps1). argv: what, result file, then per step: fill / dump <data folder>; guests <data folder>
(a big 嘉宾 list on top of fill: 400 嘉宾, 80 组合, every 场景, songs, 我); paste <data folder>
<list files> (批量导入 as a player does it); update <release folder> <downloads>; models (v1.0.1's own copy of its models,
as its name reader makes it); stage <release folder> <zip> <version>.
"""
import json
import sys
import time
import traceback
import wave
from pathlib import Path

what, out = sys.argv[1], Path(sys.argv[2])
try:
    from blacklist_detect import __version__
    if what in ("fill", "dump", "paste", "guests"):
        from blacklist_detect import love_scenes
        from blacklist_detect.model import Combo, Scenes
        from blacklist_detect.storage import Store
        root = Path(sys.argv[3])
    if what == "fill":
        store = Store(root)
        keys = [k for k in love_scenes.KEYS if k != "classic"]
        tags = ["外挂", "骂人", "演戏", "挂机", "抢分"]
        for i in range(300):
            store.add(f"示例坏人{i:03d}", reason=f"第{i}局开局就送" if i % 3 else "", tags=tuple(tags[j] for j in range(5) if (i >> j) & 1))
        for i in range(25):
            store.add_like(f"心动小鹿{i:02d}", nickname=f"小鹿{i}" if i % 2 else "", reason="一起赢过" if i % 4 == 0 else "",
                           scenes=Scenes(keys=(keys[i % len(keys)], keys[(i + 3) % len(keys)]), random=bool(i % 5 == 0)))
        store.set_combos([Combo(names=("心动小鹿00", "心动小鹿01"), scenes=Scenes(keys=("lace",))),
                          Combo(names=("心动小鹿02", "心动小鹿03", "心动小鹿04"))])
        seats = [{"seat": n + 1, "name": f"示例坏人{n:03d}" if n < 4 else f"心动小鹿{n:02d}", "unclear": n == 7} for n in range(12)]
        store.add_scan(seats, 1.25)
        first = dict(store.scans[0])
        from datetime import datetime, timedelta
        now = datetime.now().astimezone().replace(microsecond=0)
        store.scans = [dict(first, at=(now - timedelta(hours=3 * d)).isoformat()) for d in range(20)]
        store.save_scans()
        sounds = root / "custom_sounds"
        sounds.mkdir(parents=True, exist_ok=True)
        with wave.open(str(sounds / "lace-1.wav"), "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(22050); w.writeframes(b"\x00\x10" * 22050 * 2)
        store.add_scene_song("lace", {"file": "lace-1.wav", "name": "我的歌.mp3", "start": 0.0, "length": 2.0})
        store.set_scene_volume("ice", 60)
        store.custom_tags = ["演戏", "抢分"]
        store.player_name = "示例玩家"
        store.appearance = "dark"
        store.consented = ["full"]
        store.safe_mode = False
        store.disclaimer_accepted = True
        store.welcomed = True
        store.env_checked = __version__
        store.close_to_tray = True
        store.quick_scene = "lace"
        store.column_widths = [160, 220, 120, 140]
        store.save_settings()
        store.save_entries()
        store.save_likes()
        result = {"version": __version__}
    elif what == "guests":
        # A big 嘉宾 list as a player builds it in 添加嘉宾 / 编辑组合 / 场景管理: every 场景, 随机, 不放, nicknames,
        # odd names, 组合 of two to five, three songs on several 场景, 音量 and 我's own 场景.
        import random

        from blacklist_detect.storage import MAX_SONGS
        store = Store(root)
        keys = list(love_scenes.KEYS)
        rng = random.Random(20261208)
        odd = ["🌸小鹿🌸", "Ｌｕｎａ（月）", "星 星 ☆", "小鹿·嘉宾", "Ⅳ号", "ฅ^•ﻌ•^ฅ", "心动" * 10, "a_b-c.d", "小鹿【房管】", "鹿鹿~~"]
        added = 0
        for i in range(400):
            name = odd[i] if i < len(odd) else f"心动星星{i:03d}"
            kind = i % 7
            if kind == 0:
                scenes = Scenes()  # 不放
            elif kind == 1:
                scenes = Scenes(random=True)  # 随机
            elif kind == 2:
                scenes = Scenes(keys=tuple(keys), random=False)  # every 场景 ticked
            else:
                scenes = Scenes(keys=tuple(rng.sample(keys, 1 + i % 4)), random=kind == 6)
            if store.add_like(name, nickname=f"星{i}号" if i % 3 else "", reason=f"第{i}局一起赢的，人很好" if i % 2 else "",
                              scenes=scenes):
                added += 1
        names = [like.name for like in store.likes]
        combos = list(store.combos)
        for i in range(80):
            group = tuple(rng.sample(names, 2 + i % 4))
            scenes = Scenes() if i % 9 == 0 else Scenes(random=True) if i % 5 == 0 else Scenes(keys=tuple(rng.sample(keys, 1 + i % 3)))
            combos.append(Combo(names=group, scenes=scenes))
        store.set_combos(combos)
        store.set_me(Scenes(keys=(keys[0], keys[-1])))
        sounds = root / "custom_sounds"
        sounds.mkdir(parents=True, exist_ok=True)
        for n, key in enumerate(keys[1:6]):
            for s in range(MAX_SONGS):
                file = f"{key}-g{s}.wav"
                with wave.open(str(sounds / file), "wb") as w:
                    w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000); w.writeframes(b"\x00\x08" * 8000 * (1 + s))
                store.add_scene_song(key, {"file": file, "name": f"歌{n}-{s}.mp3", "start": 0.5 * s, "length": 1.0 + s})
            store.set_scene_volume(key, 40 + 10 * n)
        result = {"added": added, "likes": len(store.likes), "combos": len(store.combos)}
    elif what == "dump":
        store = Store(root)
        scenes = lambda s: [list(s.keys), s.random]
        result = {
            "warning": store.load_warning,
            "entries": [[e.name, e.reason, list(e.tags), e.added_at] for e in store.entries],
            "likes": [[e.name, e.nickname, e.reason, scenes(e.scenes), e.added_at] for e in store.likes],
            "combos": [[list(c.names), scenes(c.scenes)] for c in store.combos],
            "me": scenes(store.me),
            "scans": store.scans,
            "settings": {k: getattr(store, k) for k in ("hotkey", "effect_hotkey", "appearance", "theme", "safe_mode", "consented",
                         "disclaimer_accepted", "player_name", "custom_tags", "hidden_tags", "column_widths", "column_order",
                         "scene_sounds", "quick_scene", "close_to_tray", "sound_muted", "stream_mode", "auto_capture")},
        }
    elif what == "paste":
        # 批量导入 as a player does it: each file pasted, the rows it ticks, the 标签 it offers all left on, 导入.
        from blacklist_detect import importing
        store = Store(root)
        result = {"files": []}
        for name in sys.argv[4:]:
            text = Path(name).read_text(encoding="utf-8-sig")
            began = time.perf_counter()
            rows = importing.plan_import(text, store.entries, store.tag_catalog(), store.likes)
            read_ms = (time.perf_counter() - began) * 1000
            chosen = [(row.name, row.tags, row.reason, row.target) for row in rows if row.checked]
            offered = importing.suggest_tags(chosen, store.tag_catalog())
            if offered:
                chosen = importing.with_tags(chosen, offered)
            before = len(store.entries)
            added, merged = store.import_rows(chosen)
            # How long 批量导入 takes in v1.0.1's own code: reading the paste (the preview), and reading plus 导入.
            result["files"].append({"file": Path(name).name, "rows": len(rows), "added": added, "merged": merged,
                                    "list_before": before, "read_ms": round(read_ms, 1),
                                    "total_ms": round((time.perf_counter() - began) * 1000, 1)})
        result["entries"] = len(store.entries)
    elif what == "update":
        from blacklist_detect import updater
        root, downloads = Path(sys.argv[3]), Path(sys.argv[4])
        release = updater.fetch_release()
        result = {"running": __version__, "offered": release and release.version, "updater": updater.__file__,
                  "feed": updater.MANIFEST_URL}
        try:
            zip_path = updater.download(release, downloads)
            updater.stage(zip_path, root, release.version)
            result["staged"] = updater.staged_version(root)
        except updater.UpdateError as error:
            result["refused"] = str(error)
    elif what == "models":
        from blacklist_detect import ocr_engine
        found = ocr_engine.model_dirs()
        result = {"models": [str(d) for d in found if d], "copies": [str(ocr_engine.paddle_safe_dir(d)) for d in found if d]}
    elif what == "stage":
        from blacklist_detect import updater
        root, zip_path, version = Path(sys.argv[3]), Path(sys.argv[4]), sys.argv[5]
        updater.stage(zip_path, root, version)
        result = {"running": __version__, "staged": updater.staged_version(root)}
    out.write_text(json.dumps(result, ensure_ascii=False), encoding="utf-8")
except Exception:
    out.write_text(json.dumps({"error": traceback.format_exc()}), encoding="utf-8")
