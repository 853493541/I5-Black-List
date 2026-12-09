r"""A picture of every screen and dialog of the app as the player sees it, for the player's own look (a pack, not a check).

    python -I every_ui.py <folder with the exe, onnxruntime.dll, models, assets> <exe name> <v1 data folder> <work> <out>

On a Windows runner at 1920x1080, the exe at 150 % (SLINT_SCALE_FACTOR; the checks at the screen's own 100 %),
each part in an APPDATA of its own:
  1 first open      a new PC: 使用声明 to agree to, 环境测试's card, 欢迎使用, then the empty pages
  2 no models       the exe alone (not unzipped whole): 环境测试 failing and the header's warning
  3 the app         v1.0.1's made-up folder (tools/ui_shots.py's, copied by the preview at its first start): every page
                    and 设置 section, the 检查 panel, every menu, dropdown, dialog and question, opened by real clicks
                    where UIAutomation puts the controls; each question is answered with its safe choice
  4 dark            the pages and a dialog with 主题 深色
  5 checks          the sample lobby full-screen and Alt+1: the corner card (基础模式), the marks and a 嘉宾's scene on
                    the game (完整模式), nobody listed, and 直播画面 as 直播姬 gets it (直播模式)
Pictures are named <number>_<part>_<what>.png; missed.txt says what could not be opened and why. Made-up names only
(ui_shots.py's and the sample lobby's). Silent.
"""

import ctypes
import json
import os
import re
import shutil
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ["SLINT_SCALE_FACTOR"] = "1.5"  # every app started below, as a 1080p screen at 150 %

import drive  # noqa: E402  (per-monitor DPI awareness, the helpers)
from drive import App, auto, center, click, key, own_windows, right_click, send, user32  # noqa: E402
from PIL import ImageGrab  # noqa: E402

OUT = Path(".")
taken: list[str] = []
missed: list[str] = []
part = ""
MIRROR = "模仿者小工具·直播画面"


def safe(text: str) -> str:
    return re.sub(r'[\\/:*?"<>|\s]+', "-", text).strip("-")[:60] or "window"


def save(picture, what: str) -> None:
    name = f"{len(taken) + 1:03d}_{part}_{safe(what)}"
    picture.save(OUT / f"{name}.png")
    taken.append(name)
    print(f"shot {name}", flush=True)


def miss(what: str, why: str) -> None:
    missed.append(f"{part} {what}: {why}")
    print(f"MISSED {part} {what}: {why}", flush=True)


def title(hwnd: int) -> str:
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(hwnd, buffer, 256)
    return buffer.value


def class_name(hwnd: int) -> str:
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buffer, 256)
    return buffer.value


def rect(hwnd: int) -> tuple[int, int, int, int]:
    r = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def client(hwnd: int):
    """The window's client area, as the player sees it on the screen (layered windows included)."""
    r = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(r))
    corner = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(corner))
    box = (corner.x, corner.y, corner.x + r.right, corner.y + r.bottom)
    return ImageGrab.grab(bbox=box, all_screens=True, include_layered_windows=True)


def shoot(hwnd: int, what: str, settle: float = 0.6) -> None:
    drive.move(2, 2)  # no hover on what is photographed
    time.sleep(settle)
    save(client(hwnd), what)


def screen(what: str) -> None:
    save(ImageGrab.grab(all_screens=True, include_layered_windows=True), what)


def dialogs_of(app: App) -> list[int]:
    """The app's visible windows besides the main one, 直播画面, the marks and the tray."""
    return [h for h in own_windows(app.proc.pid) if h != app.hwnd and title(h) != MIRROR
            and class_name(h) not in ("BlacklistDetectMarks", "BlacklistDetectTray")]


def new_window(app: App, before: set[int], budget: float = 5) -> int | None:
    end = time.time() + budget
    while time.time() < end:
        new = [h for h in dialogs_of(app) if h not in before]
        if new:
            time.sleep(1.0)  # drawn
            return new[0]
        time.sleep(0.3)
    return None


def close(hwnd: int) -> None:
    user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE: a dialog's ×
    end = time.time() + 5
    while time.time() < end and user32.IsWindowVisible(hwnd):
        time.sleep(0.3)


