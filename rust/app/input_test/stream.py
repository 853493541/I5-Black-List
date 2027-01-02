r"""直播模式 as 直播姬 sees it: 直播画面 captured by Windows Graphics Capture, the marks in the picture, not a blank one.

    python -I stream.py <folder with the exe, onnxruntime.dll, models, assets> <exe name> <work folder> <report folder>

No 直播姬 (Bilibili) here: the app's own `--wgc-watch <hwnd> <seconds>` captures 直播画面 the way 直播姬's 窗口捕获
does (CreateForWindow, a frame pool, a session started before the check and kept running) and prints a line every
half second: frames so far, the frame's size, how many pixels are red and the box round them.
Three cases, each a fresh app with 直播模式 on in an APPDATA of its own, Notepad in front, Alt+1:
  full      the sample lobby full-screen
  windowed  the lobby in a 1600x900 window with a title bar (MuMu windowed)
  card-off  as full, with 设置 › 直播黑名单 不显示
Each case asserts:
  opens          直播画面 is up once the app starts, and its taskbar button is as meant: none on Windows 11 up to
                 23H2, kept on Windows 10 and from Windows 11 24H2 on (they capture only a window with one)
  out of the way it is behind every window and clicks go through it (on Windows 10 it sits on the game's screen)
  captured       Windows gives frames of it (CreateForWindow accepted it)
  marks seen     after Check 1 shown, the captured picture has the red glow and ring, and frames keep coming
  where          the red lies where the game is in 直播画面 (the game's place in its window, fitted as 直播姬 shows
                 it), not over the whole picture when the game is windowed
  desktop        Windows 10, 基础模式, the game windowed: 直播画面's marks are not seen on the bare desktop round
                 the game (and are, as a control, when it is left as it was), and the capture still has them
  stays          a close asked from outside (WM_CLOSE, as the taskbar's 关闭窗口) leaves it open
And once, after the cases: the full case's capture has the 黑名单 card (its light names and edge), the card-off one not.
Silent.
"""

import ctypes
import re
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_visible import App, Lobby, press, record, results, tail, user32, windows_of  # noqa: E402
from marks import Windowed, rect_of  # noqa: E402

TITLE = "模仿者小工具·直播画面"
LINE = re.compile(r"t=([\d.]+) frames=(\d+) size=(\d+)x(\d+) red=(\d+) box=(\S+)(?: opaque=(\d+))?")


def build() -> int:
    class Version(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("major", wintypes.DWORD), ("minor", wintypes.DWORD),
                    ("build", wintypes.DWORD), ("platform", wintypes.DWORD), ("csd", wintypes.WCHAR * 128)]

    version = Version()
    version.size = ctypes.sizeof(Version)
    ctypes.windll.ntdll.RtlGetVersion(ctypes.byref(version))
    return version.build


def streaming_app(exe: Path, home: Path, card_off: bool = False, basic: bool = False, stream: bool = True) -> App:
    """check_visible's App with 直播模式 on (its guide already seen) and 示例坏人 on 黑名单, before the exe starts;
    `card_off`: 设置 › 直播黑名单 不显示 (viewers get the ring alone, as in v1.0.1); in 基础模式 when `basic` (the marks go
    only into 直播画面, nothing onto the screen); 直播模式 off when not `stream`."""
    original = subprocess.Popen

    def popen_streaming(*args, **kwargs):  # noqa: ANN002, ANN003
        import json

        settings = home / "BlackListDetect-RustPreview" / "settings.json"
        data = json.loads(settings.read_text(encoding="utf-8"))
        data.update(stream_mode="on" if stream else "", stream_guided=True, safe_mode=basic)
        if card_off:
            data["stream_card"] = "off"
        settings.write_text(json.dumps(data), encoding="utf-8")
        # 示例坏人 (in the sample lobby) on 黑名单 with a tag, so the check finds a 黑名单 player: the red glow, the ring and
        # the card viewers see (玩家一 and 炸房).
        entries = {"entries": [{"name": "示例坏人", "reason": "", "tags": ["炸房"]}]}
        (settings.parent / "blacklist.json").write_text(json.dumps(entries, ensure_ascii=False), encoding="utf-8")
        return original(*args, **kwargs)

    subprocess.Popen = popen_streaming
    try:
        return App(exe, home)
    finally:
        subprocess.Popen = original


