"""Upgrade check on Windows: the real v1.0.1 release updates itself to the 2.0 app with a player's data in place.

    python tools/upgrade_check.py --v1-zip BlackListDetect-v1.0.1-full.zip --app-exe blacklist-detect.exe \
        --onnxruntime onnxruntime.dll --models models --out upgrade

Makes a private test kit (out/kit): the v1.0.1 release as shipped, except that its updater reads a feed on this PC
(http://localhost:8765/, served by the kit's own script) and trusts a throwaway key, plus a 2.0 update signed with
that key. Nothing public is read or written: players' copies never look at that address.

Then proves it with the kit, in folders of its own (APPDATA points into out/work, so no real data folder is used):
a data folder filled by v1.0.1's own code (300 黑名单 names with 标签 and 原因, 25 嘉宾 with 昵称 and 场景, 组合,
记录, a 场景's own song, settings away from their defaults); v1.0.1 started and timed; the kit's feed started and
v1.0.1's own updater run in v1.0.1's own runtime (fetch, download, stage, as 更新 does); the real launcher lays it
over and starts 2.0; the data read back with v1.0.1's own code. Also: a damaged download is refused, an update
stopped halfway is ignored, and a 2.0 that fails to start puts v1.0.1 back with the data as it was. Sizes, start
times, memory and CPU of both. Writes out/report.json and out/report.md; exit 0 when every check holds.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

import psutil

REPO = Path(__file__).resolve().parent.parent
FOLDER = "BlackListDetect"
LAUNCHER = "模仿者小工具.exe"
APP_EXE = Path("runtime") / "模仿者小工具.exe"
VERSION = "v2.0.0"
PORT = 8765
FEED = f"http://localhost:{PORT}/"
GH_REPO = "853493541/I5-Black-List"
# Left out of the data comparison: what an app writes about itself, not the player's data.
OWN_FILES = ("logs/", "mirrors.json", "sounds/", "diagnostics/", "debug_frames/")

# Run by v1.0.1's own runtime (pythonw: no console, so results go to a file). argv: what, result file, data, ...
V1_SCRIPT = r'''
import json, sys, traceback, wave
from pathlib import Path
what, out = sys.argv[1], Path(sys.argv[2])
try:
    from blacklist_detect import __version__
    if what in ("fill", "dump", "paste"):
        from blacklist_detect.storage import Store
        from blacklist_detect.model import Combo, Scenes
        from blacklist_detect import love_scenes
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
    elif what == "dump":
        store = Store(root)
        scenes = lambda s: [list(s.keys), s.random]
        result = {
            "warning": store.load_warning,
            "entries": [[e.name, e.reason, list(e.tags), e.added_at] for e in store.entries],
            "likes": [[e.name, e.nickname, e.reason, scenes(e.scenes)] for e in store.likes],
            "combos": [[list(c.names), scenes(c.scenes)] for c in store.combos],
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
            rows = importing.plan_import(text, store.entries, store.tag_catalog(), store.likes)
            chosen = [(row.name, row.tags, row.reason, row.target) for row in rows if row.checked]
            offered = importing.suggest_tags(chosen, store.tag_catalog())
            if offered:
                chosen = importing.with_tags(chosen, offered)
            added, merged = store.import_rows(chosen)
            result["files"].append({"file": Path(name).name, "rows": len(rows), "added": added, "merged": merged})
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
    out.write_text(json.dumps(result, ensure_ascii=False), encoding="utf-8")
except Exception:
    out.write_text(json.dumps({"error": traceback.format_exc()}), encoding="utf-8")
'''


def only_exe_in_runtime(root: Path) -> bool:
    """v1.0.1's Python runtime is gone: runtime\\ holds the 2.0 exe alone."""
    return [p.name for p in (root / "runtime").rglob("*") if p.is_file()] == [APP_EXE.name]


def size_of(path: Path) -> int:
    return sum(p.stat().st_size for p in path.rglob("*") if p.is_file())


def tree(root: Path) -> dict[str, str]:
    out = {}
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root).as_posix()
        if path.is_file() and not rel.startswith(OWN_FILES):
            out[rel] = hashlib.sha256(path.read_bytes()).hexdigest()
    return out


def keygen() -> tuple[bytes, str, object]:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat, PublicFormat

    key = Ed25519PrivateKey.generate()
    pem = key.private_bytes(Encoding.PEM, PrivateFormat.PKCS8, NoEncryption())
    return pem, base64.b64encode(key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)).decode(), key