def close_all(app: App) -> None:
    for hwnd in dialogs_of(app):
        close(hwnd)
    escape()


def escape() -> None:
    send(key(0x1B), key(0x1B, True))
    time.sleep(0.4)


def button(root, name: str, wait: float = 2):
    control = root.ButtonControl(Name=name, searchDepth=30)
    return control if control.Exists(wait, 0.3) else None


def open_by(app: App, control, what: str | None, how: str = "click", keep: bool = False, shot: bool = True) -> int | None:
    """Clicks `control` and photographs the window it opens (named by `what`, or by the window's title). Closed after,
    unless `keep`."""
    if control is None:
        miss(what or "dialog", "its button is not there")
        return None
    before = set(dialogs_of(app))
    (right_click if how == "right" else click)(*center(control))
    hwnd = new_window(app, before)
    if hwnd is None:
        miss(what or "dialog", "no window opened")
        return None
    if shot:
        shoot(hwnd, what or title(hwnd))
    if not keep:
        close(hwnd)
    return hwnd


def answer(hwnd: int, *names: str) -> bool:
    """Clicks the first of `names` that the window has (a question's safe choice)."""
    root = auto.ControlFromHandle(hwnd)
    for name in names:
        found = button(root, name, 0.5)
        if found is not None:
            user32.SetForegroundWindow(hwnd)
            click(*center(found))
            time.sleep(0.8)
            return True
    close(hwnd)
    return False


def set_clipboard(text: str) -> None:
    kernel32 = ctypes.windll.kernel32
    kernel32.GlobalAlloc.restype = ctypes.c_void_p
    kernel32.GlobalLock.restype = ctypes.c_void_p
    kernel32.GlobalLock.argtypes = kernel32.GlobalUnlock.argtypes = [ctypes.c_void_p]
    user32.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]
    data = text.encode("utf-16-le") + b"\0\0"
    handle = kernel32.GlobalAlloc(0x0002, len(data))  # GMEM_MOVEABLE
    ctypes.memmove(kernel32.GlobalLock(handle), data, len(data))
    kernel32.GlobalUnlock(handle)
    for _ in range(10):
        if user32.OpenClipboard(None):
            break
        time.sleep(0.2)
    user32.EmptyClipboard()
    user32.SetClipboardData(13, handle)  # CF_UNICODETEXT
    user32.CloseClipboard()


def paste(text: str) -> None:
    set_clipboard(text)
    send(key(0x11), key(0x56), key(0x56, True), key(0x11, True))  # Ctrl+V
    time.sleep(0.8)


def select_all_delete() -> None:
    send(key(0x11), key(0x41), key(0x41, True), key(0x11, True), key(0x2E), key(0x2E, True))  # Ctrl+A, Delete
    time.sleep(0.5)


def guarded(step, *args) -> None:
    try:
        step(*args)
    except Exception as error:  # noqa: BLE001 - the other pictures are still taken
        miss(step.__name__, f"crashed: {error!r}"[:300])


# ---------------------------------------------------------------------------------------------------- the app's start


def start(exe: Path, home: Path, seed: Path | None = None, settings: dict | None = None) -> App:
    """The exe in an APPDATA of its own, from v1.0.1's made-up folder `seed` (copied by the preview at its first start)
    with `settings` laid over its settings.json; from nothing when `seed` is None."""
    shutil.rmtree(home, ignore_errors=True)
    home.mkdir(parents=True)
    if seed is not None:
        old = home / "BlackListDetect"
        shutil.copytree(seed, old)
        if settings:
            path = old / "settings.json"
            data = json.loads(path.read_text(encoding="utf-8"))
            data.update(settings)
            path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    env = dict(os.environ, APPDATA=str(home), LOCALAPPDATA=str(home), USERPROFILE=str(home), BLACKLIST_DETECT_SILENT="1")
    env.pop("BLACKLIST_DETECT_SOUND", None)
    app = App.__new__(App)
    app.home, app.out, app.data = home, OUT, home / drive.FOLDER
    app.log, app.main, app.hwnd = home / drive.FOLDER / "logs" / "app.log", None, 0
    app.proc = subprocess.Popen([str(exe)], env=env, cwd=str(home))
    return app


