r"""The marks come down and the window stays clickable (the v3.2 P0s: marks stuck on the game, nothing clickable after).

    python -I marks.py <folder with the exe, onnxruntime.dll, models, assets> <exe name> <work folder> <report folder>

On a Windows runner at 1920x1080, three cases by the hotkey, each a fresh app in an APPDATA of its own, Notepad in front, Alt+1:
  full      the sample lobby full-screen (check_visible.py's frame)
  guest     the same, with 心动小鹿 (in the sample lobby) a 嘉宾 on 玫瑰花边: Check shown Liked; its scene plays over the
            game (the log, its window BlacklistDetectStage, the screen mid-scene and after it) and ends first
  windowed  the lobby in a 1600x900 window with a title bar, not full-screen (MuMu windowed)
Each case asserts:
  marks up       Check 1 shown, the marks' window (BlacklistDetectMarks) visible, the screen changed where it sits
  click-through  WindowFromPoint at the marks' middle is not the marks' window
  marks down     the lobby closed: polled every 0.4 s for 10 s, the window hidden
                 (v1.0.1: a glance that no longer sees 推演成功 takes them down, ui.py:3691)
  next check     the lobby back, Alt+1 again: Check 2 shown and marks up again
  clicks after   the lobby closed and the marks down: the main window restored, 黑名单 then 嘉宾 clicked with
                 SendInput where UIAutomation puts the tabs, each page shown and the window redrawn
Then the reason case: 示例坏人 (in the sample lobby) on 黑名单 with a 原因. After the check, the ⓘ window
(BlacklistDetectInfo) takes clicks only on the ⓘ (WindowFromPoint over its rect), a SendInput click on an ⓘ opens
示例坏人's 编辑 on 黑名单 (the log), and the rest of the card stays click-through.
Then 方式 自动, no key pressed: the lobby shown once the app is up, the app finds it by itself (it reads the top band of the
screen every 0.4 s, whatever window that is: wiring/flow.rs tick), marks up, and down once the lobby closes. Its control,
方式 手动: the same lobby for longer than 自动 needed brings no check, and then Alt+1 does.
Every topmost visible window (class, ex-style, rect) is listed after each step. Silent.
"""

import ctypes
import json
import re
import subprocess
import sys
import time
import tkinter as tk
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uiautomation as auto  # noqa: E402
from check_visible import FOLDER, ROOT, App, Lobby, press, record, results, tail, title, user32, windows_of  # noqa: E402

# A SendInput move, then the press: Slint presses where it last saw the cursor, and uiautomation's Click moves it
# with SetCursorPos, whose move can reach the window after the press (the first 嘉宾 click went to 黑名单).
from drive import click  # noqa: E402
from PIL import Image, ImageChops, ImageGrab, ImageTk  # noqa: E402
from scene_visible import changed_share, stage_windows  # noqa: E402

MARKS = "BlacklistDetectMarks"
INFO = "BlacklistDetectInfo"
WS_EX_TOPMOST = 0x8


def cloaked(hwnd: int) -> int:
    """DWM's cloak on the window (DWMWA_CLOAKED): 0 shown, 1 by the app, 2 by the shell."""
    value = wintypes.DWORD(0)
    ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(hwnd), 14, ctypes.byref(value), ctypes.sizeof(value))
    return value.value


def class_of(hwnd: int) -> str:
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buffer, 256)
    return buffer.value


def rect_of(hwnd: int) -> tuple[int, int, int, int]:
    r = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def ex_style(hwnd: int) -> int:
    return user32.GetWindowLongW(hwnd, -20) & 0xFFFFFFFF


def topmost(note: str, pid: int) -> None:
    """Every visible topmost window on the desktop, the app's marked with *."""
    rows: list[str] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):  # noqa: ANN001
        if user32.IsWindowVisible(hwnd) and ex_style(hwnd) & WS_EX_TOPMOST:
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
            mine = "*" if owner.value == pid else " "
            rows.append(f"    {mine} {hwnd:#x} {class_of(hwnd)!r} {title(hwnd)[:30]!r} ex {ex_style(hwnd):#010x} {rect_of(hwnd)}")
        return True

    user32.EnumWindows(each, 0)
    print(f"  topmost windows, {note}:")
    print("\n".join(rows) or "    (none)")