def unpack_v1(v1_zip: Path, dest: Path) -> Path:
    """The release zip into dest; returns the folder that holds the launcher."""
    with zipfile.ZipFile(v1_zip) as bundle:
        bundle.extractall(dest)
    return next(p.parent for p in dest.rglob(LAUNCHER) if (p.parent / APP_EXE).is_file())


def point_at_feed(root: Path, public: str) -> list[str]:
    """v1.0.1's updater in this copy reads the kit's feed and trusts the kit's key; nothing else changes."""
    path = root / "blacklist_detect" / "updater.py"
    text = path.read_text(encoding="utf-8")
    changes = [("https://github.com/{REPO}", FEED + "{REPO}"), ('PUBLIC_KEY = "N4neQZQZcRKxH5DP/85SZr1cCq3s2sMaZFzG3lCiO14="', f'PUBLIC_KEY = "{public}"')]
    for old, new in changes:
        if old not in text:
            raise SystemExit(f"v1.0.1's updater.py has no {old!r}: is this the v1.0.1 release?")
        text = text.replace(old, new)
    path.write_text(text, encoding="utf-8")
    for cached in (root / "blacklist_detect").rglob("updater*.pyc"):
        cached.unlink()
    return [new for _old, new in changes]


def make_feed(work: Path, kit: Path, args: argparse.Namespace, pem: bytes, public: str, key: object, launcher: Path) -> dict:
    out = work / "release"
    (work / "key.pem").write_bytes(pem)
    subprocess.run([sys.executable, str(REPO / "build" / "make_rust_release.py"), "--version", VERSION, "--app-exe", str(args.app_exe),
                    "--onnxruntime", str(args.onnxruntime), "--models", str(args.models), "--launcher", str(launcher),
                    "--key", str(work / "key.pem"), "--public-key", public, "--out", str(out)], check=True)
    (work / "key.pem").unlink()
    update = out / f"{FOLDER}-{VERSION}-update.zip"
    manifest = json.loads((out / "version.json").read_text(encoding="utf-8"))
    manifest["update"]["url"] = f"{FEED}{GH_REPO}/releases/download/{VERSION}/{update.name}"
    manifest["mirrors"] = []
    data = json.dumps(manifest, ensure_ascii=False, indent=2).encode("utf-8")
    feed = kit / "feed" / GH_REPO / "releases"
    (feed / "latest" / "download").mkdir(parents=True)
    (feed / "download" / VERSION).mkdir(parents=True)
    (feed / "latest" / "download" / "version.json").write_bytes(data)
    (feed / "latest" / "download" / "version.json.sig").write_text(base64.b64encode(key.sign(data)).decode() + "\n", encoding="ascii")
    shutil.copyfile(update, feed / "download" / VERSION / update.name)
    full = out / f"{FOLDER}-{VERSION}-full.zip"
    return {"update_zip": update.stat().st_size, "full_zip": full.stat().st_size, "update_name": update.name, "full_name": full.name}


SERVE_PS1 = r"""# The kit's private update feed: http://localhost:8765/ on this PC only. Close this window to stop it.
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'feed'))
$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add('http://localhost:8765/')
$listener.Start()
Write-Host 'Test update feed is on: http://localhost:8765/  (close this window to stop it)'
while ($listener.IsListening) {
  $context = $listener.GetContext()
  $rel = [Uri]::UnescapeDataString($context.Request.Url.AbsolutePath.TrimStart('/'))
  $path = [IO.Path]::GetFullPath((Join-Path $root $rel))
  if ($path.StartsWith($root) -and (Test-Path -LiteralPath $path -PathType Leaf)) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $context.Response.ContentLength64 = $bytes.Length
    $context.Response.OutputStream.Write($bytes, 0, $bytes.Length)
    Write-Host "sent $rel"
  } else {
    $context.Response.StatusCode = 404
  }
  $context.Response.Close()
}
"""

FEED_BAT = "@echo off\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0serve.ps1\"\r\n"