def main_window(app: App, budget: float = 60) -> bool:
    """The main window (its title carries the version), without waiting for 环境测试's card."""
    end = time.time() + budget
    while time.time() < end and app.proc.poll() is None:
        for hwnd in own_windows(app.proc.pid):
            try:
                control = auto.ControlFromHandle(hwnd)
                named = bool(control) and control.Name.startswith("模仿者小工具 ")
            except Exception:  # noqa: BLE001 - a window that closed while it was looked at
                continue
            if named:
                app.main, app.hwnd = control, hwnd
                user32.SetWindowPos(hwnd, 0, 40, 20, 0, 0, 0x0001 | 0x0004)  # SWP_NOSIZE | SWP_NOZORDER: above the taskbar
                return True
        time.sleep(0.5)
    return False


def stop(app: App) -> None:
    if app.proc.poll() is None:
        app.proc.kill()
        app.proc.wait(10)


def first_windows(app: App, budget: float, agree: bool = True) -> None:
    """Every window the app opens by itself as it starts (使用声明, 环境测试's card, 欢迎使用), each photographed as it
    comes; 使用声明 agreed to, 欢迎使用 and a finished card closed."""
    end, seen, card_shots = time.time() + budget, set(), 0
    while time.time() < end and app.proc.poll() is None:
        for hwnd in dialogs_of(app):
            root = auto.ControlFromHandle(hwnd)
            if button(root, "同意并继续", 0.2) is not None and hwnd not in seen:
                seen.add(hwnd)
                shoot(hwnd, "使用声明-第一次打开时")
                if agree:
                    answer(hwnd, "同意并继续")
            elif title(hwnd) == "模仿者小工具" and card_shots < 3:
                # 环境测试's card: as it runs, and as it ends (passed, or failed with 重试 / 关闭).
                card_shots += 1
                ended = button(root, "重试", 0.2) is not None or button(root, "关闭", 0.2) is not None
                shoot(hwnd, "环境测试-" + ("结果" if ended else f"进行中{card_shots}"), 0.3)
                if ended:
                    card_shots = 3
                time.sleep(2)
            elif button(root, "开始使用", 0.2) is not None and hwnd not in seen:
                seen.add(hwnd)
                shoot(hwnd, "欢迎使用")
                answer(hwnd, "开始使用")
                return
        time.sleep(0.4)


# ------------------------------------------------------------------------------------------------------- the parts


def first_open(folder: Path, exe: Path, work: Path) -> None:
    global part
    part = "1首次打开"
    app = start(exe, work / "first")
    try:
        if not main_window(app):
            miss("main window", "did not show within 60 s")
            return
        first_windows(app, 120)
        time.sleep(1)
        close_all(app)
        app.front()
        shoot(app.hwnd, "主窗口")
        for tab in ("黑名单", "嘉宾", "记录"):
            if drive.open_tab(app, tab):
                shoot(app.hwnd, f"{tab}-空")
            else:
                miss(f"{tab}-空", "tab not reachable")
    finally:
        stop(app)


def no_models(exe: Path, work: Path) -> None:
    """The exe alone in a folder: what a player sees who ran it from inside the zip or did not unzip it whole."""
    global part
    part = "2没有解压完整"
    alone = work / "alone"
    shutil.rmtree(alone, ignore_errors=True)
    alone.mkdir(parents=True)
    shutil.copy(exe, alone / exe.name)
    app = start(alone / exe.name, work / "alone-home")
    try:
        if not main_window(app):
            miss("main window", "did not show within 60 s")
            return
        first_windows(app, 40)
        time.sleep(2)
        app.front()
        shoot(app.hwnd, "主窗口-顶部提示")
    finally:
        stop(app)


def pages(app: App) -> None:
    for tab in ("黑名单", "嘉宾", "记录"):
        if drive.open_tab(app, tab):
            shoot(app.hwnd, tab)
        else:
            miss(tab, "tab not reachable")
    for section in ("常规", "帮助", "关于"):
        if drive.open_settings(app, section):
            shoot(app.hwnd, f"设置-{section}")
        else:
            miss(f"设置-{section}", "not reachable")


