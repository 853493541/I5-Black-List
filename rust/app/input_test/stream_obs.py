r"""What viewers get: the game and 直播画面 in a real OBS scene, as a streamer sets it up in 直播姬 (which is built on OBS).

    python -I stream_obs.py <folder with the exe, onnxruntime.dll, models, assets> <exe name> <OBS's zip> <work folder> <report folder> [<method>]

stream.py captures 直播画面 alone with the app's own code. Here OBS itself does it, portable, in a folder of its own, no
account and no stream: a scene with the game's window at the bottom and 直播画面 above it, both 窗口捕获 (Windows Graphics
Capture) fitted to a 1920x1080 canvas, asked for pictures of its output through obs-websocket.
  full      the sample lobby full-screen, 示例坏人 on 黑名单
  windowed  the lobby in a window with a title bar (MuMu windowed), the same, 直播画面 minimised before the check
  guest     a 1280x720 window, 心动小鹿 a 嘉宾: the scene plays in the stream (full-screen, a runner without a graphics
            card draws it once or twice in its five seconds)
<method> is 窗口捕获's 采集方式: 2 Windows Graphics Capture (when left out), 0 自动, which OBS and 直播姬 start with.
Each case asserts:
  offered        OBS lists 直播画面 and the game's window among the windows to capture
  clear          before a check the output is the game alone: 直播画面 hides nothing
  marks          after the check viewers see the red marks (guest: the scene, and that it moves)
  same place     the red in the output is where the streamer sees it on the game
  gone           once the lobby closes the output is clear of marks again
Silent. Pictures of every step go to the report.
"""

import base64
import io
import json
import re
import subprocess
import sys
import time
import zipfile
from pathlib import Path

import websocket
from PIL import Image, ImageChops, ImageGrab, ImageTk

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_visible import ROOT, Lobby, press, record, results, tail, user32, windows_of  # noqa: E402
from marks import Windowed, start  # noqa: E402
from stream import TITLE, build, client_on_screen, consoles, streaming_app  # noqa: E402

CANVAS = (1920, 1080)
PORT = 4466
METHOD = int(sys.argv[6]) if len(sys.argv) > 6 else 2


# Where the sample lobby, a crop, lies in a whole 1920x1080 frame: the app finds the game's frame from the lobby's own
# marks, and with the crop just centred (check_visible's Lobby) that frame was bigger than the window OBS captures.
WHOLE = (22, 28, 1755, 910)
# How far the red may lie from where the streamer has it, in the output's pixels. At 24 this passed marks 13 pixels off,
# the frame running through the button's words (win10-check 53249022139).
APART = 8
# The output without the glow's rim: inside it the red is the ring round the button and a little of the card beside it.
# With the glow the box is the whole picture, wherever the ring is.
INSIDE = (192, 108, 1728, 972)


def whole_frame(width: int, height: int) -> Image.Image:
    """The sample lobby where a real 16:9 game has it."""
    left, top, wide, high = (round(v * width / 1920) for v in WHOLE)
    frame = Image.new("RGB", (width, height))
    crop = Image.open(ROOT / "blacklist_detect" / "assets" / "sample-lobby.jpg").convert("RGB")
    frame.paste(crop.resize((wide, high), Image.LANCZOS), (left, top))
    return frame