# The test copy keeps its data in the kit (test-data), filled once with a copy of the player's own data folder.
START_BAT = """@echo off\r
chcp 65001 >nul\r
set "REAL=%APPDATA%\\BlackListDetect"\r
set "APPDATA=%~dp0test-data"\r
if not exist "%APPDATA%\\BlackListDetect" (\r
  mkdir "%APPDATA%\\BlackListDetect"\r
  if exist "%REAL%" robocopy "%REAL%" "%APPDATA%\\BlackListDetect" /E /NFL /NDL /NJH /NJS >nul\r
  echo Copied your data into test-data. Your own data folder is not used by the test copy.\r
)\r
start "" "%~dp0BlackListDetect\\模仿者小工具.exe"\r
"""

README = """Private upgrade test kit: v1.0.1 -> 2.0 (nothing public involved)

What is inside
- BlackListDetect\\   the v1.0.1 release exactly as players have it, except its updater looks at a feed on this
                      PC (http://localhost:8765/) and trusts this kit's own test key.
- feed\\              the 2.0 update, signed with that test key.
- 1 start test feed.bat     serves feed\\ on this PC only. Leave its window open while you test.
- 2 open test copy.bat      opens the test copy. The first time, it copies your data folder into test-data\\;
                            the test copy only ever uses that copy, never your own data.
- test-data\\        made on first use: the test copy's data.

Steps
1. Quit your normal app (tray icon, 退出): only one copy can run at a time.
2. Unzip this kit to any folder, e.g. your desktop.
3. Double-click "1 start test feed.bat" and leave the window open.
4. Double-click "2 open test copy.bat". v1.0.1 opens with a copy of your lists.
5. In the test copy click 更新 when it offers 2.0, as a player would. It restarts as 2.0.
6. Check your 黑名单, 嘉宾, 组合, 记录 and settings in 2.0.
7. Done: close the test copy and the feed window, then open your normal app once (if 开机启动 is on, this
   points it back at your normal app).

Always open the test copy with the .bat (opening its exe directly would use your real data folder).
The test copy's 2.0 never updates itself: it only trusts the kit's key, and nothing newer is in the feed.
"""


EXTREME_README = """Extreme lists: three big 批量导入 pastes, written the way a friend writes her 黑名单 notes
(名字（原因）, one person a line, notes broken onto the next line). All names are made up.

- 1 two thousand names.txt   2,000 people.
- 2 very long notes.txt      312 people with very long notes (the app keeps the first 200 characters of each).
- 3 odd text.txt             symbols, emoji, other scripts, odd brackets and spaces; 52 of them are names
                             already in file 1, so they are merged, not added. The title and two names too
                             long for the game come in unticked.

With them all pasted, the test copy's 黑名单 has 2,605 more names than before.

Steps, in the test copy (v1.0.1, opened with "2 open test copy.bat"), before you click 更新:
1. Open "1 two thousand names.txt" in Notepad, press Ctrl+A then Ctrl+C.
2. In the test copy: 黑名单, then 批量导入. Paste with Ctrl+V and click 导入.
   If it then offers 标签, click 导入 again.
3. Do the same with file 2, then file 3.
4. Click 更新 and let it restart as 2.0. The 黑名单 should show the same names and notes.
"""


def make_kit(kit: Path, v1_root: Path, extreme: Path | None = None) -> None:
    shutil.copytree(v1_root, kit / FOLDER)
    if extreme:
        shutil.copytree(extreme, kit / "extreme lists", ignore=shutil.ignore_patterns("*.md"))
        (kit / "extreme lists" / "README.txt").write_text(EXTREME_README, encoding="utf-8-sig")
    (kit / "serve.ps1").write_text(SERVE_PS1, encoding="utf-8-sig")
    (kit / "1 start test feed.bat").write_bytes(FEED_BAT.encode("ascii"))
    (kit / "2 open test copy.bat").write_bytes(START_BAT.encode("utf-8"))
    (kit / "README.txt").write_text(README, encoding="utf-8-sig")


class Feed:
    """The kit's own serve.ps1, as the player runs it."""

    def __init__(self, kit: Path, tampered: Path | None = None) -> None:
        root = kit
        if tampered is not None:
            root = tampered
        self.process = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(root / "serve.ps1")],
                                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        import urllib.request

        end = time.monotonic() + 30
        while time.monotonic() < end:
            try:
                urllib.request.urlopen(f"{FEED}{GH_REPO}/releases/latest/download/version.json", timeout=2).read()
                return
            except OSError:
                time.sleep(0.5)
        raise SystemExit("The kit's feed did not answer in 30 s")

    def stop(self) -> None:
        kill_tree(self.process.pid)


