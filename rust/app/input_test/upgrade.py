"""Upgrade safety (Windows): a player's v1.0.1 data folder, opened by the Rust app, keeps everything.

Two steps, each in its own job:

    python upgrade.py seed <out>                                         (from a v1.0.1 checkout, its packages installed)
    python upgrade.py check <exe> <seeded folder> <work folder> <report folder>

`seed` makes real v1.0.1 data folders with v1.0.1's own code (tools/ui_shots.py's `_seed`, its made-up names) and
records what v1.0.1's own Store reads from each: every 黑名单, 嘉宾, 组合, 我 and 记录 entry and every setting. The
variants: as seeded; under an APPDATA with Chinese characters and a space; with several old dated backups; with a
half-written settings.json.tmp beside it; and with a truncated settings.json (storage.py keeps no copy of it: the file
is set aside whole and the settings start over, the lists and backups kept).

`check` starts the Rust exe (built with `a11y`, not the preview) on a copy of each with APPDATA pointed there, lets
it start, opens 黑名单, quits from the tray, and checks every file's bytes and every list and setting against what
v1.0.1 read; then starts it a second time and checks again. It also checks the pre-2.0 copy: made at the first
start, byte for byte the v1.0.1 folder, not made again at the second. One PASS/FAIL line per check; exit 1 on any
failure. Silent (BLACKLIST_DETECT_SILENT=1). Made-up names only.
"""

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

FOLDER = "BlackListDetect"
VARIANTS = "variants.json"
# Where each variant's APPDATA goes in the work folder (the seeded copies keep ASCII names for the artifact).
APPDATA = {"plain": "plain/AppData", "chinese": "中文 用户/AppData Roaming", "old-backups": "old-backups/AppData",
           "tmp-beside": "tmp-beside/AppData", "truncated-settings": "truncated-settings/AppData"}
# Settings the app itself keeps up to date as it runs: a change there is reported, not failed.
MOVING = {"env_checked", "window_geometry", "window_size", "panel_pos", "column_widths"}
results: list[tuple[str, bool, str]] = []


def window_class(hwnd: int) -> str:
    import ctypes

    from drive import user32

    name = ctypes.create_unicode_buffer(64)
    user32.GetClassNameW(hwnd, name, 64)
    return name.value


def files(root: Path) -> dict[str, bytes]:
    """Every file under root, by its path inside it with /, and its bytes."""
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()}


