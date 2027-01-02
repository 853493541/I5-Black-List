r"""Where must 直播画面 sit for OBS to get its marks on this Windows? (stream-probe.yml; arguments as stream_obs.py's)

After a check with marks up, 直播画面 is moved from outside: as the app left it, one pixel on the screen's right edge, half on
the screen, on the screen behind every window, and off again; each time the red OBS gets, the red the app's own capture gets
(--wgc-grab) and the red the window paints by itself (PrintWindow) are printed.
"""

import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "rust/app/input_test"))
from check_visible import Lobby, press, tail, user32, windows_of  # noqa: E402
from PIL import Image  # noqa: E402
from stream import TITLE, Watch, build, drawn, rect_of, streaming_app  # noqa: E402
from stream_obs import Obs, red  # noqa: E402


def count(picture: Image.Image) -> int:
    return red(picture.convert("RGB")).histogram()[255]


def got(obs: Obs, name: str) -> str:
    """The red in OBS's picture of a source, or why it has none."""
    try:
        picture = obs.picture(name)
        return f"{count(picture)} in {picture.size}"
    except RuntimeError as error:
        return "no picture at all" if "702" in str(error) else str(error)


def main() -> None:
    folder, name, package, work, report = Path(sys.argv[1]), sys.argv[2], *map(Path, sys.argv[3:6])
    report.mkdir(parents=True, exist_ok=True)
    exe = folder / f"{name}.exe"
    root = Lobby()
    print("build", build())
    notepad = subprocess.Popen(["notepad.exe"])
    obs = Obs(package, work / "obs")
    app = streaming_app(exe, work / "where")
    try:
        app.wait(r"直播画面: behind every window", 40, root)
        root.pump(1)
        mirror = user32.FindWindowW(None, TITLE)
        for other in windows_of(app.proc.pid):
            if other != mirror:
                user32.ShowWindow(other, 6)
        # Its taskbar button given back (no WS_EX_NOACTIVATE), as on Windows 10: Windows 11's build 26100 captures no window
        # without one.
        style = user32.GetWindowLongW(mirror, -20)
        user32.ShowWindow(mirror, 0)
        user32.SetWindowLongW(mirror, -20, style & ~0x08000000)
        user32.ShowWindow(mirror, 4)  # SW_SHOWNOACTIVATE
        root.pump(1)
        print(f"style {style & 0xFFFFFFFF:#x} -> {user32.GetWindowLongW(mirror, -20) & 0xFFFFFFFF:#x}")
        scene = obs.ask("GetCurrentProgramScene")["currentProgramSceneName"]
        print("offered", obs.capture(scene, "mirror", TITLE)[0])
        root.tk.attributes("-topmost", True)
        root.pump(2)
        watch = Watch(exe, mirror, 60)
        at = press(app, root, notepad)
        shown = app.wait(r"Check 1 shown: [^\n]*", 120, root, at)
        print(shown.group(0) if shown else tail(app, at))
        width = user32.GetSystemMetrics(0)
        home = rect_of(mirror)
        where_grabbed = subprocess.run([str(exe), "--wgc-grab", str(mirror), str(report / "first.png")], capture_output=True, timeout=30)
        print("grab says:", where_grabbed.stdout.decode("utf-8", "replace").strip()[-200:], "; watch:", watch.lines[-3:])
        for where, x in (("as the app left it", home[0]), ("edge, 1 px", width - 1), ("edge, 2 px", width - 2), ("edge, 200 px", width - 200),
                         ("on the screen", 0), ("edge, 1 px again", width - 1), ("off again", home[0])):
            user32.SetWindowPos(mirror, 1, x, 0, 0, 0, 0x0001 | 0x0010)  # HWND_BOTTOM; NOSIZE, NOACTIVATE
            root.pump(2.5)
            png = report / f"grab-{x}.png"
            subprocess.run([str(exe), "--wgc-grab", str(mirror), str(png)], capture_output=True, timeout=30)
            fresh = count(Image.open(png)) if png.exists() else None
            painted = drawn(mirror, report / "drawn.png")[0]
            last = watch.last()
            print(f"{where}: rect {rect_of(mirror)}; OBS red {got(obs, 'mirror')}; a fresh capture's red {fresh}; "
                  f"painted red {painted}; the running capture: {last.group(0) if last else watch.lines[-1:]}", flush=True)
            time.sleep(0.2)
    finally:
        app.stop()
        obs.stop()
        notepad.kill()