def header(app: App) -> None:
    app.front()
    if app.open_panel():
        shoot(app.hwnd, "检查面板")
        for info in ("显示说明", "直播模式说明"):
            app.front()
            app.open_panel()
            open_by(app, button(app.main, info), info)
        app.front()
        app.open_panel()
        hotkey = next((c for c, _ in auto.WalkControl(app.main, maxDepth=30)
                       if c.ControlTypeName == "ButtonControl" and c.Name == "快捷键"), None)
        if hotkey is not None:
            click(*center(hotkey))
            time.sleep(0.8)
            shoot(app.hwnd, "检查面板-改快捷键-等待按键")
            escape()
        else:
            miss("改快捷键", "no 快捷键 button")
    else:
        miss("检查面板", "the panel does not open")
    escape()
    app.front()
    name = button(app.main, "游戏名")
    if name is not None:
        click(*center(name))
        time.sleep(0.8)
        shoot(app.hwnd, "顶部-改游戏名")
        escape()
    else:
        miss("顶部-改游戏名", "no 游戏名 button")


def full_mode_question(app: App) -> None:
    """完整模式 not yet agreed to: the question; 保持基础模式 keeps it as it was."""
    app.front()
    choice = app.segment("", "完整模式")
    if choice is None:
        miss("开启完整模式", "UIAutomation does not see 完整模式")
        return
    hwnd = open_by(app, choice, "开启完整模式-询问", keep=True)
    if hwnd:
        answer(hwnd, "保持基础模式")
    escape()


def stream_mode(app: App) -> None:
    """直播模式 开启 in the panel: the panel with 直播姬's state, and 直播画面 itself (PrintWindow, wherever it sits)."""
    from stream import drawn

    app.front()
    choice = app.segment("", "开启")
    if choice is None:
        miss("直播模式", "UIAutomation does not see 开启")
        return
    click(*center(choice))
    time.sleep(2)
    for hwnd in dialogs_of(app):  # a first 开启 shows 直播模式说明
        answer(hwnd, "知道了")
    app.front()
    app.open_panel()
    shoot(app.hwnd, "检查面板-直播模式开启")
    mirror = next((h for h in own_windows(app.proc.pid) if title(h) == MIRROR), None)
    if mirror is None:
        miss("直播画面", "no window titled " + MIRROR)
    else:
        path = OUT / f"{len(taken) + 1:03d}_{part}_直播画面-没有检查时-空白.png"
        drawn(mirror, path)
        taken.append(path.stem)
    off = app.segment("", "关闭")
    if off is not None:
        click(*center(off))
        time.sleep(1)
    escape()


def list_page(app: App) -> None:
    if not drive.open_tab(app, "黑名单"):
        miss("黑名单", "tab not reachable")
        return
    add = button(app.main, "添加") or button(app.main, "add")
    open_by(app, add, "添加黑名单")
    open_by(app, button(app.main, "批量导入"), "批量导入")
    open_by(app, button(app.main, "游戏词"), "游戏词")
    rows = [c for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.ControlTypeName == "ListItemControl"]
    if rows:
        app.front()
        right_click(*center(rows[0]))
        time.sleep(0.8)
        shoot(app.hwnd, "黑名单-右键菜单")
        edit = button(app.main, "编辑")
        open_by(app, edit, "编辑黑名单")
        escape()
    else:
        miss("黑名单-右键菜单", "no rows")
    tag = button(app.main, "挂机")
    if tag is not None:
        app.front()
        right_click(*center(tag))
        time.sleep(0.8)
        shoot(app.hwnd, "黑名单-标签右键菜单")
        hwnd = open_by(app, button(app.main, "删除"), "删除标签-询问", keep=True)
        if hwnd:
            answer(hwnd, "取消")
        escape()
    else:
        miss("标签右键菜单", "no 挂机 tag")
    more = button(app.main, "more")
    if more is not None:
        app.front()
        click(*center(more))
        time.sleep(0.8)
        shoot(app.hwnd, "黑名单-更多菜单")
        hwnd = open_by(app, button(app.main, "清空黑名单"), "清空黑名单-询问", keep=True)
        if hwnd:
            answer(hwnd, "取消")
        escape()
    else:
        miss("黑名单-更多菜单", "no more button")
    eye = button(app.main, "隐藏名字")
    if eye is not None:
        click(*center(eye))
        time.sleep(0.8)
        shoot(app.hwnd, "黑名单-隐藏名字")
        back = button(app.main, "显示名字")
        if back is not None:
            click(*center(back))
            time.sleep(0.6)
    search = next((c for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.ControlTypeName == "EditControl"), None)
    if search is not None:
        click(*center(search))
        time.sleep(0.3)
        paste("找不到的名字")
        shoot(app.hwnd, "黑名单-搜索没有结果")
        select_all_delete()
        escape()