class Obs:
    """A portable OBS from its own zip, driven through obs-websocket."""

    def __init__(self, package: Path, folder: Path) -> None:
        if not folder.exists():
            zipfile.ZipFile(package).extractall(folder)
        self.exe = next(folder.glob("**/obs64.exe"))
        self.config = self.exe.parents[2] / "config" / "obs-studio"
        link = self.config / "plugin_config" / "obs-websocket"
        link.mkdir(parents=True, exist_ok=True)
        for name in ("global.ini", "user.ini"):
            (self.config / name).write_text("[General]\nFirstRun=true\nEnableAutoUpdates=false\n", encoding="utf-8")
        (link / "config.json").write_text(json.dumps({"alerts_enabled": False, "auth_required": False, "first_load": False,
                                                      "server_enabled": True, "server_port": PORT}), encoding="utf-8")
        self.proc = subprocess.Popen([str(self.exe), "--portable", "--multi", "--disable-shutdown-check", "--disable-updater",
                                      "--minimize-to-tray"], cwd=str(self.exe.parent))
        end = time.time() + 90
        while True:
            try:
                self.link = websocket.create_connection(f"ws://127.0.0.1:{PORT}", timeout=30)
                break
            except OSError:
                if time.time() > end:
                    raise
                time.sleep(1)
        self.link.recv()
        self.link.send(json.dumps({"op": 1, "d": {"rpcVersion": 1, "eventSubscriptions": 0}}))
        self.link.recv()
        end = time.time() + 60
        while not self.ask("GetVersion", check=False)["requestStatus"]["result"]:  # not ready right after the start
            if time.time() > end:
                raise RuntimeError("OBS did not get ready in 60 s")
            time.sleep(1)
        self.version = self.ask("GetVersion")["obsVersion"]
        # Five frames a second: without a graphics card OBS's thirty leave the app nothing of the processor.
        self.ask("SetVideoSettings", baseWidth=CANVAS[0], baseHeight=CANVAS[1], outputWidth=CANVAS[0], outputHeight=CANVAS[1],
                 fpsNumerator=5, fpsDenominator=1)

    def ask(self, kind: str, check: bool = True, **data: object) -> dict:
        self.link.send(json.dumps({"op": 6, "d": {"requestType": kind, "requestId": kind, "requestData": data}}))
        while True:
            got = json.loads(self.link.recv())
            if got["op"] == 7:
                break
        if not check:
            return got["d"]
        if not got["d"]["requestStatus"]["result"]:
            raise RuntimeError(f"OBS refused {kind} {data}: {got['d']['requestStatus']}")
        return got["d"].get("responseData") or {}

    def scene(self, name: str) -> None:
        """A new scene, and the one on air."""
        self.ask("CreateScene", sceneName=name)
        self.ask("SetCurrentProgramScene", sceneName=name)

    def remove(self, name: str) -> None:
        self.ask("RemoveScene", check=False, sceneName=name)

    def capture(self, scene: str, name: str, wanted: str) -> tuple[bool, list[str]]:
        """Adds a 窗口捕获 of the window titled `wanted`, fitted to the canvas; whether OBS offered it, and all it offers."""
        made = self.ask("CreateInput", sceneName=scene, inputName=name, inputKind="window_capture",
                        inputSettings={"method": METHOD, "client_area": True, "cursor": False})
        offered = self.ask("GetInputPropertiesListPropertyItems", inputName=name, propertyName="window")["propertyItems"]
        names = [item["itemName"] for item in offered]
        pick = next((item["itemValue"] for item in offered if wanted in item["itemName"]), None)
        if pick is None:
            return False, names
        self.ask("SetInputSettings", inputName=name, inputSettings={"window": pick, "priority": 1})
        self.ask("SetSceneItemTransform", sceneName=scene, sceneItemId=made["sceneItemId"], sceneItemTransform={
            "boundsType": "OBS_BOUNDS_SCALE_INNER", "boundsWidth": CANVAS[0], "boundsHeight": CANVAS[1],
            "boundsAlignment": 0, "positionX": 0, "positionY": 0, "alignment": 5})
        return True, names

    def picture(self, source: str, **size: int) -> Image.Image:
        """What `source` shows now; imageWidth and imageHeight make it smaller, which is quicker."""
        data = self.ask("GetSourceScreenshot", sourceName=source, imageFormat="png", **size)["imageData"]
        return Image.open(io.BytesIO(base64.b64decode(data.split(",", 1)[1]))).convert("RGB")

    def keep_log(self, report: Path) -> None:
        for log in (self.config / "logs").glob("*.txt"):
            (report / "obs-log.txt").write_bytes(log.read_bytes())

    def stop(self) -> None:
        self.link.close()
        self.proc.kill()
        self.proc.wait(10)