def released(folder: Path, package: Path, work: Path) -> None:
    """The released v1.0.1 (its full zip unpacked in `folder`) in the same scene: does OBS get its marks on this Windows?"""
    import json
    import os
    import re

    root = Lobby()
    home = work / "v1"
    data = home / "BlackListDetect"
    data.mkdir(parents=True)
    (data / "settings.json").write_text(json.dumps({
        "disclaimer_accepted": True, "consented": ["full"], "safe_mode": False, "auto_capture": False, "hotkey": "Alt+1",
        "stream_mode": "on", "stream_guided": True}), encoding="utf-8")
    (data / "blacklist.json").write_text(json.dumps(
        {"entries": [{"name": "示例坏人", "reason": "", "tags": ["炸房"]}]}, ensure_ascii=False), encoding="utf-8")
    exe = next(folder.glob("**/BlackListDetect/*.exe"))
    print("v1.0.1:", exe)
    subprocess.Popen([str(exe)], cwd=str(exe.parent), env=dict(os.environ, APPDATA=str(home), LOCALAPPDATA=str(home),
                                                              USERPROFILE=str(home), BLACKLIST_DETECT_SILENT="1"))
    obs = Obs(package, work / "obs")

    def text() -> str:
        return "".join(log.read_text("utf-8", "replace") for log in home.glob("**/app.log"))

    def wait(words: str, seconds: float) -> bool:
        end = time.time() + seconds
        while time.time() < end and not re.search(words, text()):
            root.pump(0.5)
        return re.search(words, text()) is not None

    try:
        end = time.time() + 90
        while time.time() < end and not user32.FindWindowW(None, TITLE):
            root.pump(0.5)
        mirror = user32.FindWindowW(None, TITLE)
        root.pump(8)  # it asks Windows about each place first
        for other in windows_of(process_of(mirror)):
            if other != mirror:
                user32.ShowWindow(other, 6)
        scene = obs.ask("GetCurrentProgramScene")["currentProgramSceneName"]
        print("v1.0.1 offered", obs.capture(scene, "mirror", TITLE)[0], "rect", rect_of(mirror))
        root.tk.attributes("-topmost", True)
        root.pump(2)
        from check_visible import alt_1, focus_notepad

        notepad = subprocess.Popen(["notepad.exe"])
        focus_notepad(notepad, root)
        alt_1()
        wait(r"(?i)check 1|shown", 60)
        root.pump(12)
        print(f"v1.0.1 as it is: rect {rect_of(mirror)}; OBS red {got(obs, 'mirror')}; painted red {drawn(mirror, work / 'v1.png')[0]}")
        user32.SetWindowPos(mirror, 1, user32.GetSystemMetrics(0) - 1, 0, 0, 0, 0x0001 | 0x0010)
        root.pump(3)
        print(f"v1.0.1 at the edge: rect {rect_of(mirror)}; OBS red {got(obs, 'mirror')}")
        print("v1.0.1's log:", text()[-1800:])
    finally:
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(process_of(user32.FindWindowW(None, TITLE)))], capture_output=True)
        obs.stop()


def process_of(hwnd: int) -> int:
    from ctypes import byref, wintypes

    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, byref(pid))
    return pid.value


if __name__ == "__main__":
    if sys.argv[1] == "v1":
        released(*map(Path, sys.argv[2:5]))
    else:
        main()