def list_questions(app: App) -> None:
    """添加 a name that is a 嘉宾: 移到黑名单 asks; 批量导入 with pasted lines and its 确认导入."""
    if not drive.open_tab(app, "黑名单"):
        return
    add = button(app.main, "添加") or button(app.main, "add")
    hwnd = open_by(app, add, "添加黑名单", keep=True, shot=False)
    if hwnd:
        user32.SetForegroundWindow(hwnd)
        field = next((c for c, _ in auto.WalkControl(auto.ControlFromHandle(hwnd), maxDepth=30)
                      if c.ControlTypeName == "EditControl"), None)
        if field is not None:
            click(*center(field))
        paste("心动小鹿")
        shoot(hwnd, "添加黑名单-填好")
        before = set(dialogs_of(app))
        send(key(0x0D), key(0x0D, True))  # Enter saves
        asked = new_window(app, before)
        if asked:
            shoot(asked, "移到黑名单-询问")
            answer(asked, "取消")
        else:
            miss("移到黑名单-询问", "no question after saving a 嘉宾's name")
        close_all(app)
    drive.open_tab(app, "黑名单")
    hwnd = open_by(app, button(app.main, "批量导入"), "批量导入", keep=True, shot=False)
    if hwnd:
        user32.SetForegroundWindow(hwnd)
        field = next((c for c, _ in auto.WalkControl(auto.ControlFromHandle(hwnd), maxDepth=30)
                      if c.ControlTypeName == "EditControl"), None)
        if field is not None:
            click(*center(field))
        paste("测试玩家甲 炸房，开局就退\n测试玩家乙 挂机不动\n测试玩家丙 场外报点\n示例坏人 又遇到了")
        time.sleep(1)
        shoot(hwnd, "批量导入-粘贴后")
        root = auto.ControlFromHandle(hwnd)
        go = next((c for c, _ in auto.WalkControl(root, maxDepth=30)
                   if c.ControlTypeName == "ButtonControl" and c.Name.startswith("导入")), None)
        if go is not None:
            before = set(dialogs_of(app))
            click(*center(go))
            confirm = new_window(app, before)
            if confirm:
                shoot(confirm, title(confirm) or "确认导入")
                answer(confirm, "返回")
        else:
            miss("确认导入", "no 导入 button")
        close_all(app)