def read(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        return {}


def scenes(item: dict) -> list:
    return [list(item.get("scenes") or []), bool(item.get("random"))]


def lists_of(root: Path) -> dict:
    """The lists as the files hold them (v1.0.1 and the Rust app write the same keys)."""
    entries = read(root / "blacklist.json").get("entries", [])
    likes = read(root / "likes.json")
    return {
        "黑名单": {e["name"]: [e.get("reason", ""), sorted(e.get("tags", [])), e.get("added_at", "")] for e in entries},
        "嘉宾": {e["name"]: [e.get("nickname", ""), e.get("reason", ""), e.get("added_at", ""), scenes(e)] for e in likes.get("likes", [])},
        "组合": [[list(c.get("names", [])), scenes(c)] for c in likes.get("combos", [])],
        "我": scenes(likes.get("me") or {}),
        "记录": [[s.get("at"), [[n.get("seat"), n.get("name"), bool(n.get("unclear"))] for n in s.get("names", [])]]
               for s in read(root / "history.json").get("scans", [])],
    }


# ---- seed: v1.0.1's own code makes the folders and says what it reads ----

def v101_view(folder: Path) -> dict:
    """What v1.0.1's Store reads from a copy of folder, in lists_of's shape."""
    from blacklist_detect.storage import Store

    scratch = folder.parent / "scratch"
    shutil.rmtree(scratch, ignore_errors=True)
    shutil.copytree(folder, scratch)
    store = Store(scratch)

    def both(s) -> list:  # noqa: ANN001
        return [list(s.keys), bool(s.random)]

    view = {
        "黑名单": {e.name: [e.reason, sorted(e.tags), e.added_at] for e in store.entries},
        "嘉宾": {e.name: [e.nickname, e.reason, e.added_at, both(e.scenes)] for e in store.likes},
        "组合": [[list(c.names), both(c.scenes)] for c in store.combos],
        "我": both(store.me),
        "记录": [[s["at"], [[n["seat"], n["name"], n["unclear"]] for n in s["names"]]] for s in store.scans],
        "sounds": {key: [song["file"] for song in entry.get("songs", [])] for key, entry in store.scene_sounds.items()},
        "warning": store.load_warning,
    }
    shutil.rmtree(scratch, ignore_errors=True)
    return view


def seed(out: Path) -> int:
    import argparse

    sys.path[:0] = [".", "tools"]
    os.environ["APPDATA"] = str(out / "appdata")  # nothing of this PC's, also while ui_shots imports
    import ui_shots

    from blacklist_detect import __version__

    out.mkdir(parents=True, exist_ok=True)
    made = []
    for name in APPDATA:
        folder = out / name / FOLDER
        shutil.rmtree(folder.parent, ignore_errors=True)
        folder.mkdir(parents=True)
        os.environ["APPDATA"] = str(folder.parent)
        ui_shots._seed(folder, argparse.Namespace(data="normal", stream=False, dark=False, size=[900, 560], one=150), __version__)
        settings = folder / "settings.json"
        if name == "old-backups":
            for day in range(20, 25):
                for stem in ("blacklist", "likes"):
                    target = folder / "backups" / f"{stem}-2026-10-{day}.json"
                    target.parent.mkdir(exist_ok=True)
                    text = (folder / f"{stem}.json").read_text(encoding="utf-8")
                    target.write_text(text.replace("心动小鹿", f"心动小鹿{day}").replace("示例坏人", f"示例坏人{day}"), encoding="utf-8")
        if name == "tmp-beside":
            (folder / "settings.json.tmp").write_bytes(settings.read_bytes()[:40])
        if name == "truncated-settings":
            whole = settings.read_bytes()
            settings.write_bytes(whole[: len(whole) // 2])
            for day in range(25, 28):  # older copies of the lists beside it
                for stem in ("blacklist", "likes"):
                    target = folder / "backups" / f"{stem}-2026-10-{day}.json"
                    target.parent.mkdir(exist_ok=True)
                    target.write_bytes((folder / f"{stem}.json").read_bytes())
        view = v101_view(folder)
        made.append({"name": name, "appdata": APPDATA[name], "expect": view, "settings": read(settings) if name != "truncated-settings" else {}})
        print(f"seeded {name}: {sorted(p.name for p in folder.iterdir())}; v1.0.1 read {len(view['黑名单'])} 黑名单, "
              f"{len(view['嘉宾'])} 嘉宾, {len(view['组合'])} 组合, {len(view['记录'])} 记录; warning {view['warning']!r}", flush=True)
    (out / VARIANTS).write_text(json.dumps(made, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0


# ---- check: the Rust exe on each folder ----

def record(name: str, ok: bool, detail: str = "") -> None:
    results.append((name, ok, detail))
    print(f"{'PASS' if ok else 'FAIL'} {name}{': ' + detail if detail and not ok else ''}", flush=True)


def run_once(exe: str, appdata: Path, report: Path, label: str) -> None:
    """Start the exe on appdata, let it start, open 黑名单, quit from the tray."""
    import drive
    from drive import App, auto, center, click, own_windows, user32

    home = appdata.parent
    env = dict(os.environ, APPDATA=str(appdata), LOCALAPPDATA=str(home), USERPROFILE=str(home), BLACKLIST_DETECT_SILENT="1",
               RUST_BACKTRACE="1")
    env.pop("BLACKLIST_DETECT_SOUND", None)
    app = App.__new__(App)
    app.home, app.out, app.data = home, report, appdata / FOLDER
    app.log, app.main, app.hwnd = app.data / "logs" / "app.log", None, 0
    report.mkdir(parents=True, exist_ok=True)
    errors = report / f"{label}-stderr.txt"
    with open(errors, "wb") as err:
        app.proc = subprocess.Popen([exe], env=env, cwd=str(home), stderr=err)
    try:
        started = app.find_main()
        record(f"{label}: the app starts", started, f"notes {drive.notes[-3:]}")
        if not started:
            return
        time.sleep(3)
        # A folder whose settings started over asks 使用声明 again: agreed, as the player would.
        agreed = False
        for hwnd in own_windows(app.proc.pid):
            if hwnd != app.hwnd:
                try:
                    button = auto.ControlFromHandle(hwnd).ButtonControl(Name="同意并继续", searchDepth=30)
                    asks = button.Exists(1, 0.3)
                except Exception:  # noqa: BLE001 - a window that closed while it was looked at
                    continue
                if asks:
                    user32.SetForegroundWindow(hwnd)
                    click(*center(button))
                    agreed = True
                    time.sleep(1.5)
        # The main window takes no clicks while a dialog is open: then 环境测试's card and 欢迎使用 are answered too.
        if agreed:
            drive.first_start(app)
        else:
            app.wait_card(20)
        # Only the app's own dialogs (Slint's "Window Class"): a WM_CLOSE to winit's hidden event window stops the
        # event loop's timers, so the tray's 退出 was never acted on.
        app.close_extra({hwnd for hwnd in own_windows(app.proc.pid) if window_class(hwnd) != "Window Class"})
        opened = drive.open_tab(app, "黑名单") and app.main.ListItemControl(Name="示例坏人", searchDepth=30).Exists(3, 0.3)
        record(f"{label}: 黑名单 opens with its rows", opened)
        icon = drive.tray_window(app)
        by_tray = bool(icon) and drive.tray_menu_item(app, icon, "退出")
        if not by_tray:
            user32.PostMessageW(app.hwnd, 0x0010, 0, 0)  # WM_CLOSE: quits with 关闭时 on 退出
        asked = time.time()
        try:
            app.proc.wait(45)
        except subprocess.TimeoutExpired:
            pass
        took = time.time() - asked
        quit_ok = app.proc.poll() == 0
        record(f"{label}: the app quits cleanly", quit_ok,
               f"exit {app.proc.poll()} after {took:.1f} s, asked by {'the tray menu' if by_tray else 'WM_CLOSE'}")
        if not quit_ok or took > 10:
            tail = app.log.read_text(encoding="utf-8", errors="replace").splitlines()[-25:] if app.log.is_file() else []
            print(f"--- {label}: the app's log, last lines\n" + "\n".join(tail), flush=True)
            print(f"--- {label}: what the app wrote to stderr\n" + errors.read_text(encoding="utf-8", errors="replace")[-3000:], flush=True)
    finally:
        if app.proc.poll() is None:
            app.proc.kill()
            app.proc.wait(10)
    (report / f"{label}-app.log").write_text(app.log_text(), encoding="utf-8")


def compare(label: str, data: Path, original: dict[str, bytes], before: dict[str, bytes], variant: dict) -> None:
    """The folder after a run against what it held before the run, and the lists and settings against v1.0.1's."""
    now = files(data)
    name = variant["name"]
    expect = variant["expect"]
    # Nothing of v1.0.1's deleted or changed but what v1.0.1 would change itself.
    gone, changed = [], []
    for rel, bytes_ in before.items():
        if rel == "settings.json.tmp" or (name == "truncated-settings" and rel == "settings.json"):
            continue  # the half-written file goes with the next save; the broken one is set aside (below)
        if rel.startswith("logs/"):
            continue
        if rel not in now:
            gone.append(rel)
        elif rel.startswith(("backups/", "custom_sounds/")) and now[rel] != bytes_:
            changed.append(rel)
    record(f"{label}: nothing of v1.0.1's deleted", not gone, f"gone {gone}")
    record(f"{label}: backups and the player's sounds unchanged", not changed, f"changed {changed}")
    old_backups = sorted(rel for rel in before if rel.startswith("backups/") and rel.count("/") == 1)
    record(f"{label}: backups/ holds every old backup ({len(old_backups)})", all(rel in now for rel in old_backups))
    if name == "truncated-settings":
        aside = [rel for rel in now if rel.startswith("settings.unreadable-")]
        record(f"{label}: the broken settings.json is kept aside whole", len(aside) == 1 and now[aside[0]] == original["settings.json"],
               f"set aside as {aside}")
    lists = lists_of(data)
    for part in ("黑名单", "嘉宾", "组合", "我", "记录"):
        record(f"{label}: every {part} entry as v1.0.1 read it", lists[part] == expect[part],
               f"Rust {json.dumps(lists[part], ensure_ascii=False)[:300]} / v1.0.1 {json.dumps(expect[part], ensure_ascii=False)[:300]}")
    settings = read(data / "settings.json")
    if variant["settings"]:
        wrong = {k: [v, settings.get(k)] for k, v in variant["settings"].items() if k not in MOVING and settings.get(k) != v}
        record(f"{label}: every setting kept (hotkeys {settings.get('hotkey')}, {settings.get('effect_hotkey')})", not wrong,
               json.dumps(wrong, ensure_ascii=False)[:400])
        moved = {k: [v, settings.get(k)] for k, v in variant["settings"].items() if k in MOVING and settings.get(k) != v}
        if moved:
            print(f"INFO {label}: kept up to date by the app: {json.dumps(moved, ensure_ascii=False)[:300]}")
    sounds = {key: [song["file"] for song in entry.get("songs", [])] for key, entry in (settings.get("scene_sounds") or {}).items()}
    record(f"{label}: 场景 sounds still listed", all(sounds.get(k) == v for k, v in expect["sounds"].items()),
           f"Rust {sounds} / v1.0.1 {expect['sounds']}")


def pre2(label: str, data: Path, original: dict[str, bytes], copies_before: dict[str, dict[str, bytes]] | None) -> dict:
    copies = {p.name: files(p) for p in sorted((data / "backups").glob("pre-2.0-*")) if p.is_dir()}
    marker = (data / "backups" / "pre-2.0.txt").is_file()
    if copies_before is None:
        wanted = {rel: b for rel, b in original.items() if not rel.startswith("updates/")}
        one = len(copies) == 1 and not any(name.endswith(".part") for name in copies)
        same = one and next(iter(copies.values())) == wanted
        detail = "" if same or not one else (
            f"missing {sorted(set(wanted) - set(next(iter(copies.values()))))[:5]}, "
            f"differs {[r for r in wanted if next(iter(copies.values())).get(r, wanted[r]) != wanted[r]][:5]}")
        record(f"{label}: the pre-2.0 copy is made, byte for byte the v1.0.1 folder", same and marker,
               f"copies {sorted(copies)}, marker {marker}; {detail}")
    else:
        record(f"{label}: the pre-2.0 copy is not made again and stays the same", copies == copies_before and marker,
               f"copies {sorted(copies)} before {sorted(copies_before)}")
    return copies


def check(exe: str, seeded: Path, work: Path, report: Path) -> int:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    report.mkdir(parents=True, exist_ok=True)
    variants = json.loads((seeded / VARIANTS).read_text(encoding="utf-8"))
    for variant in variants:
        name = variant["name"]
        appdata = work / variant["appdata"]
        shutil.rmtree(appdata, ignore_errors=True)
        shutil.copytree(seeded / name / FOLDER, appdata / FOLDER)
        data = appdata / FOLDER
        original = files(data)
        print(f"--- {name}: {len(original)} files in {data}", flush=True)
        copies = None
        for run in (1, 2):
            label = f"{name} start {run}"
            before = files(data)
            try:
                run_once(exe, appdata, report, label.replace(" ", "-"))
            except Exception as error:  # noqa: BLE001 - the file checks still run
                record(f"{label}: driven without error", False, repr(error)[:300])
            compare(label, data, original, before, variant)
            copies = pre2(label, data, original, copies)
    failed = [name for name, ok, _ in results if not ok]
    lines = ["### Upgrade from v1.0.1", "", "| check | result |", "|---|---|"]
    lines += [f"| {name} | {'PASS' if ok else '**FAIL** ' + detail.replace('|', '/')[:300]} |" for name, ok, detail in results]
    (report / "report.md").write_text("\n".join(lines), encoding="utf-8")
    (report / "failures.txt").write_text("".join(f"FAIL {n}: {d[:300]}\n" for n, ok, d in results if not ok), encoding="utf-8")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
    print(f"{len(results) - len(failed)} passed, {len(failed)} failed")
    return 1 if failed or not results else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if len(sys.argv) == 3 and sys.argv[1] == "seed":
        sys.exit(seed(Path(sys.argv[2]).resolve()))
    if len(sys.argv) == 6 and sys.argv[1] == "check":
        sys.exit(check(sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4]), Path(sys.argv[5])))
    print(__doc__)
    sys.exit(2)