def kill_tree(pid: int) -> None:
    try:
        parent = psutil.Process(pid)
    except psutil.NoSuchProcess:
        return
    for proc in [*parent.children(recursive=True), parent]:
        try:
            proc.kill()
        except psutil.NoSuchProcess:
            pass
    psutil.wait_procs([parent], timeout=10)


def app_procs(root: Path) -> list[psutil.Process]:
    exe = str((root / APP_EXE).resolve()).lower()
    found = []
    for proc in psutil.process_iter(["exe"]):
        if (proc.info["exe"] or "").lower() == exe:
            found.append(proc)
    return found


def windows_of(pids: set[int]) -> list[tuple[int, int]]:
    """Visible top-level windows (width, height) of these processes."""
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    found: list[tuple[int, int]] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _lparam):  # noqa: ANN001, ANN202
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids and user32.IsWindowVisible(hwnd):
            rect = wintypes.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            found.append((rect.right - rect.left, rect.bottom - rect.top))
        return True

    user32.EnumWindows(each, 0)
    return found


def stop_app(root: Path) -> None:
    for proc in app_procs(root):
        kill_tree(proc.pid)
    time.sleep(1)


def start_and_measure(root: Path, env: dict, budget: float = 180, idle: float = 20) -> dict:
    """The launcher started as a player does; seconds until the app's main window shows, then memory and CPU at rest."""
    started = time.monotonic()
    subprocess.Popen([str(root / LAUNCHER)], cwd=root, env=env)
    shown = None
    while time.monotonic() - started < budget:
        procs = app_procs(root)
        pids = {p.pid for p in procs}
        for proc in procs:
            try:
                pids |= {child.pid for child in proc.children(recursive=True)}
            except psutil.NoSuchProcess:
                pass
        if any(w >= 400 and h >= 300 for w, h in windows_of(pids)):
            shown = time.monotonic() - started
            break
        time.sleep(0.25)
    if shown is None:
        return {"shown_s": None}
    time.sleep(10)
    procs = []
    for proc in app_procs(root):
        procs += [proc, *proc.children(recursive=True)]
    for proc in procs:
        proc.cpu_percent(None)
    time.sleep(idle)
    cpu = rss = private = 0.0
    for proc in procs:
        try:
            cpu += proc.cpu_percent(None)
            info = proc.memory_info()
            rss += info.rss
            private += getattr(info, "private", info.rss)
        except psutil.NoSuchProcess:
            pass
    return {"shown_s": round(shown, 2), "processes": len(procs), "working_set_mb": round(rss / 2**20, 1),
            "private_mb": round(private / 2**20, 1), "idle_cpu_percent": round(cpu / psutil.cpu_count(), 2),
            "runtime_dlls": runtime_dlls_loaded(procs, root)}


RUNTIME_DLLS = ("onnxruntime.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")


def runtime_dlls_loaded(procs: list[psutil.Process], root: Path) -> dict[str, list[str]]:
    """Where the app took onnxruntime.dll and the Visual C++ runtime from: folders under root as relative paths, others whole.
    The app warms its name reader on start, so they are loaded by the time the window has been up 10 s."""
    found: dict[str, set[str]] = {}
    for proc in procs:
        try:
            maps = proc.memory_maps(grouped=True)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            continue
        for mapped in maps:
            path = Path(mapped.path)
            if path.name.lower() in RUNTIME_DLLS:
                try:
                    where = path.parent.resolve().relative_to(root.resolve()).as_posix()
                except ValueError:
                    where = str(path.parent)
                found.setdefault(path.name.lower(), set()).add(where)
    return {name: sorted(folders) for name, folders in sorted(found.items())}


def takes_its_own_runtime(start: dict) -> bool:
    """onnxruntime.dll and every Visual C++ DLL it uses come from the blacklist_detect folder, so a PC without the redistributable
    reads names too (with them in System32 the runner cannot show that by itself; where they load from does)."""
    loaded = start.get("runtime_dlls") or {}
    return all(loaded.get(name) == ["blacklist_detect"] for name in ("onnxruntime.dll", "msvcp140.dll", "vcruntime140.dll"))


SAMPLE = REPO / "blacklist_detect" / "assets" / "sample-lobby.jpg"


