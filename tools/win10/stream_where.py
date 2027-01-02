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
        for where, x in (("as the app left it", home[0]), ("edge, 1 px", width - 1), ("edge, 2 px", width - 2), ("edge, 200 px", width - 200),
                         ("on the screen", 0), ("edge, 1 px again", width - 1), ("off again", home[0])):
            user32.SetWindowPos(mirror, 1, x, 0, 0, 0, 0x0001 | 0x0010)  # HWND_BOTTOM; NOSIZE, NOACTIVATE
            root.pump(2.5)
            png = report / f"grab-{x}.png"
            subprocess.run([str(exe), "--wgc-grab", str(mirror), str(png)], capture_output=True, timeout=30)
            fresh = count(Image.open(png)) if png.exists() else None
            painted = drawn(mirror, report / "drawn.png")[0]
            last = watch.last()
            print(f"{where}: rect {rect_of(mirror)}; OBS red {count(obs.picture('mirror'))}; a fresh capture's red {fresh}; "
                  f"painted red {painted}; the running capture: {last.group(0) if last else watch.lines[-1:]}", flush=True)
            time.sleep(0.2)
    finally:
        app.stop()
        obs.stop()
        notepad.kill()


if __name__ == "__main__":
    main()