def marks_window(pid: int) -> int | None:
    found: list[int] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):  # noqa: ANN001
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and class_of(hwnd) == MARKS:
            found.append(hwnd)
        return True

    user32.EnumWindows(each, 0)
    return found[0] if found else None


def marks_up(pid: int) -> bool:
    hwnd = marks_window(pid)
    return bool(hwnd and user32.IsWindowVisible(hwnd))


def changed(before, after, box) -> int:
    """How many pixels in `box` differ by more than a little."""
    diff = ImageChops.difference(before.crop(box), after.crop(box)).convert("L").point(lambda v: 255 if v > 24 else 0)
    return sum(diff.histogram()[1:])


def errors_since(app: App, start: int) -> str:
    return "; ".join(re.findall(r"[^\n]*(?:step:|Header:|Overlay:|failed|Scene )[^\n]*", app.text()[start:]))[-600:]


class Windowed:
    """The lobby in a window with a title bar at (160, 60), 1600x900 as MuMu shows a game not full-screen; it
    stands in for check_visible's Lobby (same tk, pump, top)."""

    def __init__(self, lobby: Lobby, size: tuple[int, int] = (1600, 900)) -> None:
        self.tk = tk.Toplevel(lobby.tk)
        self.lobby = lobby
        width, height = size
        crop = Image.open(ROOT / "blacklist_detect" / "assets" / "sample-lobby.jpg").convert("RGB")
        scale = min(width * 0.9 / crop.width, height * 0.82 / crop.height)
        crop = crop.resize((round(crop.width * scale), round(crop.height * scale)), Image.LANCZOS)
        frame = Image.new("RGB", (width, height))
        frame.paste(crop, ((width - crop.width) // 2, (height - crop.height) // 2))
        self.photo = ImageTk.PhotoImage(frame)
        self.tk.title("MuMu 模拟器 (windowed lobby)")
        self.tk.geometry(f"{width}x{height}+160+60")
        self.tk.attributes("-topmost", True)
        tk.Label(self.tk, image=self.photo, borderwidth=0).pack()
        self.top = 60
        self.pump(1.0)
        print(f"  windowed lobby {width}x{height} at (160, 60), crop {crop.width}x{crop.height}")

    def pump(self, seconds: float) -> None:
        self.lobby.pump(seconds)


def start(exe: Path, home: Path, likes: list[str], scene: str = "") -> App:
    """check_visible's App, with likes.json in place before the exe starts; each 嘉宾 on `scene`, or on 随机."""
    import shutil

    if not likes:
        return App(exe, home)
    original = subprocess.Popen

    def popen_after_likes(*args, **kwargs):  # noqa: ANN002, ANN003
        data = home / FOLDER
        own = {"scenes": [scene], "random": False} if scene else {}
        likes_json = {"likes": [{"name": n, "nickname": "", "reason": "", **own} for n in likes],
                      "combos": []}
        (data / "likes.json").write_text(json.dumps(likes_json, ensure_ascii=False), encoding="utf-8")
        return original(*args, **kwargs)

    subprocess.Popen = popen_after_likes
    try:
        shutil.rmtree(home, ignore_errors=True)
        return App(exe, home)
    finally:
        subprocess.Popen = original


def window_of_class(pid: int, wanted: str) -> int | None:
    found: list[int] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):  # noqa: ANN001
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and class_of(hwnd) == wanted:
            found.append(hwnd)
        return True

    user32.EnumWindows(each, 0)
    return found[0] if found else None


def reason(exe: Path, work: Path, report: Path, root: Lobby, notepad) -> None:
    """The ⓘ on the 黑名单 card opens that player's 原因 in the app."""
    import shutil

    home = work / "reason"
    original = subprocess.Popen

    def popen_after_list(*args, **kwargs):  # noqa: ANN002, ANN003
        entries = {"entries": [{"name": "示例坏人", "reason": "测试原因：抢麦", "tags": ["炸房"]}]}
        (home / FOLDER / "blacklist.json").write_text(json.dumps(entries, ensure_ascii=False), encoding="utf-8")
        # 环境测试 done already: a dialog that is open stays, and the ⓘ opens nothing over it.
        init = (Path(__file__).parents[3] / "blacklist_detect/__init__.py").read_text(encoding="utf-8")
        settings = json.loads((home / FOLDER / "settings.json").read_text(encoding="utf-8"))
        settings["env_checked"] = re.search(r'^__version__ = "(.+)"', init, re.M).group(1)
        (home / FOLDER / "settings.json").write_text(json.dumps(settings), encoding="utf-8")
        return original(*args, **kwargs)

    root.tk.deiconify()
    root.tk.attributes("-topmost", True)
    root.pump(1.0)
    subprocess.Popen = popen_after_list
    try:
        shutil.rmtree(home, ignore_errors=True)
        app = App(exe, home)
    finally:
        subprocess.Popen = original
    try:
        record("reason: starts", app.wait(r"Hotkeys registered", 30, root) is not None, tail(app)[-200:])
        app.minimise()
        root.tk.attributes("-topmost", True)
        root.pump(1.0)
        line = check("reason", app, root, notepad, 1, report)
        record("reason: the check finds 示例坏人", "示例坏人" in app.text() or "Hit" in line, line)
        root.pump(1.0)
        info = window_of_class(app.proc.pid, INFO)
        record("reason: the ⓘ window is up", bool(info and user32.IsWindowVisible(info)), f"hwnd {info and hex(info)}")
        if not info:
            return
        left, top, right, bottom = rect_of(info)
        hits = [(x, y) for y in range(top, bottom, 3) for x in range(left, right, 3)
                if user32.WindowFromPoint(wintypes.POINT(x, y)) == info]
        area = (right - left) * (bottom - top)
        record("reason: only the ⓘ take clicks", 0 < len(hits) * 9 < area // 10,
               f"{len(hits)} of {area // 9} points in {rect_of(info)} hit the ⓘ window")
        if not hits:
            return
        xs, ys = [x for x, _ in hits], [y for _, y in hits]
        # The first ⓘ: the hits in the topmost band.
        first = [(x, y) for x, y in hits if y <= min(ys) + 12]
        x, y = sum(x for x, _ in first) // len(first), sum(y for _, y in first) // len(first)
        start_at = len(app.text())
        click(x, y)
        opened = app.wait(r"ⓘ on the card: 原因 opened (true|false)[^\n]*", 10, root, start_at)
        root.pump(1.5)
        ImageGrab.grab(all_screens=True).save(report / "reason-opened.png")
        record("reason: a click on the ⓘ opens 示例坏人's 原因", bool(opened and opened.group(1) == "true"),
               opened.group(0) if opened else tail(app, start_at)[-400:])
        record("reason: the click reached no other window", min(xs) <= x <= max(xs), f"clicked at {x},{y}")
    finally:
        app.stop()


def start_mode(exe: Path, home: Path, auto_capture: bool) -> App:
    """check_visible's App in 方式 自动 or 手动, 环境测试 done already."""
    import shutil

    original = subprocess.Popen

    def popen_after_mode(*args, **kwargs):  # noqa: ANN002, ANN003
        init = (Path(__file__).parents[3] / "blacklist_detect/__init__.py").read_text(encoding="utf-8")
        path = home / FOLDER / "settings.json"
        settings = json.loads(path.read_text(encoding="utf-8"))
        settings["env_checked"] = re.search(r'^__version__ = "(.+)"', init, re.M).group(1)
        settings["auto_capture"] = auto_capture
        path.write_text(json.dumps(settings), encoding="utf-8")
        return original(*args, **kwargs)

    subprocess.Popen = popen_after_mode
    try:
        shutil.rmtree(home, ignore_errors=True)
        return App(exe, home)
    finally:
        subprocess.Popen = original


def lobby_comes(case: str, app: App, root: Lobby) -> int:
    """The app up and out of the way with no lobby on screen, then the lobby shown, no key pressed; where the log was."""
    record(f"{case}: starts", app.wait(r"Hotkeys registered", 30, root) is not None, tail(app)[-200:])
    root.pump(1.0)
    app.minimise()
    root.pump(4.0)
    record(f"{case}: no check before the lobby is there", re.search(r"Check \d+ ", app.text()) is None, tail(app)[-300:])
    start_at = len(app.text())
    root.tk.deiconify()
    root.tk.attributes("-topmost", True)
    root.pump(0.3)  # short: the picture taken next is the lobby before 自动's marks
    return start_at


def by_itself(exe: Path, work: Path, report: Path, root: Lobby, notepad) -> None:
    """方式 自动 finds the lobby with no key pressed; 方式 手动, its control, does not."""
    root.tk.withdraw()
    root.pump(1.0)
    app = start_mode(exe, work / "auto", True)
    try:
        start_at = lobby_comes("auto", app, root)
        began = time.time()
        bare = ImageGrab.grab(all_screens=True)
        seen = app.wait(r"Auto check: 推演成功 is on screen; checking\.", 120, root, start_at)
        took = time.time() - began
        record("auto: the app finds the lobby by itself", seen is not None,
               f"after {took:.1f} s" if seen else f"nothing within 120 s; log: {tail(app)[-500:]}")
        read = app.wait(r"Check \d+ \((auto|second look)\): \d+ seats read[^\n]*", 120, root, start_at) if seen else None
        shown = app.wait(r"Check \d+ shown: [^\n]*", 20, root, start_at) if read else None
        record("auto: its check reads the lobby and shows it", shown is not None,
               f"{read.group(0)}; {shown.group(0)}" if read and shown else f"log: {tail(app, start_at)[-500:]}")
        record("auto: no key started it", "Hotkey: checking" not in app.text(), tail(app, start_at)[-300:])
        root.pump(0.5)
        up = ImageGrab.grab(all_screens=True)
        up.save(report / "auto-marks.png")
        hwnd = marks_window(app.proc.pid)
        box = rect_of(hwnd) if hwnd else (0, 0, 1, 1)
        record("auto: marks up", marks_up(app.proc.pid) and changed(bare, up, box) > 500,
               f"hwnd {hwnd and hex(hwnd)} rect {box}, {changed(bare, up, box)} pixels changed there; {errors_since(app, start_at)[-200:]}")
        start_at = len(app.text())
        was_up = marks_up(app.proc.pid)
        root.tk.withdraw()
        went = wait_down(app, root, 10)
        record("auto: marks down once the lobby is gone", was_up and went is not None,
               f"up before {was_up}; after {went:.1f} s" if went is not None
               else f"still up after 10 s; log: {errors_since(app, start_at) or tail(app, start_at)[-400:]}")
        print(f"  auto log tail: {tail(app)[-800:]}")
    finally:
        app.stop()

    # The control: the same lobby, 自动 off.
    root.tk.withdraw()
    root.pump(1.0)
    app = start_mode(exe, work / "auto-off", False)
    try:
        start_at = lobby_comes("auto-off", app, root)
        seconds = max(15.0, took + 10.0)
        root.pump(seconds)
        none = re.search(r"Auto check:|Check \d+ ", app.text()[start_at:]) is None and not marks_up(app.proc.pid)
        record("auto-off: 手动 brings no check by itself", none, f"in {seconds:.0f} s; log: {tail(app, start_at)[-300:] or 'nothing'}")
        # The app was up and this lobby is one it can read: the hotkey's check finds it.
        check("auto-off", app, root, notepad, 1, report)
        record("auto-off: marks up after Alt+1", marks_up(app.proc.pid), errors_since(app, start_at)[-200:])
    finally:
        app.stop()


def scene_plays(case: str, app: App, root: Lobby, report: Path) -> None:
    """The 嘉宾's scene over the game, as scene_visible.py asserts it: the log, its window, the screen; then it ends."""
    playing = app.wait(r"Scene lace: (playing via|not played)[^\n]*", 30, root)
    record(f"{case}: the 嘉宾's scene plays", bool(playing) and "playing via" in playing.group(0),
           playing.group(0) if playing else f"no scene line within 30 s; log: {tail(app)[-500:]}")
    if playing is None or "playing via" not in playing.group(0):
        return
    # Looked at at once, saved after: 玫瑰花边 lasts 4.6 s, and check()'s picture took some of it. Looked at until it ends:
    # without a graphics card its first frames come a second apart, and one early picture missed it (run 53251353949).
    root.pump(0.3)
    up = stage_windows(app.proc.pid)
    looks = [ImageGrab.grab(all_screens=True)]
    began = time.time()
    while stage_windows(app.proc.pid) and time.time() - began < 20:
        root.pump(0.4)
        if len(looks) < 12:
            looks.append(ImageGrab.grab(all_screens=True))
    left = stage_windows(app.proc.pid)
    record(f"{case}: the scene's window is up, and gone when it ends", bool(up) and not left,
           f"up mid-scene: {len(up)}; after {time.time() - began:.1f} s more: {len(left)} left; {errors_since(app, 0)[-300:]}")
    root.pump(1.0)
    after = ImageGrab.grab(all_screens=True)
    share, mid = max(((changed_share(look, after), look) for look in looks), key=lambda each: each[0])
    mid.save(report / f"{case}-scene-mid.png")
    after.save(report / f"{case}-scene-after.png")
    record(f"{case}: the scene is on screen over the game", share > 0.005,
           f"{share:.1%} of the pixels differ mid-scene and after it (玫瑰花边 is a border)")


def check(case: str, app: App, lobby, notepad, number: int, report: Path) -> str:
    start_at = press(app, lobby, notepad)
    shown = app.wait(rf"Check {number} shown: [^\n]*", 180, lobby, start_at)
    record(f"{case}: check {number} shown", shown is not None, shown.group(0) if shown else tail(app, start_at)[-300:])
    lobby.pump(0.5)
    ImageGrab.grab(all_screens=True).save(report / f"{case}-check-{number}.png")
    return shown.group(0) if shown else ""


def wait_down(app: App, lobby, seconds: float) -> float | None:
    began = time.time()
    while time.time() - began < seconds:
        lobby.pump(0.4)
        if not marks_up(app.proc.pid):
            return time.time() - began
    return None


def run(case: str, exe: Path, work: Path, report: Path, root: Lobby, notepad, likes: list[str], windowed: bool) -> None:
    lobby = Windowed(root) if windowed else root
    if windowed:
        root.tk.withdraw()
    else:
        # The case before ended with the lobby closed: each case starts with it up.
        root.tk.deiconify()
        root.tk.attributes("-topmost", True)
        root.pump(1.0)
    app = start(exe, work / case, likes, "lace")
    try:
        ok = app.wait(r"Hotkeys registered", 30, root) is not None
        record(f"{case}: starts, hotkeys registered", ok, tail(app)[-200:])
        root.pump(1.0)
        app.minimise()
        lobby.tk.attributes("-topmost", True)
        root.pump(1.0)
        bare = ImageGrab.grab(all_screens=True)
        topmost(f"{case}, before the first check", app.proc.pid)

        if likes:
            # The game is not topmost on a player's PC: the lobby in front, but under the scene and the marks.
            lobby.tk.attributes("-topmost", False)
            lobby.tk.lift()
            root.pump(0.5)

        # 1. Marks up over the lobby, and click-through.
        line = check(case, app, lobby, notepad, 1, report)
        if likes:
            record(f"{case}: the 嘉宾 greets (Liked)", "Liked" in line, line)
            scene_plays(case, app, root, report)  # to its end, with the lobby still up
            print(f"  after the scene: {errors_since(app, 0)[-300:]}")
        hwnd = marks_window(app.proc.pid)
        box = rect_of(hwnd) if hwnd else (0, 0, 1, 1)
        up = ImageGrab.grab(all_screens=True)
        record(f"{case}: marks up", marks_up(app.proc.pid), f"hwnd {hwnd and hex(hwnd)} rect {box}")
        record(f"{case}: the screen changed where they sit", changed(bare, up, box) > 500, f"{changed(bare, up, box)} pixels")
        middle = wintypes.POINT((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)
        under = user32.WindowFromPoint(middle)
        record(f"{case}: marks are click-through", class_of(under) != MARKS, f"WindowFromPoint {under:#x} {class_of(under)!r}")
        topmost(f"{case}, marks up", app.proc.pid)

        # 2. The lobby goes: the marks come down by the glance.
        start_at = len(app.text())
        lobby.tk.withdraw()
        went = wait_down(app, root, 10)
        ImageGrab.grab(all_screens=True).save(report / f"{case}-lobby-closed.png")
        record(f"{case}: marks down once the lobby is gone", went is not None,
               f"after {went:.1f} s" if went is not None else f"still up after 10 s; log: {errors_since(app, start_at) or tail(app, start_at)[-400:]}")
        topmost(f"{case}, lobby closed", app.proc.pid)

        # 3. The next check over the lobby: marks again.
        lobby.tk.deiconify()
        lobby.tk.attributes("-topmost", True)
        root.pump(1.0)
        check(case, app, lobby, notepad, 2, report)
        record(f"{case}: next check, marks up again", marks_up(app.proc.pid), errors_since(app, start_at)[-200:])

        # 4. Lobby gone, marks down, then the main window's tabs by real clicks.
        start_at = len(app.text())
        if likes:
            played = app.wait(r"Scene [^\n]*(playing via|not played)[^\n]*", 20, root, start_at - 2000)
            print(f"  check 2 scene: {played.group(0) if played else 'no scene line'}")
            root.pump(8.0)  # the scene plays to its end with the lobby still up
        lobby.tk.withdraw()
        went = wait_down(app, root, 10)
        record(f"{case}: marks down after check 2{' and its scene' if likes else ''}", went is not None,
               f"after {went:.1f} s" if went is not None else f"still up after 10 s; log: {errors_since(app, start_at) or tail(app, start_at)[-400:]}")
        # The main window's title carries the version; a notice window is titled 模仿者小工具 alone.
        named = [h for h in windows_of(app.proc.pid) if class_of(h) != MARKS and title(h).startswith("模仿者小工具")]
        main_hwnd = max(named, key=lambda h: len(title(h)), default=None)
        if main_hwnd is None:
            for h in windows_of(app.proc.pid):
                print(f"  app window {h:#x} {class_of(h)!r} {title(h)!r}")
        else:
            user32.ShowWindow(main_hwnd, 9)  # SW_RESTORE
            user32.keybd_event(0x12, 0, 0, 0)
            user32.SetForegroundWindow(main_hwnd)
            user32.keybd_event(0x12, 0, 2, 0)
        root.pump(1.5)
        # A first start's 环境测试 lies over the page until it is through: 17 s in a virtual machine without a graphics card.
        app.wait(r"环境测试 (took|failed)", 90, root)
        root.pump(1.0)
        topmost(f"{case}, main window restored", app.proc.pid)
        window = auto.ControlFromHandle(main_hwnd) if main_hwnd else None
        # A page's sign: a control only that page has (嘉宾 with no one listed shows its empty state's buttons).
        for tab, signs in (("黑名单", ("批量导入",)), ("嘉宾", ("添加嘉宾", "场景管理"))):
            control = window.TabItemControl(searchDepth=30, Name=tab) if window else None
            if control is not None and not control.Exists(3, 0.3):
                # Read the tree again from the window (one read can come back empty) before calling the tab missing.
                window = auto.ControlFromHandle(main_hwnd)
                control = window.TabItemControl(searchDepth=30, Name=tab)
            if control is None or not control.Exists(3, 0.3):
                try:
                    held = [f"{c.ControlTypeName[:-7]}:{c.Name}" for c, _ in auto.WalkControl(window, maxDepth=30) if c.Name][:40]
                except Exception as error:  # noqa: BLE001
                    held = [f"{type(error).__name__}"]
                shown = [f"{h:#x} {class_of(h)!r} {title(h)!r} visible {bool(user32.IsWindowVisible(h))}" for h in windows_of(app.proc.pid)]
                record(f"{case}: click after marks: {tab}", False,
                       f"UIAutomation does not see the tab; main {main_hwnd and hex(main_hwnd)}; app windows {shown}; the tree holds {held}")
                continue
            r = control.BoundingRectangle
            x, y = (r.left + r.right) // 2, (r.top + r.bottom) // 2
            # 环境测试's card is a window of its own over the page, and says 准备好了 for 1.3 s after the log line: a click
            # before it is gone lands on the card. What still covers the tab after 10 s fails below.
            until = time.time() + 10
            while user32.GetAncestor(user32.WindowFromPoint(wintypes.POINT(x, y)), 2) != main_hwnd and time.time() < until:
                root.pump(0.2)
            point_under = user32.WindowFromPoint(wintypes.POINT(x, y))
            page = rect_of(main_hwnd)
            before = ImageGrab.grab(bbox=page, all_screens=True)
            click(x, y)
            root.pump(1.0)
            redrawn = ImageChops.difference(before, ImageGrab.grab(bbox=page, all_screens=True)).getbbox() is not None
            seen = [sign for sign in signs if window.Control(searchDepth=30, Name=sign).Exists(2, 0.3)]
            how = ""
            if not seen:
                # The tree read before the click may be stale: read it again from the window, and say what it holds.
                fresh = auto.ControlFromHandle(main_hwnd)
                seen = [sign for sign in signs if fresh.Control(searchDepth=30, Name=sign).Exists(3, 0.3)]
                held = [f"{c.ControlTypeName[:-7]}:{c.Name}" for c, _ in auto.WalkControl(fresh, maxDepth=30) if c.Name][:60]
                how = f"; seen only in a fresh read of the tree: {bool(seen)}; the tree holds {held}"
                if not seen:  # one more click on the tab: does a second one switch the page?
                    again = fresh.TabItemControl(searchDepth=30, Name=tab)
                    if again.Exists(2, 0.3):
                        click((again.BoundingRectangle.left + again.BoundingRectangle.right) // 2,
                              (again.BoundingRectangle.top + again.BoundingRectangle.bottom) // 2)
                        root.pump(1.5)
                        second = [sign for sign in signs if auto.ControlFromHandle(main_hwnd).Control(
                            searchDepth=30, Name=sign).Exists(3, 0.3)]
                        how += f"; after a second click on the tab: seen {second}"
            if not seen:
                how += "; app windows " + str([f"{h:#x} {class_of(h)!r} {title(h)!r} visible {bool(user32.IsWindowVisible(h))} "
                                              f"cloaked {cloaked(h)} {rect_of(h)}" for h in windows_of(app.proc.pid)])
            record(f"{case}: click after marks: {tab} shows its page", bool(seen) and redrawn,
                   f"under the click {point_under:#x} {class_of(point_under)!r}; redrawn {redrawn}; seen {seen} of {signs}{how}")
        ImageGrab.grab(all_screens=True).save(report / f"{case}-after-clicks.png")
        print(f"  {case} log tail: {tail(app)[-1200:]}")
    finally:
        app.stop()
        if windowed:
            lobby.tk.destroy()
            root.tk.deiconify()
            root.tk.attributes("-topmost", True)
            root.pump(0.5)


def main() -> int:
    folder, exe_name, work, report = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
    report.mkdir(parents=True, exist_ok=True)
    exe = folder / f"{exe_name}.exe"
    print(f"Screen {user32.GetSystemMetrics(0)}x{user32.GetSystemMetrics(1)}")
    root = Lobby()
    notepad = subprocess.Popen(["notepad.exe"])
    try:
        for case, likes, windowed in (("full", [], False), ("guest", ["心动小鹿"], False), ("windowed", [], True)):
            try:
                run(case, exe, work, report, root, notepad, likes, windowed)
            except Exception as error:  # noqa: BLE001
                record(f"{case}: ran to the end", False, f"{type(error).__name__}: {error}")
        try:
            reason(exe, work, report, root, notepad)
        except Exception as error:  # noqa: BLE001
            record("reason: ran to the end", False, f"{type(error).__name__}: {error}")
        try:
            by_itself(exe, work, report, root, notepad)
        except Exception as error:  # noqa: BLE001
            record("auto: ran to the end", False, f"{type(error).__name__}: {error}")
    finally:
        notepad.kill()
    failed = [name for name, ok, _ in results if not ok]
    summary = f"{len(results) - len(failed)} passed, {len(failed)} failed"
    print(summary + (f": {failed}" if failed else ""))
    (report / "failures.txt").write_text(
        "\n".join([summary] + [f"FAIL {n}: {d}" for n, ok, d in results if not ok]), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