def reads_names(root: Path, env: dict) -> dict:
    """`check <image>` with the installed exe: the name reader runs end to end on the sample lobby (made-up names)."""
    run = subprocess.run([str(root / APP_EXE), "check", str(SAMPLE)], cwd=root, env=env, capture_output=True, timeout=180)
    lines = run.stdout.decode("utf-8", "replace").splitlines()
    seats = [line for line in lines if line[:2].strip().isdigit()]
    return {"exit": run.returncode, "seats": len(seats), "stderr": run.stderr.decode("utf-8", "replace")[-600:]}


class V1Runtime:
    """v1.0.1's own Python and code, from a pristine copy of the release (the updated copy loses its runtime)."""

    def __init__(self, root: Path, work: Path) -> None:
        self.root, self.work = root, work
        self.script = work / "v1_script.py"
        self.script.write_text(V1_SCRIPT, encoding="utf-8")

    def run(self, what: str, *extra: str, env: dict, root: Path | None = None) -> dict:
        root = root or self.root
        out = self.work / f"v1-{what}-{time.monotonic_ns()}.json"
        child = dict(env, PYTHONPATH=str(root), PYTHONNOUSERSITE="1", PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
        subprocess.run([str(root / APP_EXE), str(self.script), what, str(out), *extra], cwd=root, env=child, timeout=300)
        if not out.is_file():
            raise SystemExit(f"v1.0.1's runtime wrote no result for {what}")
        result = json.loads(out.read_text(encoding="utf-8"))
        if "error" in result:
            raise SystemExit(f"v1.0.1's code failed on {what}:\n{result['error']}")
        return result


def env_for(base: Path) -> dict:
    env = dict(os.environ, APPDATA=str(base / "AppData"), BLACKLIST_DETECT_SOUND="")
    env.pop("BLACKLIST_DETECT_SOUND")
    for name in ("PYTHONPATH", "PYTHONHOME", "VIRTUAL_ENV"):
        env.pop(name, None)
    return env


def wait_for(condition, budget: float) -> bool:  # noqa: ANN001
    end = time.monotonic() + budget
    while time.monotonic() < end:
        if condition():
            return True
        time.sleep(1)
    return False


def fresh(work: Path, name: str, kit: Path, v1: V1Runtime) -> tuple[Path, Path, dict, dict]:
    """A copy of the kit's v1.0.1 under a Chinese path with a space, and a data folder filled by v1.0.1's own code."""
    base = work / name
    root = base / "模仿者 测试" / FOLDER
    shutil.copytree(kit / FOLDER, root)
    data = base / "AppData" / FOLDER
    data.mkdir(parents=True)
    env = env_for(base)
    v1.run("fill", str(data), env=env)
    return root, data, env, v1.run("dump", str(data), env=env)


def update_scenario(work: Path, kit: Path, v1: "V1Runtime", report: dict, checks: dict) -> None:
    """The update as a player gets it: v1.0.1 with filled data, its own updater on the kit's feed, 2.0 started."""
    root, data, env, before = fresh(work, "update", kit, v1)
    before_files = tree(data)
    report["data"] = {"entries": len(before["entries"]), "likes": len(before["likes"]), "combos": len(before["combos"]),
                      "scans": len(before["scans"]), "files": len(before_files)}
    checks["v1_reads_the_filled_data"] = report["data"]["entries"] == 300 and report["data"]["likes"] == 25 and not before["warning"]
    report["v1_start"] = start_and_measure(root, env)
    stop_app(root)
    feed = Feed(kit)
    try:
        updated = v1.run("update", str(root), str(work / "downloads"), env=env, root=root)
    finally:
        feed.stop()
    report["update_step"] = updated
    checks["v1_offered_2_0_from_the_kit_feed"] = updated.get("offered") == VERSION and updated.get("staged") == VERSION
    first = start_and_measure(root, env)
    report["v2_first_start_incl_update"] = first
    checks["v2_started_after_update"] = first.get("shown_s") is not None
    checks["v2_confirmed_and_v1_removed"] = wait_for(
        lambda: not (root / "update.check").exists() and only_exe_in_runtime(root), 180)
    report["after_switch"] = {"update_check": (root / "update.check").exists(), "update_old": (root / "update.old").exists(),
                              "runtime": sorted(p.relative_to(root).as_posix() for p in (root / "runtime").rglob("*") if p.is_file())[:40],
                              "top": sorted(p.name for p in root.iterdir())}
    stop_app(root)
    report.setdefault("sizes_bytes", {})["v2_installed"] = size_of(root)
    report["v2_start"] = start_and_measure(root, env)
    stop_app(root)
    checks["v2_takes_the_runtime_it_ships"] = takes_its_own_runtime(report["v2_start"])
    report["v2_reads_names"] = reads_names(root, env)
    checks["v2_reads_names_after_update"] = report["v2_reads_names"]["exit"] == 0 and report["v2_reads_names"]["seats"] > 0
    after = v1.run("dump", str(data), env=env)
    after_files = tree(data)
    checks["data_reads_back_the_same_in_v1_code"] = {k: after[k] for k in ("entries", "likes", "combos", "scans", "settings")} == {
        k: before[k] for k in ("entries", "likes", "combos", "scans", "settings")} and not after["warning"]
    report["data_files_changed_by_2_0"] = sorted(rel for rel in after_files if before_files.get(rel) != after_files[rel])
    report["data_files_removed_by_2_0"] = sorted(set(before_files) - set(after_files))
    checks["no_data_file_removed"] = not report["data_files_removed_by_2_0"]
    if not checks["data_reads_back_the_same_in_v1_code"]:
        report["data_difference"] = {k: [before[k], after[k]] for k in before if before[k] != after.get(k)}


def extreme_scenario(work: Path, kit: Path, v1: "V1Runtime", extreme: Path, report: dict, checks: dict) -> None:
    """The extreme lists (tests/fixtures/extreme, in the friend's 名字（原因） way) pasted into v1.0.1 by its own 批量导入
    on top of the filled data, then the update: 2.0 starts on thousands of names and keeps every one."""
    golden = json.loads((REPO / "rust" / "data" / "tests" / "golden" / "import" / "extreme.json").read_text(encoding="utf-8"))
    root, data, env, _filled = fresh(work, "extreme", kit, v1)
    pasted = v1.run("paste", str(data), *[str(path) for path in sorted(extreme.glob("*.txt"))], env=env)
    before = v1.run("dump", str(data), env=env)
    before_files = tree(data)
    want = 300 + sum(item["added"] for item in golden["files"])
    report["extreme"] = {"pasted": pasted, "entries": len(before["entries"]),
                         "blacklist_json_bytes": (data / "blacklist.json").stat().st_size}
    checks["extreme_v1_imports_every_name"] = len(before["entries"]) == want and not before["warning"]
    report["extreme"]["v1_start"] = start_and_measure(root, env)
    stop_app(root)
    feed = Feed(kit)
    try:
        updated = v1.run("update", str(root), str(work / "downloads-extreme"), env=env, root=root)
    finally:
        feed.stop()
    checks["extreme_v1_offered_2_0"] = updated.get("staged") == VERSION
    first = start_and_measure(root, env)
    checks["extreme_v2_started_after_update"] = first.get("shown_s") is not None and wait_for(
        lambda: not (root / "update.check").exists() and only_exe_in_runtime(root), 180)
    stop_app(root)
    report["extreme"]["v2_start"] = start_and_measure(root, env)
    stop_app(root)
    after = v1.run("dump", str(data), env=env)
    after_files = tree(data)
    keys = ("entries", "likes", "combos", "scans", "settings")
    checks["extreme_data_reads_back_the_same"] = {k: after[k] for k in keys} == {k: before[k] for k in keys} and not after["warning"]
    report["extreme"]["files_changed_by_2_0"] = sorted(rel for rel in after_files if before_files.get(rel) != after_files[rel])
    checks["extreme_no_data_file_removed"] = not (set(before_files) - set(after_files))
    if not checks["extreme_data_reads_back_the_same"]:
        report["extreme"]["difference"] = {k: [len(before[k]), len(after[k])] for k in keys if before[k] != after.get(k)}


def write_report(out: Path, report: dict, checks: dict) -> list[str]:
    """out/report.json and out/report.md; returns the checks that failed."""
    (out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    sizes = report.get("sizes_bytes", {})
    mb = lambda n: f"{n / 1e6:.0f} MB" if n else "-"  # noqa: E731
    title = f"### Upgrade check v1.0.1 -> 2.0{' on ' + report['windows'] if report.get('windows') else ''}"
    lines = [title, "", "| Check | |", "|---|---|"]
    lines += [f"| {name} | {'pass' if ok else 'FAIL'} |" for name, ok in checks.items()]
    lines += ["", "| | v1.0.1 | 2.0 |", "|---|---|---|"]
    if "full_zip" in sizes:
        lines += [f"| Full download | {mb(sizes['v1_full_zip'])} | {mb(sizes['full_zip'])} |",
                  f"| In-app update | - | {mb(sizes['update_zip'])} |",
                  f"| Installed | {mb(sizes['v1_installed'])} | {mb(sizes.get('v2_installed'))} |"]
    for label, key_name in (("Start to window (s)", "shown_s"), ("Memory, working set (MB)", "working_set_mb"),
                            ("Memory, private (MB)", "private_mb"), ("CPU at rest (%)", "idle_cpu_percent")):
        lines.append(f"| {label} | {report['v1_start'].get(key_name)} | {report['v2_start'].get(key_name)} |")
    lines += ["", f"Data: {report['data']}", f"Files 2.0 rewrote (same content read back): {report['data_files_changed_by_2_0']}"]
    if "extreme" in report:
        big = report["extreme"]
        lines += ["", f"Extreme lists: {big['entries']} names on the list ({big['blacklist_json_bytes'] / 1e6:.1f} MB), "
                  f"pasted {[(f['file'], f['added'], f['merged']) for f in big['pasted']['files']]}", "",
                  "| With the extreme lists | v1.0.1 | 2.0 |", "|---|---|---|"]
        for label, key_name in (("Start to window (s)", "shown_s"), ("Memory, working set (MB)", "working_set_mb"),
                                ("Memory, private (MB)", "private_mb"), ("CPU at rest (%)", "idle_cpu_percent")):
            lines.append(f"| {label} | {big['v1_start'].get(key_name)} | {big['v2_start'].get(key_name)} |")
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    print(json.dumps({k: v for k, v in report.items() if k not in ("update_step", "damaged_download")}, ensure_ascii=False, indent=1)[:20000])
    bad_checks = [name for name, ok in checks.items() if not ok]
    print("FAILED: " + ", ".join(bad_checks) if bad_checks else "All checks hold.")
    return bad_checks


def kit_check(args: argparse.Namespace) -> int:
    """--kit: the same update, with and without the extreme lists, from a kit made earlier, on this PC (win10-check.yml
    runs it inside Windows 10 as the signed-in user, not as an administrator, as a player opens the kit)."""
    out, kit = args.out.resolve(), args.kit.resolve()
    work = out / "work"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    report: dict = {"checks": {}, "windows": f"{platform.platform()} ({platform.version()})"}
    checks = report["checks"]
    # The kit's v1.0.1 (its updater reads the kit's feed), kept unchanged for v1.0.1's own code to read the data with.
    pristine = work / "v1.0.1-kit"
    shutil.copytree(kit / FOLDER, pristine)
    v1 = V1Runtime(pristine, work)
    update_scenario(work, kit, v1, report, checks)
    if args.extreme:
        extreme_scenario(work, kit, v1, args.extreme, report, checks)
    bad_checks = write_report(out, report, checks)
    shutil.rmtree(work, ignore_errors=True)
    return 1 if bad_checks else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--v1-zip", type=Path)
    parser.add_argument("--app-exe", type=Path)
    parser.add_argument("--onnxruntime", type=Path)
    parser.add_argument("--models", type=Path)
    parser.add_argument("--kit", type=Path, help="a kit this script made: run the update checks with it on this PC")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--extreme", type=Path, help="tests/fixtures/extreme: also update with these 批量导入 pastes in, "
                        "and put them in the kit")
    args = parser.parse_args()
    out = args.out.resolve()
    if args.extreme:
        args.extreme = args.extreme.resolve()
    if args.kit:
        return kit_check(args)
    if not (args.v1_zip and args.app_exe and args.onnxruntime and args.models):
        parser.error("--v1-zip, --app-exe, --onnxruntime and --models are needed to make the kit")
    work, kit = out / "work", out / "kit"
    for folder in (work, kit):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
    report: dict = {"checks": {}}
    checks = report["checks"]

    pristine = unpack_v1(args.v1_zip, work / "v1.0.1-as-released")
    report["sizes_bytes"] = {"v1_full_zip": args.v1_zip.stat().st_size, "v1_installed": size_of(pristine)}
    pem, public, key = keygen()
    test_root = work / "v1.0.1-test"
    shutil.copytree(pristine, test_root)
    report["v1_changes"] = point_at_feed(test_root, public)
    make_kit(kit, test_root, args.extreme)
    report["sizes_bytes"] |= make_feed(work, kit, args, pem, public, key, pristine / LAUNCHER)
    v1 = V1Runtime(pristine, work)

    update_scenario(work, kit, v1, report, checks)

    # 2. A damaged download is refused and nothing is staged.
    root, data, env, before = fresh(work, "damaged", kit, v1)
    bad = work / "damaged-kit"
    shutil.copytree(kit / "feed", bad / "feed")
    shutil.copyfile(kit / "serve.ps1", bad / "serve.ps1")
    target = bad / "feed" / GH_REPO / "releases" / "download" / VERSION / report["sizes_bytes"]["update_name"]
    blob = bytearray(target.read_bytes())
    blob[len(blob) // 2] ^= 0xFF
    target.write_bytes(bytes(blob))
    feed = Feed(kit, tampered=bad)
    try:
        refused = v1.run("update", str(root), str(work / "downloads-bad"), env=env, root=root)
    finally:
        feed.stop()
    report["damaged_download"] = refused
    checks["damaged_download_refused"] = "refused" in refused and not (root / "update.new").exists()

    # 3. An update stopped halfway while unpacking (update.part left) is ignored; v1.0.1 starts with its data.
    (root / "update.part" / "blacklist_detect").mkdir(parents=True)
    (root / "update.part" / "blacklist_detect" / "__init__.py").write_text("half", encoding="utf-8")
    half = start_and_measure(root, env, idle=2)
    stop_app(root)
    checks["update_stopped_halfway_is_ignored"] = half.get("shown_s") is not None and not only_exe_in_runtime(root)
    checks["data_same_after_damaged_and_halfway"] = v1.run("dump", str(data), env=env)["entries"] == before["entries"]

    # 4. 2.0 fails to start: the next start puts v1.0.1 back, data as it was.
    root, data, env, before = fresh(work, "failed", kit, v1)
    before_files = tree(data)
    feed = Feed(kit)
    try:
        v1.run("update", str(root), str(work / "downloads-failed"), env=env, root=root)
    finally:
        feed.stop()
    shutil.copyfile(Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "hostname.exe", root / "update.new" / APP_EXE)
    subprocess.run([str(root / LAUNCHER)], cwd=root, env=env, timeout=120)
    time.sleep(5)
    rolled = subprocess.run([str(root / LAUNCHER), "--apply-only"], cwd=root, env=env, timeout=120).returncode
    back = start_and_measure(root, env, idle=2)
    stop_app(root)
    checks["failed_start_rolls_back"] = rolled == 2 and not (root / "update.check").exists() and back.get("shown_s") is not None
    after_files = tree(data)
    after = v1.run("dump", str(data), env=env)
    checks["failed_start_data_reads_back_the_same"] = {k: after[k] for k in ("entries", "likes", "combos", "scans", "settings")} == {
        k: before[k] for k in ("entries", "likes", "combos", "scans", "settings")}
    report["failed_start_files_changed"] = sorted(rel for rel in set(before_files) | set(after_files) if before_files.get(rel) != after_files.get(rel))
    if not checks["failed_start_data_reads_back_the_same"]:
        report["failed_start_difference"] = {k: [before[k], after[k]] for k in before if before[k] != after.get(k)}

    if args.extreme:
        extreme_scenario(work, kit, v1, args.extreme, report, checks)

    # 5. A new player: the 2.0 full download unzipped and started, no old copy, no data.
    base = work / "new"
    with zipfile.ZipFile(work / "release" / report["sizes_bytes"]["full_name"]) as archive:
        archive.extractall(base / "模仿者 新")
    root, env = base / "模仿者 新" / FOLDER, env_for(base)
    (base / "AppData").mkdir(parents=True)
    report["new_player_start"] = start_and_measure(root, env)
    stop_app(root)
    checks["new_player_starts"] = report["new_player_start"].get("shown_s") is not None
    checks["new_player_takes_the_runtime_it_ships"] = takes_its_own_runtime(report["new_player_start"])
    report["new_player_reads_names"] = reads_names(root, env)
    checks["new_player_reads_names"] = report["new_player_reads_names"]["exit"] == 0 and report["new_player_reads_names"]["seats"] > 0

    bad_checks = write_report(out, report, checks)
    shutil.copyfile(work / "release" / report["sizes_bytes"]["full_name"], out / report["sizes_bytes"]["full_name"])  # for win10-check.yml
    shutil.rmtree(work, ignore_errors=True)
    return 1 if bad_checks else 0

if __name__ == "__main__":
    sys.exit(main())