def red(picture: Image.Image) -> Image.Image:
    """The app's red marks as a mask: clearly red, far from the lobby's own colours."""
    r, g, b = picture.split()
    return ImageChops.multiply(ImageChops.subtract(r, g).point(lambda v: 255 if v > 90 else 0),
                               ImageChops.subtract(r, b).point(lambda v: 255 if v > 90 else 0))


def added(before: Image.Image, after: Image.Image) -> tuple[int, tuple[int, int, int, int] | None]:
    """Red that `after` has and `before` has not: how many pixels, and the box round them."""
    new = ImageChops.subtract(red(after), red(before))
    return new.histogram()[255], new.point(lambda v: 255 if v == 255 else 0).getbbox()


def differs(one: Image.Image, other: Image.Image) -> float:
    """The share of pixels that clearly differ."""
    gray = ImageChops.difference(one, other).convert("L").point(lambda v: 255 if v > 40 else 0)
    return gray.histogram()[255] / (one.width * one.height)


def settled(obs: Obs, scene: str, root: Lobby, good, seconds: float) -> Image.Image:  # noqa: ANN001
    """OBS's output once `good(picture)`, or its last picture after `seconds`."""
    end = time.time() + seconds
    while True:
        picture = obs.picture(scene)
        if good(picture) or time.time() > end:
            return picture
        root.pump(0.5)


def ordinary(window: int) -> None:
    """Tk makes a window without a frame a tool window, which OBS does not list; MuMu's full-screen window is an ordinary one."""
    user32.SetWindowLongW(window, -20, (user32.GetWindowLongW(window, -20) & ~0x80) | 0x40000)