class Watch:
    """`<exe> --wgc-watch <hwnd> <seconds>`, its lines read as they come."""

    def __init__(self, exe: Path, hwnd: int, seconds: int) -> None:
        self.lines: list[str] = []
        self.proc = subprocess.Popen([str(exe), "--wgc-watch", str(hwnd), str(seconds)], stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self) -> None:
        for line in self.proc.stdout:
            self.lines.append(line.strip())

    def last(self) -> re.Match | None:
        return next((m for m in map(LINE.match, reversed(self.lines)) if m), None)

    def error(self) -> str | None:
        return next((line for line in self.lines if line.startswith("error")), None)


def drawn(hwnd: int, path: Path) -> tuple[int, tuple[int, int, int, int] | None, tuple[int, int]]:
    """What 直播画面 itself draws (PrintWindow, PW_RENDERFULLCONTENT: wherever it sits), saved to `path`: its red
    pixels, the box round them and its size. Set beside what Windows Graphics Capture gave, it tells a capture that
    shows only part of the window from marks drawn in the wrong place."""
    from PIL import Image

    left, top, right, bottom = rect_of(hwnd)
    width, height = right - left, bottom - top
    gdi = ctypes.windll.gdi32
    # Handles are 64-bit: say so, or ctypes cuts them to an int and fails.
    handle = ctypes.c_void_p
    user32.GetDC.restype = handle
    user32.ReleaseDC.argtypes = [wintypes.HWND, handle]
    user32.PrintWindow.argtypes = [wintypes.HWND, handle, wintypes.UINT]
    gdi.CreateCompatibleDC.restype = gdi.CreateCompatibleBitmap.restype = gdi.SelectObject.restype = handle
    gdi.CreateCompatibleDC.argtypes = [handle]
    gdi.CreateCompatibleBitmap.argtypes = [handle, ctypes.c_int, ctypes.c_int]
    gdi.SelectObject.argtypes = [handle, handle]
    gdi.GetDIBits.argtypes = [handle, handle, wintypes.UINT, wintypes.UINT, ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT]
    gdi.DeleteObject.argtypes = gdi.DeleteDC.argtypes = [handle]
    screen = user32.GetDC(0)
    memory = gdi.CreateCompatibleDC(screen)
    bitmap = gdi.CreateCompatibleBitmap(screen, width, height)
    gdi.SelectObject(memory, bitmap)
    user32.PrintWindow(hwnd, memory, 2)

    class Header(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("width", wintypes.LONG), ("height", wintypes.LONG), ("planes", wintypes.WORD),
                    ("bits", wintypes.WORD), ("compression", wintypes.DWORD), ("image", wintypes.DWORD),
                    ("xppm", wintypes.LONG), ("yppm", wintypes.LONG), ("used", wintypes.DWORD), ("important", wintypes.DWORD)]

    header = Header(ctypes.sizeof(Header), width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
    buffer = ctypes.create_string_buffer(width * height * 4)
    gdi.GetDIBits(memory, bitmap, 0, height, buffer, ctypes.byref(header), 0)
    gdi.DeleteObject(bitmap)
    gdi.DeleteDC(memory)
    user32.ReleaseDC(0, screen)
    picture = Image.frombuffer("RGBA", (width, height), buffer.raw, "raw", "BGRA", 0, 1).convert("RGB")
    picture.save(path)
    pixels = [(x, y) for y in range(0, height, 4) for x in range(0, width, 4)
              if (p := picture.getpixel((x, y)))[0] >= 100 and p[0] > 2 * p[1] and p[0] > 2 * p[2]]
    if not pixels:
        return 0, None, (width, height)
    xs, ys = [p[0] for p in pixels], [p[1] for p in pixels]
    return len(pixels) * 16, (min(xs), min(ys), max(xs) + 4, max(ys) + 4), (width, height)


def light(path: Path) -> tuple[int, tuple[int, int, int, int] | None]:
    """The light pixels in a captured picture (every 2nd pixel, counted x4) and the box round them: the 黑名单 card's
    cream names and gold edge; the glow and the ring are red, the card itself dark red."""
    from PIL import Image

    picture = Image.open(path).convert("RGB")
    width, height = picture.size
    pixels = [(x, y) for y in range(0, height, 2) for x in range(0, width, 2)
              if (p := picture.getpixel((x, y)))[0] > 200 and p[1] > 150]
    if not pixels:
        return 0, None
    xs, ys = [p[0] for p in pixels], [p[1] for p in pixels]
    return len(pixels) * 4, (min(xs), min(ys), max(xs) + 2, max(ys) + 2)


def card_shown(report: Path) -> None:
    """设置 › 直播黑名单: by default viewers get the 黑名单 card (玩家一 and its tag, light on dark red) beside the ring; with
    不显示 the ring alone. Told apart by the light pixels of the two full-screen captures."""
    shown, hidden = report / "full-stream.png", report / "card-off-stream.png"
    if not (shown.exists() and hidden.exists()):
        record("the card shows by default and not with 不显示", False, f"pictures missing: {shown.exists()=} {hidden.exists()=}")
        return
    (with_card, box), (without, box_off) = light(shown), light(hidden)
    record("the card shows by default and not with 不显示", with_card > without + 300,
           f"light pixels: {with_card} by default (box {box}), {without} with 不显示 (box {box_off})")


def control_frames(exe: Path, notepad) -> bool:
    """Whether Windows gives frames of Notepad's window here (a control for 直播画面's capture)."""
    hwnd = next(iter(windows_of(notepad.pid)), 0)
    if not hwnd:
        return True
    watch = Watch(exe, hwnd, 3)
    watch.proc.wait(20)
    time.sleep(0.3)
    last = watch.last()
    print(f"  Notepad's capture: {watch.error() or (last.group(0) if last else watch.lines[-2:])}")
    return last is not None and int(last.group(2)) > 0


def fitted(game: tuple[int, int, int, int], frame: tuple[int, int, int, int], size: tuple[int, int]) -> tuple[float, ...]:
    """Where `game` (screen pixels) shows in a picture `size` big that holds `frame` fitted and centred."""
    fw, fh = frame[2] - frame[0], frame[3] - frame[1]
    scale = min(size[0] / fw, size[1] / fh)
    left, top = (size[0] - fw * scale) / 2, (size[1] - fh * scale) / 2
    return tuple(round(v, 1) for v in (left + (game[0] - frame[0]) * scale, top + (game[1] - frame[1]) * scale,
                                       left + (game[2] - frame[0]) * scale, top + (game[3] - frame[1]) * scale))


def client_on_screen(hwnd: int) -> tuple[int, int, int, int]:
    r = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(r))
    corner = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(corner))
    return corner.x, corner.y, corner.x + r.right, corner.y + r.bottom


