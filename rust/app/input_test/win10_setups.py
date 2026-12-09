r"""Windows 10 setups a player has and a Windows Server runner does not (tools/win10, .github/workflows/win10-check.yml):
pinyin typed with the system's Microsoft Pinyin into the app's text boxes, and every page dialog at the screen's scale.

    python -I win10_setups.py <exe built with a11y> <empty folder for APPDATA> <report folder>

Run inside the Windows 10 virtual machine after the screen is set to 1920x1080 at 150 %, in a Windows account whose name
is Chinese. Steps, each a row in report.md (failures also in failures.txt):
  welcome        欢迎使用, which follows 使用声明 on a new PC, belongs to the main window and stays over it when the main
                 window is raised (ui_kit.Modal(parent)), and 开始使用 closes it, as a player would before using the app
  scale          the system's DPI (144 at 150 %), the screen and its work area, and the main window's DPI and rect
  dialogs fit    each page dialog opened from its button: inside the work area, with its foot's buttons in view;
                 in 场景管理 the preview's picture, then 竖琴清风 clicked and played in it (scenes-lyre-playing.png)
  pinyin search  黑名单's 搜索 box: "ceshi" then Space with Microsoft Pinyin on gives 测试 in the box; the candidate
                 list shows by the box (where the screen changes while composing), not at the screen's corner
  pinyin dialog  the same in 添加's first text box (a dialog window of its own)
Silent (BLACKLIST_DETECT_SILENT=1).
"""

import ctypes
import sys
import time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uiautomation as auto  # noqa: E402
from drive import (  # noqa: E402
    _U,
    INPUT,
    KEYBDINPUT,
    App,
    agree,
    center,
    click,
    finish,
    notes,
    open_tab,
    own_windows,
    record,
    send,
    user32,
    window_info,
    window_title,
    z_order,
)
from PIL import ImageChops, ImageGrab  # noqa: E402

user32.MonitorFromWindow.restype = wintypes.HANDLE
user32.GetTopWindow.restype = wintypes.HWND
GW_HWNDNEXT, GW_OWNER = 2, 4
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetKeyboardLayout.restype = ctypes.c_void_p

# The page dialogs and the tab they open from (drive.py's dialog_buttons openers).
# The buttons of a dialog's foot (DialogButton / the frame's buttons).
FOOT = {"添加", "保存", "导入", "完成", "确定", "取消", "关闭", "删除", "知道了", "返回"}
DIALOGS = [("嘉宾", "添加嘉宾"), ("嘉宾", "添加组合"), ("嘉宾", "场景管理"), ("黑名单", "添加"), ("黑名单", "批量导入")]


class MONITORINFO(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT), ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD)]


# A monitor handle can be past a C int: passed bare, ctypes refused it (OverflowError, run 47917097770).
user32.GetMonitorInfoW.argtypes = [wintypes.HANDLE, ctypes.POINTER(MONITORINFO)]
user32.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
user32.GetDpiForWindow.argtypes = [wintypes.HWND]
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetDC.argtypes, user32.GetDC.restype = [wintypes.HWND], wintypes.HANDLE
user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HANDLE]
gdi32 = ctypes.windll.gdi32
gdi32.GetDeviceCaps.argtypes = [wintypes.HANDLE, ctypes.c_int]


def rect_of(hwnd: int) -> tuple[int, int, int, int]:
    r = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def work_area(hwnd: int) -> tuple[tuple[int, int, int, int], tuple[int, int, int, int]]:
    info = MONITORINFO(cbSize=ctypes.sizeof(MONITORINFO))
    user32.GetMonitorInfoW(user32.MonitorFromWindow(hwnd, 2), ctypes.byref(info))
    m, w = info.rcMonitor, info.rcWork
    return (m.left, m.top, m.right, m.bottom), (w.left, w.top, w.right, w.bottom)