def guests_page(app: App) -> None:
    if not drive.open_tab(app, "嘉宾"):
        miss("嘉宾", "tab not reachable")
        return
    for opener in ("添加嘉宾", "添加组合", "场景管理"):
        drive.open_tab(app, "嘉宾")
        open_by(app, button(app.main, opener), opener)
    rows = [c.Name for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.ControlTypeName == "ListItemControl"]
    menus, titles = set(), set()
    for name in rows:
        drive.open_tab(app, "嘉宾")
        row = app.main.ListItemControl(Name=name, searchDepth=30)
        if not row.Exists(2, 0.3):
            continue
        right_click(*center(row))
        time.sleep(0.8)
        items = tuple(c.Name for c, _ in auto.WalkControl(app.main, maxDepth=30)
                      if c.ControlTypeName == "ButtonControl" and c.Name in ("编辑", "复制名字", "删除", "移到黑名单", "编辑场景"))
        if items not in menus:
            menus.add(items)
            shoot(app.hwnd, f"嘉宾-右键菜单-{name}")
        edit = button(app.main, "编辑", 1) or button(app.main, "编辑场景", 0.5)
        if edit is None:
            escape()
            continue
        before = set(dialogs_of(app))
        click(*center(edit))
        hwnd = new_window(app, before)
        if hwnd:
            heading = title(hwnd)
            if heading not in titles:
                titles.add(heading)
                shoot(hwnd, f"{heading}-{name}")
            close(hwnd)
        escape()
    drive.open_tab(app, "嘉宾")
    more = button(app.main, "更多")
    if more is not None:
        click(*center(more))
        time.sleep(0.8)
        shoot(app.hwnd, "嘉宾-更多菜单")
        hwnd = open_by(app, button(app.main, "清空嘉宾列表"), "清空嘉宾-询问", keep=True)
        if hwnd:
            answer(hwnd, "取消")
        escape()
    else:
        miss("嘉宾-更多菜单", "no 更多 button")
    drive.open_tab(app, "嘉宾")
    search = app.main.EditControl(Name="搜索名字、昵称或原因", searchDepth=30)
    if search.Exists(2, 0.3):
        click(*center(search))
        paste("找不到的名字")
        shoot(app.hwnd, "嘉宾-搜索没有结果")
        select_all_delete()
        escape()


def history_page(app: App) -> None:
    if not drive.open_tab(app, "记录"):
        miss("记录", "tab not reachable")
        return
    seat = next((c for c, _ in auto.WalkControl(app.main, maxDepth=30)
                 if c.ControlTypeName == "ButtonControl" and c.Name == "路过的猫"), None)
    if seat is not None:
        right_click(*center(seat))
        time.sleep(0.8)
        shoot(app.hwnd, "记录-座位右键菜单")
        escape()
    else:
        miss("记录-座位右键菜单", "no seat 路过的猫")
    listed = next((c for c, _ in auto.WalkControl(app.main, maxDepth=30)
                   if c.ControlTypeName == "ButtonControl" and c.Name == "示例坏人"), None)
    if listed is not None:
        open_by(app, listed, "记录-点黑名单座位-编辑黑名单")
    more = button(app.main, "more")
    if more is not None:
        click(*center(more))
        time.sleep(0.8)
        shoot(app.hwnd, "记录-更多菜单")
        entry = next((c for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.Name == "清空记录"), None)
        hwnd = open_by(app, entry, "清空记录-询问", keep=True)
        if hwnd:
            answer(hwnd, "取消")
        escape()
    else:
        miss("记录-更多菜单", "no more button")


def settings_page(app: App) -> None:
    for section in ("常规", "帮助", "关于"):
        if not drive.open_settings(app, section):
            continue
        boxes = [c for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.ControlTypeName == "ComboBoxControl"]
        for index in range(len(boxes)):
            drive.open_settings(app, section)
            boxes = [c for c, _ in auto.WalkControl(app.main, maxDepth=30) if c.ControlTypeName == "ComboBoxControl"]
            if index >= len(boxes):
                break
            box = boxes[index]
            value = ""
            try:
                value = box.GetValuePattern().Value
            except Exception:  # noqa: BLE001
                pass
            click(*center(box))
            time.sleep(0.8)
            shoot(app.hwnd, f"设置-{section}-下拉{index + 1}-{value}")
            escape()
    if drive.open_settings(app, "关于"):
        open_by(app, button(app.main, "查看"), "使用声明-从关于打开")
        hwnd = open_by(app, button(app.main, "清空"), "清空数据-询问", keep=True)
        if hwnd:
            answer(hwnd, "取消")
    if drive.open_settings(app, "帮助"):
        go = button(app.main, "开始")
        if go is None:
            miss("环境测试", "no 开始 button")
            return
        before = set(dialogs_of(app))
        click(*center(go))
        card = new_window(app, before, 8)
        if card:
            shoot(card, "环境测试-从设置运行-进行中", 0.2)
        end, report = time.time() + 45, None
        while time.time() < end and report is None:
            for hwnd in dialogs_of(app):
                if button(auto.ControlFromHandle(hwnd), "导出日志", 0.2) is not None:
                    report = hwnd
            time.sleep(1)
        if report:
            shoot(report, "环境测试-报告")
            answer(report, "知道了")
        else:
            miss("环境测试-报告", "the report comes only after a passed test, whose 自动检查 needs a game screen; "
                                    "drawn in 2-渲染图/dialogs/flow.png")
        close_all(app)