def run(case: str, exe: Path, obs: Obs, work: Path, report: Path, root: Lobby, notepad) -> None:  # noqa: ANN001
    windowed, guest = case == "windowed", case == "guest"
    if windowed or guest:
        lobby = Windowed(root, (1280, 720) if guest else (1600, 900))
        root.tk.withdraw()
    else:
        lobby = root
        lobby.tk.title("MuMu 模拟器 (full-screen lobby)")
    lobby.photo = ImageTk.PhotoImage(whole_frame(lobby.photo.width(), lobby.photo.height()))
    next(iter(lobby.tk.winfo_children())).configure(image=lobby.photo)
    root.pump(0.5)
    game = user32.GetAncestor(lobby.tk.winfo_id(), 2)  # GA_ROOT
    ordinary(game)
    app, scene = None, f"场景 {case}"
    try:
        if guest:
            app = streaming_guest(exe, work / case)
        else:
            app = streaming_app(exe, work / case)
        record(f"{case}: starts, 直播画面 opens", app.wait(r"直播画面[^\n]*taskbar button", 40, root) is not None, tail(app)[-300:])
        app.wait(r"直播画面: behind every window", 10, root)
        root.pump(1.0)
        mirror = user32.FindWindowW(None, TITLE)
        for other in windows_of(app.proc.pid):
            if other != mirror:
                user32.ShowWindow(other, 6)  # SW_MINIMIZE
        obs.scene(scene)
        has_game, _ = obs.capture(scene, f"游戏 {case}", "MuMu 模拟器")
        has_mirror, names = obs.capture(scene, f"直播画面 {case}", TITLE)
        record(f"{case}: OBS offers the game and 直播画面", has_game and has_mirror, f"{names}")
        if not (has_game and has_mirror):
            return
        lobby.tk.attributes("-topmost", True)
        root.pump(3.0)
        alone = obs.picture(f"游戏 {case}")
        before = obs.picture(scene)
        before.save(report / f"obs-{case}-1-before.png")
        shown = Image.new("RGB", CANVAS)
        scale = min(CANVAS[0] / alone.width, CANVAS[1] / alone.height)
        fitted = alone.resize((round(alone.width * scale), round(alone.height * scale)), Image.BILINEAR)
        place = ((CANVAS[0] - fitted.width) // 2, (CANVAS[1] - fitted.height) // 2)
        shown.paste(fitted, place)
        lit = sum(before.convert("L").histogram()[60:])
        record(f"{case}: before a check viewers see the game alone", differs(shown, before) < 0.02 and lit > 100_000,
               f"{differs(shown, before):.2%} of the output is not the game's picture; {lit} pixels lit; the game {alone.size}")

        if windowed:
            # As a click on its taskbar button or 显示桌面 leaves it: the check must bring 直播画面 back for the viewers.
            user32.ShowWindow(mirror, 6)  # SW_MINIMIZE
            root.pump(1.0)
            record(f"{case}: 直播画面 minimised before the check", bool(user32.IsIconic(mirror)), "")
        desk_before = ImageGrab.grab(include_layered_windows=True)
        start_at = press(app, lobby, notepad)
        answer = app.wait(r"Check 1 shown: [^\n]*", 180, root, start_at)
        record(f"{case}: check 1 shown", answer is not None, answer.group(0) if answer else tail(app, start_at)[-300:])
        if guest:
            # The output again and again while the scene plays (5 s), then once it is over: the scene is what only the
            # first ones have. 玫瑰花边 is a border, under 2 % of the picture. Without a graphics card the app draws about
            # one frame a second and OBS gives a picture every 0.7 s, so one play can show a single frame: then the scene
            # is played again, up to four times in all.
            frames = play = 0
            told = []
            while frames < 2 and play < 4:
                play += 1
                if play > 1:
                    start_at = press(app, lobby, notepad)
                playing = app.wait(r"Scene lace: playing [^\n]*", 40, root, start_at)
                print(f"  {playing.group(0) if playing else 'no scene line: ' + tail(app, start_at)[-600:]}")
                seen, end = [], time.time() + 9
                while time.time() < end:
                    seen.append(obs.picture(scene, imageWidth=960, imageHeight=540))
                    root.pump(0.05)
                over = seen.pop()
                shares = [differs(over, picture) for picture in seen]
                most = shares.index(max(shares))
                seen[most].save(report / f"obs-{case}-2-marks.png")
                over.save(report / f"obs-{case}-3-later.png")
                frames += sum(share > 0.002 and differs(a, b) > 0.0005
                              for a, b, share in zip([over, *seen], seen, shares, strict=False))
                print("  " + "\n  ".join(re.findall(r"(?:Scene|直播画面)[^\n]*", app.text()[start_at:])))
                told.append(" ".join(f"{share:.2%}" for share in shares))
            record(f"{case}: viewers see the 嘉宾's scene, and it moves", frames > 1,
                   f"{frames} different frames of it in {play} play(s); more than once it is over: {told}")
        else:
            # The streamer's own marks, from the screen onto the canvas as the game's window is. Looked at together with the
            # output until they agree: the glow fades in and breathes, and the two pictures are never of one moment.
            left, top, right, bottom = client_on_screen(game)
            end = time.time() + 15
            while True:
                after, desk = obs.picture(scene), ImageGrab.grab(include_layered_windows=True)
                count, box = added(before, after)
                own = [Image.new("RGB", CANVAS) for _ in range(2)]
                for canvas, whole in zip(own, (desk_before, desk), strict=True):
                    canvas.paste(whole.crop((left, top, right, bottom)).resize(fitted.size, Image.BILINEAR), place)
                own_count, own_box = added(*own)
                ring, own_ring = (added(*(p.crop(INSIDE) for p in pair))[1] for pair in ((before, after), own))
                # Not the right edge: viewers' card says 玩家一, so it ends elsewhere than the streamer's.
                away = max(abs(ring[i] - own_ring[i]) for i in (0, 1, 3)) if ring and own_ring else None
                if (count > 2000 and away is not None and away <= APART) or time.time() > end:
                    break
                root.pump(0.3)
            after.save(report / f"obs-{case}-2-marks.png")
            desk.resize((desk.width // 2, desk.height // 2)).save(report / f"obs-{case}-2-streamer.png")
            record(f"{case}: viewers see the red marks", count > 2000, f"{count} red pixels more than before, in {box}")
            record(f"{case}: viewers see them where the streamer does", away is not None and away <= APART,
                   f"the ring in the output {ring}, on the streamer's screen {own_ring} (from {INSIDE[:2]}), furthest edge {away} px "
                   f"apart; all the red {box}, there {own_box} ({own_count} pixels)")
        # The lobby closes: a plain dark picture in the same window.
        label = next(iter(lobby.tk.winfo_children()))
        black = ImageTk.PhotoImage(Image.new("RGB", (lobby.photo.width(), lobby.photo.height())))
        label.configure(image=black)
        gone = settled(obs, scene, root, lambda p: added(Image.new("RGB", CANVAS), p)[0] < 200 and sum(
            p.convert("L").histogram()[60:]) < 2000, 60)
        gone.save(report / f"obs-{case}-4-closed.png")
        left_over = sum(gone.convert("L").histogram()[60:])
        record(f"{case}: once the lobby closes the stream is clear of marks", left_over < 2000,
               f"{left_over} pixels still lit on a black game; log {tail(app)[-200:]!r}")
        label.configure(image=lobby.photo)
    finally:
        if app is not None:
            (report / f"app-{case}.log").write_text(app.text(), encoding="utf-8")
            app.stop()
        obs.remove(scene)
        if windowed or guest:
            lobby.tk.destroy()
            root.tk.deiconify()
        root.tk.attributes("-topmost", True)
        root.pump(0.5)


def streaming_guest(exe: Path, home: Path):  # noqa: ANN201
    """marks.py's app with 心动小鹿 a 嘉宾, in 直播模式."""
    original = subprocess.Popen

    def popen_streaming(*args, **kwargs):  # noqa: ANN002, ANN003
        settings = home / "BlackListDetect-RustPreview" / "settings.json"
        data = json.loads(settings.read_text(encoding="utf-8"))
        data.update(stream_mode="on", stream_guided=True)
        settings.write_text(json.dumps(data), encoding="utf-8")
        return original(*args, **kwargs)

    subprocess.Popen = popen_streaming
    try:
        # One scene that starts at once: 随机 may pick one a runner without a graphics card needs half a minute to make.
        return start(exe, home, ["心动小鹿"], "lace")
    finally:
        subprocess.Popen = original


def main(program=Obs, control=None) -> int:  # noqa: ANN001
    """The three cases in `program` (Obs, or a class with its methods), after `control(obs, root, report)` when given."""
    folder, exe_name, package, work, report = Path(sys.argv[1]), sys.argv[2], *map(Path, sys.argv[3:6])
    report.mkdir(parents=True, exist_ok=True)
    work.mkdir(parents=True, exist_ok=True)
    print(f"Screen {user32.GetSystemMetrics(0)}x{user32.GetSystemMetrics(1)}, Windows build {build()}")
    root = Lobby()
    notepad = subprocess.Popen(["notepad.exe"])
    obs = None
    try:
        try:
            obs = program(package, work / "obs")
        except Exception:
            # What is on the screen says why: a missing DLL or no graphics is a message box.
            ImageGrab.grab(include_layered_windows=True).save(report / "obs-did-not-start.png")
            raise
        print(f"OBS {obs.version}")
        for window in consoles():
            user32.ShowWindow(window, 6)  # SW_MINIMIZE
        if control is not None:
            control(obs, root, report)
        for case in ("full", "windowed", "guest"):
            try:
                run(case, folder / f"{exe_name}.exe", obs, work, report, root, notepad)
            except Exception as error:  # noqa: BLE001
                record(f"{case}: ran to the end", False, f"{type(error).__name__}: {error}")
                ImageGrab.grab(include_layered_windows=True).save(report / f"obs-{case}-error.png")
            time.sleep(1)
    except Exception as error:  # noqa: BLE001
        record("OBS starts and answers", False, f"{type(error).__name__}: {error}")
        ImageGrab.grab(include_layered_windows=True).save(report / "obs-error.png")
    finally:
        notepad.kill()
        if obs is not None:
            obs.keep_log(report)
            obs.stop()
    failed = [name for name, ok, _ in results if not ok]
    summary = f"{len(results) - len(failed)} passed, {len(failed)} failed"
    print(summary + (f": {failed}" if failed else ""))
    (report / "failures.txt").write_text(
        "\n".join([summary] + [f"FAIL {n}: {d}" for n, ok, d in results if not ok]), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