def red_on_screen(outside: tuple[int, int, int, int], path: Path | None = None, looks: int = 3) -> tuple[int, tuple | None]:
    """Red pixels on the screen (as the streamer sees it) outside `outside` (the game's window), most of `looks` looks
    half a second apart (the glow breathes), and the box round them; the look with the most saved to `path`."""
    from PIL import ImageGrab

    most, box, kept = 0, None, None
    for _ in range(looks):
        # Layered windows included (Pillow leaves them out by default): 直播画面 is one, made so for click-through.
        picture = ImageGrab.grab(all_screens=True, include_layered_windows=True).convert("RGB")
        left, top, right, bottom = outside
        found = []
        for y in range(0, picture.height, 4):
            for x in range(0, picture.width, 4):
                if left - 2 <= x < right + 2 and top - 2 <= y < bottom + 2:
                    continue
                r, g, b = picture.getpixel((x, y))
                if r >= 100 and r > 2 * g and r > 2 * b:
                    found.append((x, y))
        if len(found) * 16 >= most:
            most, kept = len(found) * 16, picture
            box = (min(p[0] for p in found), min(p[1] for p in found), max(p[0] for p in found) + 4,
                   max(p[1] for p in found) + 4) if found else None
        if looks > 1:
            time.sleep(0.5)
    if path is not None and kept is not None:
        (kept.resize((kept.width // 2, kept.height // 2)) if looks == 1 else kept).save(path)
    return most, box


def layered(hwnd: int) -> str:
    """直播画面's extended style, its layered opacity and whether DWM cloaks it, for the log."""
    key, alpha, flags, cloaked = wintypes.DWORD(), ctypes.c_ubyte(), wintypes.DWORD(), wintypes.DWORD()
    got = user32.GetLayeredWindowAttributes(hwnd, ctypes.byref(key), ctypes.byref(alpha), ctypes.byref(flags))
    ctypes.windll.dwmapi.DwmGetWindowAttribute(hwnd, 14, ctypes.byref(cloaked), 4)  # DWMWA_CLOAKED
    style = user32.GetWindowLongW(hwnd, -20) & 0xFFFFFFFF
    return f"exstyle {style:#x}, layered {'alpha ' + str(alpha.value) + ' flags ' + str(flags.value) if got else 'none'}, cloaked {cloaked.value}"


def z_order(hwnd: int) -> str:
    """Where 直播画面 is among the visible top-level windows, top first, beside the desktop (Progman, WorkerW)."""
    names = []
    window = user32.GetTopWindow(None)
    while window:
        if user32.IsWindowVisible(window):
            buffer = ctypes.create_unicode_buffer(64)
            user32.GetClassNameW(window, buffer, 64)
            names.append("直播画面" if window == hwnd else buffer.value)
        window = user32.GetWindow(window, 2)  # GW_HWNDNEXT
    return " > ".join(names[-6:])


def consoles() -> list[int]:
    """The test's own console windows on the screen (they sit over the middle of the desktop, where the marks lie)."""
    found = []
    window = user32.GetTopWindow(None)
    while window:
        buffer = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(window, buffer, 64)
        if user32.IsWindowVisible(window) and not user32.IsIconic(window) and buffer.value == "ConsoleWindowClass":
            found.append(window)
        window = user32.GetWindow(window, 2)  # GW_HWNDNEXT
    return found


def run(case: str, exe: Path, work: Path, report: Path, root: Lobby, notepad, windowed: bool, card_off: bool = False) -> None:
    lobby = Windowed(root) if windowed else root
    if windowed:
        root.tk.withdraw()
    app = streaming_app(exe, work / case, card_off)
    watch = None
    try:
        record(f"{case}: starts, hotkeys registered", app.wait(r"Hotkeys registered", 30, root) is not None, tail(app)[-200:])
        opened = app.wait(r"直播画面[^\n]*taskbar button: ([^\n]*)\.", 15, root)
        # The window can carry its title a moment after the open line (a cold first start missed it once): look for up to 5 s.
        hwnd = user32.FindWindowW(None, TITLE)
        for _ in range(25):
            if hwnd:
                break
            root.pump(0.2)
            hwnd = user32.FindWindowW(None, TITLE)
        record(f"{case}: 直播画面 opens", bool(hwnd) and opened is not None,
               f"hwnd {hwnd:#x} rect {rect_of(hwnd) if hwnd else None}; {opened.group(0) if opened else tail(app)[-300:]}")
        # Windows 10, and Windows 11 from 24H2 (26100) on, capture no window without a taskbar button.
        has_none = 22000 <= build() < 26100
        button = opened.group(1) if opened else ""
        record(f"{case}: taskbar button {'none' if has_none else 'kept'} (build {build()})",
               button.startswith("none" if has_none else "kept"), button or "no open line")
        if not hwnd:
            return
        # Never in the way (on Windows 10 it sits on the game's screen): behind every window, clicks go through it.
        behind = app.wait(r"直播画面: behind every window, click-through: (\w+)\.", 10, root)
        style = user32.GetWindowLongW(hwnd, -20)  # GWL_EXSTYLE
        left, top, right, bottom = rect_of(hwnd)
        point = wintypes.POINT(max(left, 0) + 4, (max(top, 0) + min(bottom, user32.GetSystemMetrics(1))) // 2)
        under = user32.WindowFromPoint(point)
        record(f"{case}: 直播画面 is behind every window and lets clicks through",
               bool(behind is not None and behind.group(1) == "true" and style & 0x20 and style & 0x80000 and under != hwnd),
               f"{behind.group(0) if behind else 'no line'}; exstyle {style & 0xFFFFFFFF:#x}; "
               f"WindowFromPoint({point.x}, {point.y}) {under:#x}, 直播画面 {hwnd:#x}")
        # The main window out of the way, 直播画面 left as it is: a minimised window gives Windows Graphics Capture no frames.
        for other in windows_of(app.proc.pid):
            if other != hwnd:
                user32.ShowWindow(other, 6)  # SW_MINIMIZE
        lobby.tk.attributes("-topmost", True)
        root.pump(1.0)

        watch = Watch(exe, hwnd, 40)
        root.pump(3.0)
        # The watcher is the app's exe started again: on a cold Windows 10 its first line came after the 3 s, with frames
        # flowing from its start (win10-check 48221675956: t=5.6 frames=59). Up to 7 s more for it, no longer.
        for _ in range(14):
            if watch.last() is not None or watch.error():
                break
            root.pump(0.5)
        before = watch.last()
        frames = before is not None and int(before.group(2)) > 0 and not watch.error()
        if not frames and not control_frames(exe, notepad):
            # Some machines (a hosted runner's session) give no frames of any window: say so, not a failure of ours.
            print(f"SKIPPED  {case}: this machine gives Windows Graphics Capture no frames of any window, Notepad's "
                  f"included; 直播画面's lines: {watch.lines[-3:]}")
            return
        record(f"{case}: Windows captures 直播画面", frames,
               watch.error() or (before.group(0) if before else f"no line: {watch.lines[-3:]}"))
        start_at = press(app, lobby, notepad)
        shown = app.wait(r"Check 1 shown: [^\n]*", 180, root, start_at)
        record(f"{case}: check 1 shown", shown is not None, shown.group(0) if shown else tail(app, start_at)[-300:])
        at_check = watch.last()
        root.pump(3.0)
        after = watch.last()
        red_before = int(before.group(5)) if before else 0
        red_after = int(after.group(5)) if after else 0
        flowing = after is not None and at_check is not None and int(after.group(2)) > int(at_check.group(2))
        record(f"{case}: the captured picture shows the marks (red), frames still coming", red_after > red_before + 1000 and flowing,
               f"red {red_before} before, {red_after} after; at the check {at_check and at_check.group(0)}; now {after and after.group(0)}")
        print(f"  watch lines: {watch.lines[-12:]}")
        # What viewers see, kept as a picture: 玩家一 and the tags on the 黑名单 card, never the name.
        picture = report / f"{case}-stream.png"
        grabbed = subprocess.run([str(exe), "--wgc-grab", str(hwnd), str(picture)], capture_output=True, text=True,
                                 encoding="utf-8", errors="replace", timeout=30)
        print(f"  直播画面 picture: {picture.name if picture.exists() else grabbed.stdout.strip()[-200:]}")
        painted, painted_box, painted_size = drawn(hwnd, report / f"{case}-drawn.png")
        print(f"  直播画面 as it draws itself (PrintWindow): red {painted} box {painted_box} in {painted_size}; saved {case}-drawn.png")

        # Where: the red against the game's place in 直播画面 (its window fitted, as 直播姬 shows it when not followed).
        if after is not None and after.group(6) != "-":
            size = (int(after.group(3)), int(after.group(4)))
            box = tuple(int(v) for v in after.group(6).split(","))
            game_window = lobby.tk.winfo_id() if windowed else None
            if windowed:
                top = user32.GetAncestor(game_window, 2)  # GA_ROOT: tk's frame round the label
                game, frame = client_on_screen(top), rect_of(top)
            else:
                game = frame = (0, 0, user32.GetSystemMetrics(0), user32.GetSystemMetrics(1))
            expected = fitted(game, frame, size)
            slack = size[0] * 0.04
            inside = all((box[i] >= expected[i] - slack) if i < 2 else (box[i] <= expected[i] + slack) for i in range(4))
            whole = (box[2] - box[0]) * (box[3] - box[1]) / (size[0] * size[1])
            record(f"{case}: the red lies where the game is in 直播画面", inside,
                   f"red box {box} in {size[0]}x{size[1]}, {whole:.0%} of the picture; the game there {expected}; game on screen {game}, its window {frame}")
            # The glow goes round the game: the captured red spans most of the game's width, not a sliver.
            spread = (box[2] - box[0]) / max(expected[2] - expected[0], 1)
            record(f"{case}: the captured red spans the game, not a sliver", spread >= 0.5,
                   f"captured red {box} spans {spread:.0%} of the game's width there; drawn by the window itself: {painted_box} "
                   f"(red {painted}) — a capture of only part of the window shows here as a sliver")
            if painted_box:
                inside_drawn = all((painted_box[i] >= expected[i] - slack) if i < 2 else (painted_box[i] <= expected[i] + slack)
                                   for i in range(4))
                record(f"{case}: what 直播画面 draws lies where the game is", inside_drawn,
                       f"drawn red {painted_box} in {painted_size}; the game there {expected}")

        # A close from outside: the taskbar's 关闭窗口 sends WM_CLOSE.
        log_at = len(app.text())
        user32.PostMessageW(hwnd, 0x0010, 0, 0)
        root.pump(1.5)
        still = bool(user32.IsWindow(hwnd)) and bool(user32.IsWindowVisible(hwnd))
        record(f"{case}: a close from outside leaves 直播画面 open", still and "asked to close" in app.text()[log_at:],
               f"still up {still}; log {app.text()[log_at:].strip()[-200:]!r}")
    finally:
        if watch is not None:
            watch.proc.kill()
        app.stop()
        if windowed:
            lobby.tk.destroy()
            root.tk.deiconify()
            root.tk.attributes("-topmost", True)
            root.pump(0.5)


def on_the_desktop(way: str, exe: Path, work: Path, report: Path, root: Lobby, notepad) -> tuple[re.Match | None, int, int, bool]:
    """基础模式 (nothing of the app's own on the screen), the game windowed, Check 1 with 示例坏人 on 黑名单: the last
    capture line of 直播画面, the red seen on the screen round the game's window, the red on the whole screen the
    moment the game's window is made see-through (the marks then lie on the bare desktop where the game was, before
    a glance can take them down), and whether the check showed. `way`
    is "app" (直播画面 as the app leaves it), "none" (BLACKLIST_DETECT_STREAM_HIDE=none: 直播画面 left as it was before
    it was kept from the screen, the control that proves the look sees its marks), or "off" (直播模式 off, no 直播画面
    at all: what else is red there). A picture of the screen goes to the report."""
    import os

    name = way
    if way == "none":
        os.environ["BLACKLIST_DETECT_STREAM_HIDE"] = "none"
    lobby = Windowed(root)
    root.tk.withdraw()
    app = streaming_app(exe, work / f"desktop-{name}", basic=True, stream=way != "off")
    watch = None
    try:
        app.wait(r"Hotkeys registered", 30, root)
        if way != "off":
            app.wait(r"直播画面: behind every window", 10, root)
        hwnd = user32.FindWindowW(None, TITLE)
        if way != "off" and not hwnd:
            return None, 0, 0, False
        for other in windows_of(app.proc.pid):
            if other != hwnd:
                user32.ShowWindow(other, 6)
        lobby.tk.attributes("-topmost", True)
        root.pump(1.0)
        if hwnd:
            watch = Watch(exe, hwnd, 30)
        root.pump(2.5)
        start_at = press(app, lobby, notepad)
        shown = app.wait(r"Check 1 shown: [^\n]*", 120, root, start_at) is not None
        root.pump(2.5)
        frame = rect_of(user32.GetAncestor(lobby.tk.winfo_id(), 2))
        seen, box = red_on_screen(frame, report / f"desktop-{name}.png")
        hidden = consoles()
        for window in hidden:
            user32.ShowWindow(window, 6)  # SW_MINIMIZE
        time.sleep(0.6)
        lobby.tk.attributes("-alpha", 0.0)
        lobby.tk.update()
        bare, bare_box = red_on_screen((0, 0, 0, 0), report / f"desktop-{name}-bare.png", looks=1)
        lobby.tk.attributes("-alpha", 1.0)
        for window in hidden:
            user32.ShowWindow(window, 9)  # SW_RESTORE
        kept = app.wait(r"kept from the screen[^\n]*", 1, root)
        print(f"  desktop {name}: {kept.group(0) if kept else 'not hidden'}; {layered(hwnd) if hwnd else 'no 直播画面'}; "
              f"capture {watch.lines[-1:] if watch else '-'}; red on the desktop {seen} in {box} (game's window {frame}); "
              f"with the game see-through {bare} in {bare_box}; bottom of the windows: {z_order(hwnd)}; "
              f"saved desktop-{name}.png and desktop-{name}-bare.png")
        return (watch.last() if watch else None), seen, bare, shown
    finally:
        os.environ.pop("BLACKLIST_DETECT_STREAM_HIDE", None)
        if watch is not None:
            watch.proc.kill()
        app.stop()
        lobby.tk.destroy()
        root.tk.deiconify()
        root.tk.attributes("-topmost", True)
        root.pump(0.5)


def desktop(exe: Path, work: Path, report: Path, root: Lobby, notepad) -> None:
    """Windows 10: 直播画面 sits on the game's screen behind every window, so its marks must not be seen on the screen,
    while the capture still has them. The marks lie over the game, so the look is also made the moment the game's
    window turns see-through, when they would lie on the bare desktop. Red with 直播模式 off is what else is there (the
    baseline); the control (直播画面 left as it was) proves the look sees its marks on the desktop."""
    _, baseline, bare_baseline, _ = on_the_desktop("off", exe, work, report, root, notepad)
    time.sleep(1)
    _, control, bare_control, _ = on_the_desktop("none", exe, work, report, root, notepad)
    record("desktop: the look sees 直播画面's marks on a bare desktop when it is left as it was",
           bare_control >= bare_baseline + 2000 or control >= baseline + 2000,
           f"red with the game see-through, 直播画面 left as it was: {bare_control}; with 直播模式 off: {bare_baseline}; "
           f"round the game: {control} vs {baseline}")
    time.sleep(1)
    last, seen, bare, shown = on_the_desktop("app", exe, work, report, root, notepad)
    record("desktop: check 1 shown (基础模式)", shown, "")
    record("desktop: 直播画面's marks are not seen on the screen", seen <= baseline + 300 and bare <= bare_baseline + 300,
           f"red with the game see-through: {bare} (直播模式 off {bare_baseline}, left as it was {bare_control}); "
           f"round the game: {seen} (off {baseline}, left as it was {control})")
    red = int(last.group(5)) if last else 0
    opaque = int(last.group(7) or 0) if last else -1
    record("desktop: the capture still shows the marks on a clear background", red > 1000 and 0 <= opaque < 200_000,
           f"{last.group(0) if last else 'no capture line'}")


def main() -> int:
    folder, exe_name, work, report = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
    report.mkdir(parents=True, exist_ok=True)
    exe = folder / f"{exe_name}.exe"
    print(f"Screen {user32.GetSystemMetrics(0)}x{user32.GetSystemMetrics(1)}, Windows build {build()}")
    root = Lobby()
    notepad = subprocess.Popen(["notepad.exe"])
    try:
        for case, windowed, card_off in (("full", False, False), ("windowed", True, False), ("card-off", False, True)):
            try:
                run(case, exe, work, report, root, notepad, windowed, card_off)
            except Exception as error:  # noqa: BLE001
                record(f"{case}: ran to the end", False, f"{type(error).__name__}: {error}")
            time.sleep(1)
        if build() < 22000:
            try:
                desktop(exe, work, report, root, notepad)
            except Exception as error:  # noqa: BLE001
                record("desktop: ran to the end", False, f"{type(error).__name__}: {error}")
    finally:
        notepad.kill()
    card_shown(report)
    failed = [name for name, ok, _ in results if not ok]
    summary = f"{len(results) - len(failed)} passed, {len(failed)} failed"
    print(summary + (f": {failed}" if failed else ""))
    (report / "failures.txt").write_text(
        "\n".join([summary] + [f"FAIL {n}: {d}" for n, ok, d in results if not ok]), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