def inside(inner, outer) -> bool:
    return inner[0] >= outer[0] and inner[1] >= outer[1] and inner[2] <= outer[2] and inner[3] <= outer[3]


def type_keys(text: str) -> None:
    """Letters and Space as real key presses (virtual key and scan code), the way a keyboard reaches the IME."""
    for ch in text:
        vk = 0x20 if ch == " " else ord(ch.upper())
        scan = user32.MapVirtualKeyW(vk, 0)
        send(INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 0, 0, 0))), INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 2, 0, 0))))
        time.sleep(0.12)


def tap(vk: int) -> None:
    scan = user32.MapVirtualKeyW(vk, 0)
    send(INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 0, 0, 0))), INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 2, 0, 0))))
    time.sleep(0.3)


def value_of(edit) -> str:
    try:
        return edit.GetValuePattern().Value
    except Exception as error:  # noqa: BLE001 - reported, not raised
        return f"<no value: {error!r}>"


def visible_windows() -> dict[int, str]:
    found: dict[int, str] = {}
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def each(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            found[hwnd] = window_info(hwnd)
        return True

    user32.EnumWindows(proc(each), 0)
    return found


def changed_outside(a, b, box) -> tuple[int, int, int, int] | None:
    """The bounding box of what differs between two screen pictures, the text box itself left out."""
    left, top = user32.GetSystemMetrics(76), user32.GetSystemMetrics(77)
    diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB")).convert("L").point(lambda v: 255 if v > 24 else 0)
    diff.paste(0, (box[0] - left - 4, box[1] - top - 4, box[2] - left + 4, box[3] - top + 4))
    found = diff.getbbox()
    return None if found is None else (found[0] + left, found[1] + top, found[2] + left, found[3] + top)


def near(a, b, tolerance: int = 10) -> bool:
    return all(abs(x - y) <= tolerance for x, y in zip(a, b, strict=False))


def colour_runs(picture, x: int) -> list[tuple[int, int, str]]:
    """The column at x as runs of one colour (rows relative to the picture): (first, last, #rrggbb), the long ones."""
    runs: list[list] = []
    for y in range(picture.height):
        colour = picture.getpixel((x, y))[:3]
        if runs and near(runs[-1][2], colour):
            runs[-1][1] = y
        else:
            runs.append([y, y, colour])
    return [(a, b, "#%02x%02x%02x" % c) for a, b, c in runs if b - a >= 3]


def edits(root) -> list:
    return [c for c, _ in auto.WalkControl(root, maxDepth=30) if c.ControlTypeName == "EditControl"]


def layout() -> str:
    hkl = user32.GetKeyboardLayout(user32.GetWindowThreadProcessId(user32.GetForegroundWindow(), None)) or 0
    return f"{hkl & 0xFFFFFFFF:#010x}"


def pinyin_into(app: App, name: str, edit, out: Path) -> None:
    """Click the box, type ceshi (with a picture of the candidates up), Space, read the box. If the letters land as
    they are, the IME was in English mode: Shift once (Microsoft Pinyin's own toggle) and try again."""
    box = edit.BoundingRectangle
    for attempt in (1, 2):
        click(*center(edit))
        time.sleep(0.6)
        tap(0x23)  # End
        before_windows = visible_windows()
        before = value_of(edit)
        quiet = ImageGrab.grab(all_screens=True)
        type_keys("ceshi")
        time.sleep(1.0)
        shot = ImageGrab.grab(all_screens=True)
        shot.save(out / f"{name}-composing-{attempt}.png")
        appeared = {h: info for h, info in visible_windows().items() if h not in before_windows}
        # Where the screen changed while composing, outside the box: the candidate list (and nothing else moves).
        changed = changed_outside(quiet, shot, (box.left, box.top, box.right, box.bottom))
        type_keys(" ")
        time.sleep(1.0)
        after = value_of(edit)
        added = after[len(before):] if after.startswith(before) else after
        notes.append(f"{name} try {attempt}: keyboard layout {layout()}, box {box.left},{box.top},{box.right},{box.bottom}, "
                     f"before {before!r}, after {after!r}; windows that appeared while composing: {list(appeared.values())}")
        if "测试" in added:
            record(f"pinyin {name}", True, f"typed 'ceshi'+Space gave {added!r} (try {attempt})")
            near = changed is not None and abs(changed[0] - box.left) < 500 and -200 < changed[1] - box.bottom < 300 \
                and changed[3] - box.bottom < 500
            record(f"pinyin {name}: candidates show by the box", near,
                   f"box {box.left},{box.top},{box.right},{box.bottom}; screen changed outside it at {changed}")
            return
        if added.lower() == "ceshi" and attempt == 1:
            # English mode: clear what went in, Shift to Chinese, again.
            for _ in range(len(added)):
                tap(0x08)
            tap(0x10)
            continue
        record(f"pinyin {name}", False, f"typed 'ceshi'+Space gave {added!r} (try {attempt}); layout {layout()}")
        return


def over_main(app: App, hwnd: int) -> bool:
    """Whether `hwnd` lies above the main window in the z-order (higher in the list of top-level windows)."""
    seen, top = 0, user32.GetTopWindow(None)
    while top and seen < 2000:
        if top == hwnd:
            return True
        if top == app.hwnd:
            return False
        top, seen = user32.GetWindow(top, GW_HWNDNEXT), seen + 1
    return False


def lying_over(app: App) -> str:
    """The app's windows by title and the first windows from the top: what a click on the main window may land on."""
    titles = [window_title(h) for h in own_windows(app.proc.pid)]
    return f"the app's windows {titles}; from the top: {z_order(4)}"


def welcome(app: App) -> None:
    """A new PC: 欢迎使用 opens after 使用声明. It belongs to the main window (GW_OWNER), so raising the main window, as
    the checks do, leaves it in front of it; 开始使用 closes it. With 欢迎使用 still up, a click on the main window's
    tabs lands on its dimming (the first checks of 2.0's one-step dialogs failed there: 添加嘉宾 fits, run 48061597513)."""
    end, guide = time.time() + 10, 0
    while time.time() < end and not guide:
        guide = next((h for h in own_windows(app.proc.pid) if window_title(h).startswith("欢迎使用")), 0)
        time.sleep(0.3)
    if not guide:
        record("欢迎使用 follows 使用声明", False, f"no 欢迎使用 within 10 s; {lying_over(app)}")
        return
    time.sleep(1)
    owner = user32.GetWindow(guide, GW_OWNER) or 0
    app.front()
    time.sleep(0.5)
    over = over_main(app, guide)
    record("欢迎使用 belongs to the main window and stays over it when it is raised", owner == app.hwnd and over,
           f"owner {owner:#x}, main window {app.hwnd:#x}; over the main window after it was raised: {over}; "
           f"{window_info(guide)}")
    button = auto.ControlFromHandle(guide).ButtonControl(Name="开始使用", searchDepth=30)
    if not button.Exists(3, 0.3):
        record("开始使用 closes 欢迎使用", False, f"UIAutomation does not see 开始使用; {lying_over(app)}")
        user32.PostMessageW(guide, 0x0010, 0, 0)
        time.sleep(1)
        return
    click(*center(button))
    end, gone = time.time() + 5, False
    while time.time() < end and not gone:
        gone = not user32.IsWindowVisible(guide)
        time.sleep(0.3)
    record("开始使用 closes 欢迎使用", gone, f"欢迎使用 hidden {gone}; {lying_over(app)}")


def scale(app: App) -> None:
    hdc = user32.GetDC(0)
    system_dpi = gdi32.GetDeviceCaps(hdc, 88)  # LOGPIXELSX
    user32.ReleaseDC(0, hdc)
    monitor, work = work_area(app.hwnd)
    window_dpi = user32.GetDpiForWindow(app.hwnd)
    rect = rect_of(app.hwnd)
    record("scale 150 %", system_dpi == 144 and window_dpi == 144,
           f"system DPI {system_dpi}, main window DPI {window_dpi}, screen {monitor}, work area {work}")
    record("main window inside the work area", inside(rect, monitor), f"window {rect}, work area {work}")


def dialogs_fit(app: App, out: Path) -> None:
    # Each page as it looks at 150 %, for the pictures the player checks (黑名单's 游戏词 under its 标签, 记录).
    for tab in ("黑名单", "记录", "嘉宾", "设置"):
        if open_tab(app, tab):
            time.sleep(0.8)
            ImageGrab.grab(bbox=rect_of(app.hwnd), all_screens=True).save(out / f"page-{tab}.png")
    for tab, opener in DIALOGS:
        if not open_tab(app, tab):
            record(f"{opener} fits", False, f"tab {tab} not reachable; {lying_over(app)}")
            continue
        button = app.main.ButtonControl(Name=opener, searchDepth=30)
        if not button.Exists(2, 0.3):
            record(f"{opener} fits", False, f"UIAutomation does not see the button; {lying_over(app)}")
            continue
        before = set(own_windows(app.proc.pid))
        click(*center(button))
        end, opened = time.time() + 5, []
        while time.time() < end and not opened:
            opened = [h for h in own_windows(app.proc.pid) if h not in before]
            time.sleep(0.3)
        if not opened:
            record(f"{opener} fits", False, f"no dialog within 5 s; {lying_over(app)}")
            continue
        dialog = opened[0]
        time.sleep(0.8)
        rect = rect_of(dialog)
        _monitor, work = work_area(dialog)
        root = auto.ControlFromHandle(dialog)
        buttons = [(c.Name, c.BoundingRectangle) for c, _ in auto.WalkControl(root, maxDepth=30)
                   if c.ControlTypeName == "ButtonControl" and c.BoundingRectangle.width() > 0]
        # The foot's buttons must be in view; a scene list's rows may run under its own scrolled edge.
        foot = [(n, (b.left, b.top, b.right, b.bottom)) for n, b in buttons if n in FOOT]
        lowest = max(buttons, key=lambda nb: nb[1].bottom, default=None)
        picture = ImageGrab.grab(bbox=rect, all_screens=True)
        picture.save(out / f"fit-{opener}.png")
        if opener == "场景管理":
            try:
                lyre_plays(app, root, rect, out)
            except Exception as error:  # noqa: BLE001 - the fit check below still runs
                record("场景管理: 竖琴清风 plays in the preview", False, f"{type(error).__name__}: {error}")
        # What is drawn, not only what UIAutomation says: down the column through the foot button, where the card
        # ends. The dimmed backdrop is the colour at the dialog's left edge; a card cut by the window reaches its last row.
        column = foot[0][1][0] + (foot[0][1][2] - foot[0][1][0]) // 2 - rect[0] if foot else picture.width // 2
        runs = colour_runs(picture, column)
        backdrop = picture.getpixel((4, picture.height - 2))[:3]
        card_cut = not near(picture.getpixel((column, picture.height - 2))[:3], backdrop)
        # 场景管理 has no foot: it closes by its × and Esc.
        ok = inside(rect, work) and (bool(foot) or opener == "场景管理") and not card_cut
        record(f"{opener} fits at 150 %", ok, f"dialog {rect} ({rect[2] - rect[0]}x{rect[3] - rect[1]}), work area {work}, "
               f"card reaches the bottom edge {card_cut}; drawn down x={column + rect[0]}: {runs}; "
               f"UIAutomation's foot buttons {foot}; lowest of all: {lowest[0] if lowest else None!r} at "
               f"{lowest[1].bottom if lowest else None}")
        user32.PostMessageW(dialog, 0x0010, 0, 0)
        time.sleep(1)


def lyre_plays(app: App, root, rect, out: Path) -> None:
    """场景管理's preview: it opens on a scene's picture over the sample lobby (shot above), and 竖琴清风, the last
    scene, clicked in its list, is made and plays there (its log line, then a shot of the preview playing). WARP in
    this machine makes it slowly, so up to 90 s."""
    row = next((c for c, _ in auto.WalkControl(root, maxDepth=30) if "竖琴清风" in (c.Name or "")
                and c.BoundingRectangle.width() > 0), None)
    if row is None:
        record("场景管理: 竖琴清风 plays in the preview", False, "UIAutomation does not see its row")
        return
    start = len(app.log_text())
    click(*center(row))
    end, said = time.time() + 90, ""
    while time.time() < end:
        said = "\n".join(line for line in app.log_text()[start:].splitlines() if "Preview lyre" in line)
        if "playing, made" in said or "not played" in said:
            break
        time.sleep(1)
    time.sleep(2.5)
    ImageGrab.grab(bbox=rect, all_screens=True).save(out / "scenes-lyre-playing.png")
    record("场景管理: 竖琴清风 plays in the preview", "playing, made" in said, f"log: {said.strip()[-240:]!r}")


def pinyin_search(app: App, out: Path) -> None:
    if not open_tab(app, "黑名单"):
        record("pinyin 搜索", False, "tab 黑名单 not reachable")
        return
    found = edits(app.main)
    notes.append(f"edit boxes on 黑名单: {[(e.Name, str(e.BoundingRectangle)) for e in found]}")
    if not found:
        record("pinyin 搜索", False, "UIAutomation sees no text box on 黑名单")
        return
    pinyin_into(app, "搜索", found[0], out)
    tap(0x1B)  # Esc clears the search


def pinyin_dialog(app: App, out: Path) -> None:
    if not open_tab(app, "黑名单"):
        record("pinyin 添加", False, "tab 黑名单 not reachable")
        return
    button = app.main.ButtonControl(Name="添加", searchDepth=30)
    if not button.Exists(2, 0.3):
        record("pinyin 添加", False, "UIAutomation does not see 添加")
        return
    before = set(own_windows(app.proc.pid))
    click(*center(button))
    time.sleep(1.5)
    opened = [h for h in own_windows(app.proc.pid) if h not in before]
    if not opened:
        record("pinyin 添加", False, "no dialog")
        return
    found = edits(auto.ControlFromHandle(opened[0]))
    notes.append(f"edit boxes in 添加: {[(e.Name, str(e.BoundingRectangle)) for e in found]}")
    if not found:
        record("pinyin 添加", False, "UIAutomation sees no text box in 添加")
    else:
        pinyin_into(app, "添加", found[0], out)
    user32.PostMessageW(opened[0], 0x0010, 0, 0)
    time.sleep(1)


def guarded(step, *args) -> None:
    try:
        step(*args)
    except Exception as error:  # noqa: BLE001 - the report must still be written
        where = error.__traceback__
        while where and where.tb_next:
            where = where.tb_next
        record(f"{step.__name__} crashed", False, f"{error!r}"[:300] + (f" at line {where.tb_lineno}" if where else ""))


def main() -> int:
    exe, home, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    home.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    app = App(exe, home, out)
    try:
        if not app.find_main():
            record("main window shows", False, "not found within 60 s")
            return finish(app)
        record("main window shows", True, window_info(app.hwnd))
        time.sleep(3)
        agree(app)
        guarded(welcome, app)
        app.front()
        app.snapshot("start-150")
        guarded(scale, app)
        guarded(dialogs_fit, app, out)
        guarded(pinyin_search, app, out)
        guarded(pinyin_dialog, app, out)
        app.snapshot("end-150")
    finally:
        if app.proc.poll() is None:
            app.proc.kill()
    return finish(app)


if __name__ == "__main__":
    sys.exit(main())