def tray(app: App) -> None:
    icon = drive.tray_window(app)
    if not icon:
        miss("托盘菜单", "no tray window")
        return
    user32.PostMessageW(icon, drive.TRAY_CALLBACK, 200 | (200 << 16), 0x007B)  # WM_CONTEXTMENU at (200, 200)
    time.sleep(1.2)
    menu = user32.FindWindowW("#32768", None)
    if menu and user32.IsWindowVisible(menu):
        left, top, right, bottom = rect(menu)
        save(ImageGrab.grab(bbox=(left - 8, top - 8, right + 8, bottom + 8), all_screens=True), "托盘右键菜单")
    else:
        miss("托盘右键菜单", "no menu window")
    escape()
    escape()


def undo_bar(app: App) -> None:
    """A 黑名单 row deleted: the page's 撤销 bar (last: it takes a row)."""
    if not drive.open_tab(app, "黑名单"):
        return
    row = app.main.ListItemControl(Name="夜猫子", searchDepth=30)
    if not row.Exists(2, 0.3):
        miss("撤销", "no row 夜猫子")
        return
    right_click(*center(row))
    time.sleep(0.8)
    delete = button(app.main, "删除")
    if delete is None:
        miss("撤销", "no 删除 in the menu")
        escape()
        return
    click(*center(delete))
    time.sleep(0.5)
    shoot(app.hwnd, "黑名单-删除后撤销提示", 0.2)


def the_app(exe: Path, seed: Path, work: Path) -> None:
    global part
    part = "3主程序"
    # 完整模式 not yet agreed to, so its question shows; the rest as ui_shots.py seeds it.
    app = start(exe, work / "app", seed, {"consented": [], "safe_mode": True})
    try:
        if not main_window(app):
            miss("main window", "did not show within 60 s")
            return
        app.wait_card(60)
        time.sleep(2)
        close_all(app)
        app.front()
        for step in (pages, header, full_mode_question, stream_mode, list_page, guests_page, history_page,
                     settings_page, list_questions, tray, undo_bar):
            app.front()
            guarded(step, app)
            close_all(app)
    finally:
        stop(app)


def dark(exe: Path, seed: Path, work: Path) -> None:
    global part
    part = "4深色"
    app = start(exe, work / "dark", seed, {"appearance": "dark"})
    try:
        if not main_window(app):
            miss("main window", "did not show within 60 s")
            return
        app.wait_card(60)
        time.sleep(2)
        close_all(app)
        guarded(pages, app)
        app.front()
        if app.open_panel():
            shoot(app.hwnd, "检查面板")
        escape()
        drive.open_tab(app, "嘉宾")
        open_by(app, button(app.main, "添加嘉宾"), "添加嘉宾")
        drive.open_tab(app, "黑名单")
        open_by(app, button(app.main, "批量导入"), "批量导入")
    finally:
        stop(app)


def checks(folder: Path, exe: Path, work: Path) -> None:
    """Alt+1 over the sample lobby full-screen, as marks.py does it: what the player and 直播姬 see."""
    global part
    part = "5检查"
    # The game's real scale on this 100 % screen: at a forced 150 % the corner card runs off the bottom.
    os.environ.pop("SLINT_SCALE_FACTOR", None)
    from check_visible import App as Checker
    from check_visible import Lobby, press
    from stream import drawn

    original = subprocess.Popen

    def checker(name: str, settings: dict, listed: bool) -> Checker:
        def popen_with_lists(*args, **kwargs):  # noqa: ANN002, ANN003
            path = work / name / drive.FOLDER / "settings.json"
            data = json.loads(path.read_text(encoding="utf-8"))
            data.update(settings)
            path.write_text(json.dumps(data), encoding="utf-8")
            if listed:
                (path.parent / "blacklist.json").write_text(json.dumps(
                    {"entries": [{"name": "示例坏人", "reason": "开局就退", "tags": ["炸房"]}]}, ensure_ascii=False),
                    encoding="utf-8")
                (path.parent / "likes.json").write_text(json.dumps(
                    {"likes": [{"name": "心动小鹿", "nickname": "小鹿", "reason": ""}], "combos": []},
                    ensure_ascii=False), encoding="utf-8")
            return original(*args, **kwargs)

        subprocess.Popen = popen_with_lists
        try:
            return Checker(exe, work / name)
        finally:
            subprocess.Popen = original

    lobby = Lobby()
    notepad = subprocess.Popen(["notepad.exe"])
    cases = (
        ("基础模式", {"safe_mode": True}, True, (0.3, 1.5, 4.0)),
        ("完整模式", {"safe_mode": False}, True, (0.3, 1.5, 4.0, 8.0)),
        ("没有黑名单", {"safe_mode": True}, False, (0.3, 2.0)),
        ("直播模式", {"safe_mode": False, "stream_mode": "on", "stream_guided": True}, True, (0.3, 2.0)),
    )
    try:
        for case, settings, listed, after in cases:
            try:
                app = checker(case, settings, listed)
            except Exception as error:  # noqa: BLE001
                miss(case, f"did not start: {error!r}")
                continue
            try:
                if app.wait(r"Hotkeys registered", 40, lobby) is None:
                    miss(case, "hotkeys not registered within 40 s")
                    continue
                lobby.pump(2.0)
                for hwnd in drive.own_windows(app.proc.pid):  # the main window only: 直播画面 stays for 直播姬
                    if title(hwnd).startswith("模仿者小工具 "):
                        user32.ShowWindow(hwnd, 6)
                lobby.tk.attributes("-topmost", True)
                lobby.pump(1.0)
                begun = press(app, lobby, notepad)
                at = time.time()
                for seconds in after[:1]:
                    lobby.pump(max(0.0, seconds - (time.time() - at)))
                    screen(f"{case}-按下快捷键后")
                shown = app.wait(r"Check 1 shown[^\n]*", 120, lobby, begun)
                if shown is None:
                    miss(case, "no 'Check 1 shown' within 120 s: " + app.text()[begun:].strip()[-200:])
                    continue
                at = time.time()
                for seconds in after[1:]:
                    lobby.pump(max(0.0, seconds - (time.time() - at)))
                    screen(f"{case}-结果-{seconds:g}秒")
                if case == "直播模式":
                    mirror = next((h for h in drive.own_windows(app.proc.pid) if title(h) == MIRROR), None)
                    if mirror is None:
                        miss("直播画面", "no window titled " + MIRROR)
                    else:
                        user32.ShowWindow(mirror, 4)  # SW_SHOWNOACTIVATE, in case it was minimised
                        path = OUT / f"{len(taken) + 1:03d}_{part}_直播画面-直播姬看到的.png"
                        drawn(mirror, path)
                        taken.append(path.stem)
            finally:
                app.stop()
                lobby.pump(1.0)
    finally:
        notepad.kill()
        lobby.tk.destroy()


def main() -> int:
    global OUT
    folder, exe_name, seed, work, OUT = (Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4]),
                                         Path(sys.argv[5]))
    OUT.mkdir(parents=True, exist_ok=True)
    exe = folder / f"{exe_name}.exe"
    seed = seed / "BlackListDetect"
    print(f"Screen {user32.GetSystemMetrics(0)}x{user32.GetSystemMetrics(1)}; seed {seed} {seed.is_dir()}", flush=True)
    for step, args in ((first_open, (folder, exe, work)), (no_models, (exe, work)), (the_app, (exe, seed, work)),
                       (dark, (exe, seed, work)), (checks, (folder, exe, work))):
        guarded(step, *args)
    print(f"{len(taken)} pictures; not taken: {missed}")
    (OUT / "missed.txt").write_text("\n".join(missed), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
