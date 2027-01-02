"""Real input on the built app (Windows only): starts the exe in a data folder of its own, then clicks the main
window's buttons with SendInput at the screen positions UIAutomation gives, changes 显示 and 方式, opens and closes one
dialog, adds, imports and uploads in the other dialogs to the end, presses the 检查 hotkey, and in a data folder of its own
empties everything with 清空数据. Each step is asserted through settings.json, the app's log, its windows or a
picture of the window; the evidence (windows under each click, styles, z-order, whether the UI thread answers) goes
to a report. Silent: BLACKLIST_DETECT_SILENT=1.

    python drive.py <exe> <empty folder for APPDATA> <report folder> [--bare]

The exe must be built with the `a11y` feature, so UIAutomation sees its controls. --bare is for an exe as shipped
(no UIAutomation tree): only whether clicks on a grid over the window reach it, whether its thread answers, and
whether the hotkey starts a check (the log line, or a corner card opening).
"""

import ctypes
import json
import math
import os
import re
import subprocess
import sys
import time
import traceback
import wave
from array import array
from ctypes import wintypes
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # the runner's console is cp1252
ctypes.windll.shcore.SetProcessDpiAwareness(2)  # per-monitor: UIA bounds and SendInput in the same physical pixels

import uiautomation as auto  # noqa: E402
from PIL import ImageChops, ImageGrab  # noqa: E402

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32


def _while_there(call, gone):  # noqa: ANN001, ANN202
    """`call`, and `gone` once what it asks about has left the page (UIA_E_ELEMENTNOTAVAILABLE): 撤销 and toasts go by
    themselves, also in the middle of a look for them."""
    def asked(*args, **kwargs):  # noqa: ANN002, ANN003, ANN202
        try:
            return call(*args, **kwargs)
        except Exception as error:  # noqa: BLE001 - comtypes' COMError
            if getattr(error, "hresult", None) != -2147220991:
                raise
        return gone
    return asked


for _name, _gone in (("GetFirstChildControl", None), ("GetNextSiblingControl", None), ("_CompareFunction", False)):
    setattr(auto.Control, _name, _while_there(getattr(auto.Control, _name), _gone))
# 64-bit handles and pointers: ctypes would cut them to an int.
kernel32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
kernel32.GlobalAlloc.restype = ctypes.c_void_p
user32.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]
user32.SetClipboardData.restype = ctypes.c_void_p
user32.WindowFromPoint.argtypes = [wintypes.POINT]
user32.WindowFromPoint.restype = wintypes.HWND
user32.GetAncestor.restype = wintypes.HWND
user32.GetWindowLongPtrW.restype = ctypes.c_ssize_t
user32.GetWindow.restype = wintypes.HWND
user32.SendMessageTimeoutW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM, wintypes.UINT,
                                       wintypes.UINT, ctypes.POINTER(ctypes.c_size_t)]

FOLDER = "BlackListDetect-RustPreview"
# The title bar's own buttons and what would end the run or close the window under test.
SKIP = {"退出", "清空数据", "清空", "导出", "隐藏名字", "显示名字", "名字", "最近遇到", "最小化", "关闭", "Minimize", "Maximize", "Restore", "Close", "还原", "最大化"}
# In the 检查 panel, which any click outside it folds away: tested on their own, the panel opened first.
PANEL = {"显示说明", "直播模式说明", "快捷键"}
# The 检查 pill: its idle words, or a failed check's problem in their place (shell::show_problem).
PILL = ("手动检查", "自动检查", "识别还没准备好", "截屏失败", "检查失败", "请先把压缩包")  # the last: no models beside the exe (startup.rs)
# A scene's play buttons: by their words, or by their icon's name (IconButton is named by its icon).
PLAY = ("播放", "预览", "试听", "play", "preview")
# Clicks that do nothing by design (v1.0.1 the same): a 记录 seat on neither list.
NO_EFFECT = {"标签", "原因", "20:30"}  # columns that do not sort; 记录's newest check, already the one shown
SEGMENTS = {"基础模式", "完整模式", "自动", "手动", "关闭", "开启"}
GW_HWNDNEXT, GA_ROOT, GW_OWNER = 2, 2, 4
WS_EX = {0x8: "TOPMOST", 0x20: "TRANSPARENT", 0x80: "TOOLWINDOW", 0x80000: "LAYERED", 0x8000000: "NOACTIVATE",
         0x200000: "NOREDIRECTIONBITMAP"}

# Features the Rust app does not have yet (docs/dev/handoff-2026-11-25, its open list): their step still runs and
# shows in the report as a known gap, but does not fail the run. One that passes is said so, to be taken off here.
KNOWN_GAPS: dict[str, str] = {}

results: list[tuple[str, bool, str]] = []
notes: list[str] = []


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class _U(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT), ("pad", ctypes.c_byte * 32)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


def send(*inputs: INPUT) -> None:
    array = (INPUT * len(inputs))(*inputs)
    sent = user32.SendInput(len(inputs), array, ctypes.sizeof(INPUT))
    if sent != len(inputs):
        notes.append(f"SendInput sent {sent} of {len(inputs)} (error {ctypes.GetLastError()})")


def mouse(flags: int, x: int = 0, y: int = 0) -> INPUT:
    return INPUT(0, _U(mi=MOUSEINPUT(x, y, 0, flags, 0, 0)))


def key(vk: int, up: bool = False) -> INPUT:
    return INPUT(1, _U(ki=KEYBDINPUT(vk, 0, 2 if up else 0, 0, 0)))


def move(x: int, y: int) -> None:
    left, top = user32.GetSystemMetrics(76), user32.GetSystemMetrics(77)
    width, height = user32.GetSystemMetrics(78), user32.GetSystemMetrics(79)
    nx = int((x - left) * 65535 / max(width - 1, 1))
    ny = int((y - top) * 65535 / max(height - 1, 1))
    send(mouse(0x0001 | 0x8000 | 0x4000, nx, ny))  # MOVE | ABSOLUTE | VIRTUALDESK


def click(x: int, y: int) -> None:
    move(x, y)
    time.sleep(0.05)
    send(mouse(0x0002), mouse(0x0004))  # LEFTDOWN, LEFTUP


def right_click(x: int, y: int) -> None:
    move(x, y)
    time.sleep(0.05)
    send(mouse(0x0008), mouse(0x0010))  # RIGHTDOWN, RIGHTUP


def clipboard() -> str:
    """The clipboard's text (CF_UNICODETEXT), "" when none."""
    kernel32 = ctypes.windll.kernel32
    kernel32.GlobalLock.restype = ctypes.c_void_p
    user32.GetClipboardData.restype = ctypes.c_void_p
    if not user32.OpenClipboard(None):
        return ""
    try:
        handle = user32.GetClipboardData(13)
        pointer = kernel32.GlobalLock(ctypes.c_void_p(handle)) if handle else None
        if not pointer:
            return ""
        try:
            return ctypes.wstring_at(pointer)
        finally:
            kernel32.GlobalUnlock(ctypes.c_void_p(handle))
    finally:
        user32.CloseClipboard()


def set_clipboard(text: str) -> bool:
    """`text` on the clipboard, as another program's 复制 leaves it; whether it is there. Another program may hold the
    clipboard for a moment."""
    data = (text + "\0").encode("utf-16-le")
    kernel32.GlobalLock.restype = ctypes.c_void_p
    end = time.time() + 5
    while time.time() < end and clipboard() != text:
        if user32.OpenClipboard(None):
            try:
                user32.EmptyClipboard()
                handle = kernel32.GlobalAlloc(0x0002, len(data))  # GMEM_MOVEABLE
                pointer = kernel32.GlobalLock(ctypes.c_void_p(handle))
                ctypes.memmove(ctypes.c_void_p(pointer), data, len(data))
                kernel32.GlobalUnlock(ctypes.c_void_p(handle))
                user32.SetClipboardData(13, handle)  # CF_UNICODETEXT; the clipboard owns the memory now
            finally:
                user32.CloseClipboard()
        time.sleep(0.2)
    return clipboard() == text


def chord(*vks: int) -> None:
    """Keys held down in order and let go in reverse (Ctrl, then V), with their scan codes as a keyboard sends them."""
    keys = [(vk, user32.MapVirtualKeyW(vk, 0)) for vk in vks]
    down = [INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 0, 0, 0))) for vk, scan in keys]
    send(*down, *[INPUT(1, _U(ki=KEYBDINPUT(vk, scan, 2, 0, 0))) for vk, scan in reversed(keys)])
    time.sleep(0.3)


def window_info(hwnd: int) -> str:
    title = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(hwnd, title, 256)
    klass = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, klass, 256)
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    ex = user32.GetWindowLongPtrW(hwnd, -20)
    style = user32.GetWindowLongPtrW(hwnd, -16)
    flags = "|".join(name for bit, name in WS_EX.items() if ex & bit) or "-"
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    visible = "visible" if user32.IsWindowVisible(hwnd) else "hidden"
    enabled = "" if user32.IsWindowEnabled(hwnd) else " DISABLED"
    return (f"hwnd {hwnd:#x} pid {pid.value} class {klass.value!r} title {title.value!r} "
            f"rect ({rect.left},{rect.top},{rect.right},{rect.bottom}) style {style & 0xffffffff:#010x} "
            f"exstyle {ex & 0xffffffff:#010x} [{flags}] {visible}{enabled}")


def window_title(hwnd: int) -> str:
    title = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(hwnd, title, 256)
    return title.value


def own_windows(pid: int) -> list[int]:
    """The app's windows a player can see. winit's 16x16 one, through which the app's threads call its window thread, is
    visible too but left out: close_extra closed it, and from then on no new dialog answered UIAutomation and 退出 did
    nothing (rust-input 53237514119)."""
    found: list[int] = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def each(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            kind = ctypes.create_unicode_buffer(64)
            user32.GetClassNameW(hwnd, kind, 64)
            if kind.value != "Winit Thread Event Target":
                found.append(hwnd)
        return True

    user32.EnumWindows(proc(each), 0)
    return found


def z_order(limit: int = 12) -> list[str]:
    """The visible top-level windows from the top, the first ones: what lies over the main window."""
    lines, hwnd = [], user32.GetTopWindow(None)
    while hwnd and len(lines) < limit:
        if user32.IsWindowVisible(hwnd):
            lines.append(window_info(hwnd))
        hwnd = user32.GetWindow(hwnd, GW_HWNDNEXT)
    return lines


def answers(hwnd: int) -> bool:
    """Whether the window's thread handles a message within 2 s."""
    out = ctypes.c_size_t()
    return bool(user32.SendMessageTimeoutW(hwnd, 0, 0, 0, 0x0002, 2000, ctypes.byref(out)))  # WM_NULL, ABORTIFHUNG


def grab(hwnd: int):
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    return ImageGrab.grab(bbox=(rect.left, rect.top, rect.right, rect.bottom), all_screens=True)


def differs(a, b) -> bool:
    if a.size != b.size:
        return True
    return ImageChops.difference(a.convert("RGB"), b.convert("RGB")).getbbox() is not None


def center(control) -> tuple[int, int]:
    r = control.BoundingRectangle
    return (r.left + r.right) // 2, (r.top + r.bottom) // 2


def record(name: str, ok: bool, detail: str) -> None:
    results.append((name, ok, detail))
    print(("PASS " if ok else "FAIL ") + name + ": " + detail, flush=True)


class App:
    def __init__(self, exe: str, home: Path, out: Path):
        self.home, self.out = home, out
        self.data = home / FOLDER
        env = dict(os.environ, APPDATA=str(home), LOCALAPPDATA=str(home), USERPROFILE=str(home),
                   BLACKLIST_DETECT_SILENT="1")
        env.pop("BLACKLIST_DETECT_SOUND", None)
        # The folders a user's own has: without them Windows' file window opens on "Location is not available".
        for known in ("Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"):
            (home / known).mkdir(parents=True, exist_ok=True)
        # A v1.0.1 folder with one made-up name: the preview copies it at its first start, so the pages have rows.
        old = home / "BlackListDetect"
        old.mkdir(parents=True, exist_ok=True)
        (old / "blacklist.json").write_text(
            json.dumps({"entries": [{"name": "示例坏人", "reason": "", "tags": ["挂机"]},
                                    {"name": "测试甲", "reason": "", "tags": []}]}, ensure_ascii=False), encoding="utf-8")
        # 心动小鹿 a 嘉宾, so its seat in 记录 opens the 嘉宾 dialog; 心动星星 stays on neither list (its click does nothing).
        (old / "likes.json").write_text(json.dumps({"likes": [{"name": "心动小鹿", "nickname": "", "reason": ""},
                                                             {"name": "心动星星", "nickname": "", "reason": ""}], "combos": []},
                                                   ensure_ascii=False), encoding="utf-8")
        # One made-up check in 记录, so its day, time and seat rows are there to click.
        seats = [{"seat": i + 1, "name": name, "unclear": False} for i, name in enumerate(["示例坏人", "心动小鹿", "心动星星"])]
        (old / "history.json").write_text(json.dumps(
            {"scans": [{"at": "2026-11-18T20:30:00+08:00", "elapsed": 1.2, "names": seats},
                       {"at": "2026-11-18T19:00:00+08:00", "elapsed": 1.1,
                        "names": seats + [{"seat": 4, "name": "测试甲", "unclear": False}]}]}, ensure_ascii=False), encoding="utf-8")
        self.proc = subprocess.Popen([exe], env=env, cwd=str(home))
        self.log = self.data / "logs" / "app.log"
        self.main = None
        self.hwnd = 0

    def log_text(self) -> str:
        try:
            return self.log.read_text(encoding="utf-8", errors="replace")
        except OSError:
            return ""

    def list_file(self) -> str:
        try:
            return (self.data / "blacklist.json").read_text(encoding="utf-8")
        except OSError:
            return ""

    def settings(self) -> dict:
        try:
            return json.loads((self.data / "settings.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}

    def find_main(self, budget: float = 60) -> bool:
        end = time.time() + budget
        while time.time() < end:
            if self.proc.poll() is not None:
                notes.append(f"the app exited with {self.proc.returncode}")
                return False
            for hwnd in own_windows(self.proc.pid):
                # The main window's title carries the version ("模仿者小工具 2.0.0"); 环境测试's card on the first open is
                # titled "模仿者小工具" alone and closes by itself, so it is never taken for the main window.
                try:
                    control = auto.ControlFromHandle(hwnd)
                    named = bool(control) and control.Name.startswith("模仿者小工具 ")
                except Exception:  # noqa: BLE001 - a window that closed while it was looked at (the card fading)
                    continue
                if named:
                    self.main, self.hwnd = control, hwnd
                    self.wait_card(min(30.0, max(end - time.time(), 0.0)))
                    return True
            time.sleep(1)
        return False

    def wait_card(self, budget: float) -> None:
        """Lets 环境测试's card (the first open, or the first after an update) finish and fade before the app is driven."""
        end = time.time() + budget
        while time.time() < end:
            if not any(window_title(h) == "模仿者小工具" for h in own_windows(self.proc.pid)):
                return
            time.sleep(0.5)

    def wait_log(self, text: str, start: int, budget: float) -> bool:
        end = time.time() + budget
        while time.time() < end:
            if text in self.log_text()[start:]:
                return True
            time.sleep(0.5)
        return False

    def under(self, x: int, y: int) -> str:
        hit = user32.WindowFromPoint(wintypes.POINT(x, y))
        root = user32.GetAncestor(hit, GA_ROOT) if hit else 0
        if root == self.hwnd:
            return "main window"
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(root, ctypes.byref(pid))
        if root and pid.value == self.proc.pid:
            return "app window: " + window_info(root)
        return "OTHER: " + (window_info(root) if root else "none")

    def close_extra(self, before: set[int]) -> int:
        """Closes the windows a click opened (a dialog), and says how many there were."""
        extra = [h for h in own_windows(self.proc.pid) if h not in before and h != self.hwnd]
        for hwnd in extra:
            user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE
        if extra:
            time.sleep(1)
        return len(extra)

    def front(self) -> None:
        """The main window restored and in front (a click may have hidden or minimized it)."""
        user32.ShowWindow(self.hwnd, 9)  # SW_RESTORE
        user32.SetForegroundWindow(self.hwnd)
        time.sleep(0.3)

    def open_panel(self) -> bool:
        """The 检查 panel under the header's pill (手动检查 / 自动检查中), where 显示 and 方式 are."""
        shown = lambda wait: self.main.TabItemControl(Name="完整模式", searchDepth=30).Exists(wait, 0.3)
        if shown(2):
            return True
        # The pill opens and folds the panel: click it, and once more if the panel is still not there (a click
        # that landed while the tree was being built folded a panel that was open).
        for _ in range(2):
            pill = next((c for c, _d in auto.WalkControl(self.main, maxDepth=30)
                         if c.ControlTypeName == "ButtonControl" and c.Name.startswith(PILL)), None)
            if pill is None:
                notes.append("no 检查 pill seen")
                return False
            click(*center(pill))
            if shown(3):
                return True
        return False

    def segment(self, group: str, label: str):
        self.open_panel()
        panel = self.main
        control = panel.TabItemControl(Name=label, searchDepth=30)
        return control if control.Exists(3, 0.5) else None

    def snapshot(self, name: str) -> None:
        try:
            grab(self.hwnd).save(self.out / f"{name}.png")
        except OSError as error:
            notes.append(f"screenshot {name}: {error}")


def evidence(app: App, title: str) -> None:
    notes.append(f"--- {title}")
    notes.append(f"main window: {window_info(app.hwnd)}")
    notes.append(f"main window thread answers WM_NULL within 2 s: {answers(app.hwnd)}; "
                 f"IsHungAppWindow: {bool(user32.IsHungAppWindow(app.hwnd))}")
    notes.append(f"foreground: {window_info(user32.GetForegroundWindow())}")
    for hwnd in own_windows(app.proc.pid):
        notes.append(f"app window: {window_info(hwnd)}")
    notes.append("z-order from the top:")
    notes.extend("  " + line for line in z_order())


def agree(app: App) -> None:
    """A new data folder: 使用声明 opens over the window at start, and 同意并继续 lets checks run."""
    button, dialog = None, 0
    for hwnd in own_windows(app.proc.pid):
        if hwnd == app.hwnd:
            continue
        found = auto.ControlFromHandle(hwnd).ButtonControl(Name="同意并继续", searchDepth=30)
        if found.Exists(1, 0.3):
            button, dialog = found, hwnd
            break
    if button is None:
        seen = [window_info(h) for h in own_windows(app.proc.pid) if h != app.hwnd]
        record("使用声明 opens at the first start", False, f"no window with 同意并继续; the app's other windows: {seen}")
        return
    x, y = center(button)
    where_before = app.under(x, y)  # a 使用声明 behind the main window is one the player cannot answer
    user32.SetForegroundWindow(dialog)
    time.sleep(0.4)
    where = app.under(x, y)
    start = len(app.log_text())
    click(x, y)
    end, agreed = time.time() + 5, None
    while time.time() < end and agreed is not True:
        agreed = app.settings().get("disclaimer_accepted")
        time.sleep(0.3)
    on_top = where_before.startswith("app window")
    record("使用声明 opens over the main window", on_top, f"under its button before any raise: {where_before}")
    record("使用声明 opens at the first start and 同意并继续 is saved", agreed is True,
           f"disclaimer_accepted={agreed!r}; under the button at first: {where_before}; after raising it: {where}; "
           f"log: {app.log_text()[start:].strip()[-200:]!r}")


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


def stays_over(app: App, hwnd: int, name: str) -> None:
    """A first-start window belongs to the main window (its owner) and stays in front of it when the main window is
    raised, as ui_kit.Modal(parent) did in v1.0.1."""
    owner = user32.GetWindow(hwnd, GW_OWNER) or 0
    app.front()
    time.sleep(0.4)
    over = over_main(app, hwnd)
    record(f"{name} belongs to the main window and stays over it when it is raised", owner == app.hwnd and over,
           f"owner {owner:#x}, main window {app.hwnd:#x}; over the main window after it was raised: {over}; "
           f"{window_info(hwnd)}")


def first_start(app: App, budget: float = 40, guide: bool = True) -> None:
    """A new PC after 使用声明 (or the first start after an update, `guide` False: no 欢迎使用 then), answered as a player
    answers it: 环境测试's card, then 欢迎使用. Each lies over the main window and belongs to it, so raising the main window
    leaves it in front, and a click on the main window lands on it until it is answered (since 2.0's dialogs open in one step they really are the main window's: before, every check
    after this one missed, run 48370540822). The card fades by itself when the test passes and waits for 关闭 when it
    fails (wiring/envrun.rs); 开始使用 closes 欢迎使用."""
    start, card_seen, guide_seen = time.time(), False, False
    end = start + budget
    while time.time() < end:
        others = [h for h in own_windows(app.proc.pid) if h != app.hwnd]
        card = next((h for h in others if window_title(h) == "模仿者小工具"), 0)
        welcome = next((h for h in others if window_title(h).startswith("欢迎使用")), 0)
        if welcome:
            time.sleep(0.6)
            if not guide_seen:
                guide_seen = True
                stays_over(app, welcome, "欢迎使用")
            button = auto.ControlFromHandle(welcome).ButtonControl(Name="开始使用", searchDepth=30)
            if not button.Exists(3, 0.3):
                record("开始使用 closes 欢迎使用", False, f"UIAutomation does not see 开始使用; {lying_over(app)}")
                user32.PostMessageW(welcome, 0x0010, 0, 0)
                time.sleep(1)
                return
            click(*center(button))
            gone_by = time.time() + 5
            while time.time() < gone_by and user32.IsWindowVisible(welcome):
                time.sleep(0.3)
            gone = not user32.IsWindowVisible(welcome)
            record("开始使用 closes 欢迎使用", gone, f"欢迎使用 hidden {gone}; {lying_over(app)}")
            return
        if card:
            if not card_seen:
                card_seen = True
                time.sleep(0.6)
                stays_over(app, card, "环境测试's first-start card")
            button = auto.ControlFromHandle(card).ButtonControl(Name="关闭", searchDepth=30)
            if button.Exists(0.5, 0.2):
                click(*center(button))
                time.sleep(1)
                notes.append(f"环境测试's first-start card: 关闭 clicked; card shown {bool(user32.IsWindowVisible(card))}")
        elif not guide and (card_seen or time.time() > start + 10):
            return
        time.sleep(0.3)
    if guide:
        record("欢迎使用 follows 使用声明 and 环境测试", False,
               f"no 欢迎使用 within {budget:.0f} s; 环境测试's card seen {card_seen}; {lying_over(app)}")
    else:
        record("环境测试's card goes after the first start", False, f"still shown after {budget:.0f} s; {lying_over(app)}")


# The windows a choice opens on its way, as in v1.0.1: 完整模式 asks first (开启完整模式 says yes), and 直播模式's first
# 开启 shows 直播模式说明 (知道了 closes it).
FOLLOW_UPS = ("开启完整模式", "知道了")


def answer_follow_up(app: App, before: set[int]) -> str:
    """Clicks the yes of a window the choice opened, and says which it was ("" for none)."""
    for hwnd in own_windows(app.proc.pid):
        if hwnd in before or hwnd == app.hwnd:
            continue
        for name in FOLLOW_UPS:
            button = auto.ControlFromHandle(hwnd).ButtonControl(Name=name, searchDepth=30)
            if button.Exists(0.3, 0.1):
                user32.SetForegroundWindow(hwnd)
                click(*center(button))
                return name
    return ""


def change_segment(app: App, label: str, key_name: str, wanted) -> None:
    control = app.segment("", label)
    if control is None:
        record(f"{key_name} -> {label}", False, "UIAutomation does not see the option")
        return
    x, y = center(control)
    where = app.under(x, y)
    move(x, y)
    time.sleep(0.4)
    windows = set(own_windows(app.proc.pid))
    before = grab(app.hwnd)
    click(x, y)
    end = time.time() + 5
    saved, answered = None, ""
    while time.time() < end:
        saved = app.settings().get(key_name)
        if saved == wanted:
            break
        answered = answered or answer_follow_up(app, windows)
        time.sleep(0.3)
    # 直播模式 on the first time opens 直播模式说明 after the save (as v1.0.1 does): read, then closed.
    time.sleep(0.5)
    answered = answered or answer_follow_up(app, windows)
    if answered:
        time.sleep(0.5)
        notes.append(f"{key_name} -> {label}: answered {answered}")
    shown = differs(before, grab(app.hwnd))
    ok = saved == wanted and shown
    record(f"{key_name} -> {label}", ok, f"settings.json {key_name}={saved!r} (want {wanted!r}); "
           f"window redrawn: {shown}; under the click: {where}")


def click_pages(app: App) -> None:
    """Each page tab of the header in turn, and every button on it."""
    tabs = [c.Name for c, _ in auto.WalkControl(app.main, maxDepth=30)
            if c.ControlTypeName == "TabItemControl" and c.Name not in SEGMENTS and c.Name]
    notes.append(f"page tabs seen by UIAutomation: {tabs}")
    tabs = list(dict.fromkeys(tabs))
    for name in tabs[1:] + tabs[:1]:  # the page shown at start last, so each click changes the page
        app.front()
        tab = app.main.TabItemControl(Name=name, searchDepth=30)
        if not tab.Exists(2, 0.3):
            record(f"tab {name!r}", False, "gone")
            continue
        before = grab(app.hwnd)
        click(*center(tab))
        time.sleep(1)
        record(f"tab {name!r}", differs(before, grab(app.hwnd)), "page shown")
        app.snapshot(f"page-{len(results)}")
        click_buttons(app, name)


def click_buttons(app: App, page: str = "") -> None:
    buttons = []
    for control, _depth in auto.WalkControl(app.main, maxDepth=30):
        # The 检查 pill opens the panel over the page (its own checks cover it): clicked here it left the panel open,
        # and the next page or menu could not be reached.
        pill = control.Name.startswith(PILL)
        if control.ControlTypeName == "ButtonControl" and control.Name not in SKIP | PANEL | NO_EFFECT and not pill:
            r = control.BoundingRectangle
            if r.width() > 2 and r.height() > 2 and not control.IsOffscreen:
                buttons.append((control.Name, center(control)))
    # The 检查 pill last: it folds the panel away, and the panel's buttons with it.
    # A menu (more) or the tag already chosen (全部) last but one: an open menu eats the next click, and 全部 changes
    # nothing until another tag was picked.
    # A day row in 记录 folds its times: clicked before them, it would leave their saved places empty.
    day = re.compile(r"^(今天|昨天|前天|\d+月\d+日)$")
    buttons.sort(key=lambda item: 2 if item[0].startswith(PILL) else 1 if item[0] in ("more", "全部") or day.match(item[0]) else 0)
    notes.append(f"buttons seen by UIAutomation on {page or 'the start page'}: {[name for name, _ in buttons]}")
    if not buttons:
        record("main-window buttons", False, "UIAutomation sees no button")
    for name, (x, y) in buttons:
        app.front()
        windows = set(own_windows(app.proc.pid))
        where = app.under(x, y)
        start = len(app.log_text())
        move(x, y)
        time.sleep(0.4)
        before = grab(app.hwnd)
        click(x, y)
        time.sleep(1.2)
        after = grab(app.hwnd)
        logged = app.log_text()[start:].strip()
        opened = app.close_extra(windows)
        shown = differs(before, after)
        user32.SetForegroundWindow(app.hwnd)
        send(key(0x1B), key(0x1B, True))  # Esc: a panel or menu the click opened
        time.sleep(0.4)
        # "UI: <event>" is what main.rs logs for an event nothing handles: a stub, not an effect.
        handled = [line for line in logged.splitlines() if " UI: " not in line and not line.startswith("UI: ")]
        ok = shown or opened > 0 or bool(handled)
        record(f"{page or 'start'}: button {name!r}", ok, f"redrawn {shown}, windows opened {opened}, log {logged[-120:]!r}; "
               f"under the click: {where}")


def open_dialog(app: App, name: str = "显示说明") -> None:
    app.front()
    app.open_panel()
    info = app.main.ButtonControl(Name=name, searchDepth=30)
    if not info.Exists(3, 0.5):
        record(f"dialog {name}", False, "UIAutomation does not see the button")
        return
    windows = set(own_windows(app.proc.pid))
    click(*center(info))
    end, new = time.time() + 5, []
    while time.time() < end and not new:
        new = [h for h in own_windows(app.proc.pid) if h not in windows]
        time.sleep(0.3)
    if not new:
        record(f"dialog {name} opens", False, "no new window within 5 s")
        return
    record(f"dialog {name} opens", True, window_info(new[0]))
    user32.PostMessageW(new[0], 0x0010, 0, 0)
    end = time.time() + 5
    while time.time() < end and user32.IsWindowVisible(new[0]):
        time.sleep(0.3)
    record(f"dialog {name} closes", not user32.IsWindowVisible(new[0]), "")


def press_hotkey(app: App) -> None:
    start = len(app.log_text())
    send(key(0x12), key(0x31), key(0x31, True), key(0x12, True))  # Alt+1
    ok = app.wait_log("Hotkey: 检查", start, 10) and app.wait_log("Hotkey: checking.", start, 2)
    tail = app.log_text()[start:].strip()
    ok = ok and "busy" not in tail and "not agreed" not in tail  # the check really started
    record("hotkey Alt+1 starts a check", ok, f"log after the press: {tail[-300:]!r}")


def open_settings(app: App, section: str) -> bool:
    """设置, then one section of its catalog (常规, 帮助, 关于)."""
    app.front()
    tab = app.main.TabItemControl(Name="设置", searchDepth=30)
    if not tab.Exists(2, 0.3):
        return False
    click(*center(tab))
    time.sleep(0.8)
    row = app.main.ListItemControl(Name=section, searchDepth=30)
    if not row.Exists(2, 0.3):
        return False
    click(*center(row))
    time.sleep(0.8)
    return True


def export_logs(app: App) -> None:
    """设置 › 帮助 › 导出日志 › 导出: the user named it as dead. A zip must land on the Desktop."""
    if not (open_settings(app, "帮助") or open_settings(app, "帮助")):
        record("导出 (导出日志) writes the logs", False, "设置 › 帮助 not reachable")
        return
    button = app.main.ButtonControl(Name="导出", searchDepth=30)
    if not button.Exists(2, 0.3):
        record("导出 (导出日志) writes the logs", False, "UIAutomation does not see 导出")
        return
    start = len(app.log_text())
    where = app.under(*center(button))
    click(*center(button))
    app.wait_log("Logs ", start, 15)
    said = app.log_text()[start:]
    line = next((ln for ln in said.splitlines() if "Logs exported: " in ln), "")
    path = Path(line.split("Logs exported: ", 1)[1].strip()) if line else None
    text = path.read_text(encoding="utf-8", errors="replace") if path is not None and path.exists() else ""
    ok = "==== app.log ====" in text  # the file is there and holds the log
    # The Explorer window 导出 opens (the file selected) stays over everything after: close it.
    time.sleep(1.5)
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def close_explorer(hwnd, _):
        klass = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, klass, 64)
        if klass.value == "CabinetWClass" and user32.IsWindowVisible(hwnd):
            notes.append(f"导出 opened Explorer: {window_info(hwnd)}")
            user32.PostMessageW(hwnd, 0x0010, 0, 0)
        return True

    user32.EnumWindows(proc(close_explorer), 0)
    record("导出 (导出日志) writes the logs", ok, f"file {path} exists {ok}; under the click: {where}; log {said.strip()[-200:]!r}")


def close_explorer_windows() -> None:
    """The Explorer window an export opens (the file selected) stays over everything after: close it."""
    time.sleep(1.5)
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def close(hwnd, _):
        klass = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, klass, 64)
        if klass.value == "CabinetWClass" and user32.IsWindowVisible(hwnd):
            notes.append(f"an export opened Explorer: {window_info(hwnd)}")
            user32.PostMessageW(hwnd, 0x0010, 0, 0)
        return True

    user32.EnumWindows(proc(close), 0)


def export_data(app: App) -> None:
    """设置 › 帮助 › 导出数据 › 导出: the 黑名单, 嘉宾 and 组合 in one JSON file on the Desktop, holding what the app's
    own files hold. Pictures: settings-help-export-data (the row) and settings-help-export-data-done (its toast)."""
    name = "导出 (导出数据) writes the 黑名单, 嘉宾 and 组合"
    if not (open_settings(app, "帮助") or open_settings(app, "帮助")):
        record(name, False, "设置 › 帮助 not reachable")
        return
    shown = app.main.TextControl(Name="导出数据", searchDepth=30).Exists(2, 0.3)
    app.snapshot("settings-help-export-data")
    # The second 导出 of 帮助: 导出日志's comes first.
    button = app.main.ButtonControl(Name="导出", foundIndex=2, searchDepth=30)
    if not button.Exists(2, 0.3):
        record(name, False, f"UIAutomation does not see a second 导出 (row name shown: {shown})")
        return
    start = len(app.log_text())
    where = app.under(*center(button))
    click(*center(button))
    app.wait_log("Data ", start, 15)
    app.snapshot("settings-help-export-data-done")
    said = app.log_text()[start:]
    line = next((ln for ln in said.splitlines() if "Data exported: " in ln), "")
    path = Path(line.split("Data exported: ", 1)[1].strip()) if line else None
    close_explorer_windows()
    try:
        export = json.loads(path.read_text(encoding="utf-8")) if path is not None else {}
        lists = json.loads(app.list_file() or "{}"), json.loads(likes_file(app) or "{}")
    except (OSError, ValueError) as error:
        record(name, False, f"file {path}: {error}; log {said.strip()[-200:]!r}")
        return
    want = {
        "blacklist": [(e.get("name"), e.get("tags", [])) for e in lists[0].get("entries", [])],
        "guests": [g.get("name") for g in lists[1].get("likes", [])],
        "combos": [c.get("names") for c in lists[1].get("combos", [])],
    }
    got = {
        "blacklist": [(e.get("name"), e.get("tags", [])) for e in export.get("blacklist", [])],
        "guests": [g.get("name") for g in export.get("guests", [])],
        "combos": [c.get("names") for c in export.get("combos", [])],
    }
    ok = (shown and export.get("format") == "blacklist_detect/full-export" and got == want
          and len(got["blacklist"]) >= 2 and len(got["guests"]) >= 2 and path.parent.name.lower() in ("desktop", "桌面"))
    record(name, ok, f"row shown {shown}; file {path}; export {got}; files {want}; under the click: {where}")


def open_tab(app: App, name: str) -> bool:
    app.front()
    tab = app.main.TabItemControl(Name=name, searchDepth=30)
    if not tab.Exists(2, 0.3):
        return False
    click(*center(tab))
    time.sleep(0.8)
    return True


def menu_item(app: App, kind: str, target: str, item: str, check) -> None:
    """Right-click the row named `target` (a list item or a button), click `item` in its menu, and ask `check`
    whether it did what it says. `check(before)` gets the state taken just before the click."""
    app.front()
    row = app.main.ListItemControl(Name=target, searchDepth=30) if kind == "row" else app.main.ButtonControl(Name=target, searchDepth=30)
    if not row.Exists(2, 0.3):
        record(f"menu {target} › {item}", False, f"no {kind} named {target!r}")
        return
    right_click(*center(row))
    time.sleep(0.8)
    entry = app.main.ButtonControl(Name=item, searchDepth=30)
    if not entry.Exists(2, 0.3):
        record(f"menu {target} › {item}", False, "the menu or its item is not there")
        send(key(0x1B), key(0x1B, True))
        return
    before = {"windows": set(own_windows(app.proc.pid)), "log": len(app.log_text()), "list": app.list_file()}
    click(*center(entry))
    time.sleep(1.2)
    ok, detail = check(before)
    app.close_extra(before["windows"])
    send(key(0x1B), key(0x1B, True))
    record(f"menu {target} › {item}", ok, detail)


def row_menus(app: App) -> None:
    """黑名单: the row's and the tag's right-click menus, every item (删除 last: it takes the row)."""
    if not open_tab(app, "黑名单"):
        record("黑名单 row menus", False, "tab not reachable")
        return
    opened = lambda before: (bool(set(own_windows(app.proc.pid)) - before["windows"]), "a dialog opened")
    copied = lambda before: (clipboard() == "示例坏人", f"clipboard {clipboard()!r}")
    menu_item(app, "row", "示例坏人", "编辑", opened)
    menu_item(app, "row", "示例坏人", "复制名字", copied)
    def tag_gone(before):
        # 删除 a tag asks first (ui._remove_tag): answer the question, then the tag must be gone from the list.
        for hwnd in set(own_windows(app.proc.pid)) - before["windows"]:
            yes = auto.ControlFromHandle(hwnd).ButtonControl(Name="删除", searchDepth=30)
            if yes.Exists(1, 0.3):
                click(*center(yes))
                time.sleep(1)
        return "挂机" not in app.list_file(), f"blacklist.json: {app.list_file()[:120]!r}"

    menu_item(app, "button", "挂机", "删除", tag_gone)
    menu_item(app, "row", "示例坏人", "删除", lambda before: ("示例坏人" not in app.list_file(), f"blacklist.json: {app.list_file()[:120]!r}"))


def rows_in_order(app: App) -> list[str]:
    rows = [(c.BoundingRectangle.top, c.Name) for c, _ in auto.WalkControl(app.main, maxDepth=30)
            if c.ControlTypeName == "ListItemControl" and c.Name in ("示例坏人", "测试甲")]
    return [name for _, name in sorted(rows)]


def sort_names(app: App, column: str = "名字") -> None:
    """A 黑名单 column sorts the rows (one way, then the other): the order on screen must change. 最近遇到: 示例坏人 was
    met in the seeded 记录, 测试甲 never."""
    if not open_tab(app, "黑名单"):
        record(f"sort {column}", False, "tab not reachable")
        return
    header = app.main.ButtonControl(Name=column, searchDepth=30)
    if not header.Exists(2, 0.3):
        record(f"sort {column}", False, "UIAutomation does not see the column")
        return
    x, y = center(header)
    seen = [rows_in_order(app)]
    for _ in range(2):
        click(x, y)
        time.sleep(0.8)
        seen.append(rows_in_order(app))
    record(f"sort {column}", len({tuple(order) for order in seen}) > 1 and all(len(o) == 2 for o in seen), f"orders {seen}")


def eye(app: App) -> None:
    """黑名单's eye: names masked or shown, kept in settings.json (names_hidden), the button's name following."""
    if not open_tab(app, "黑名单"):
        record("eye 隐藏名字", False, "tab not reachable")
        return
    before = app.settings().get("names_hidden", False)
    button = app.main.ButtonControl(Name="显示名字" if before else "隐藏名字", searchDepth=30)
    if not button.Exists(2, 0.3):
        record("eye 隐藏名字", False, "UIAutomation does not see the eye")
        return
    x, y = center(button)
    where = app.under(x, y)
    click(x, y)
    time.sleep(1)
    after = app.settings().get("names_hidden", False)
    renamed = app.main.ButtonControl(Name="隐藏名字" if before else "显示名字", searchDepth=30).Exists(1, 0.3)
    record("eye 隐藏名字", after != before, f"names_hidden {before} -> {after}; button renamed {renamed}; under the click: {where}")
    if after != before:
        click(x, y)  # back as it was (the old element is gone: the button was renamed)
        time.sleep(0.6)


def likes_file(app: App) -> str:
    try:
        return (app.data / "likes.json").read_text(encoding="utf-8")
    except OSError:
        return ""


def guest_menus(app: App) -> None:
    """嘉宾: a row's right-click menu, 编辑 (its dialog) and 删除 (asked, then gone from likes.json)."""
    if not open_tab(app, "嘉宾"):
        record("嘉宾 row menus", False, "tab not reachable")
        return
    opened = lambda before: (bool(set(own_windows(app.proc.pid)) - before["windows"]), "a dialog opened")

    def gone(before):
        for hwnd in set(own_windows(app.proc.pid)) - before["windows"]:
            yes = auto.ControlFromHandle(hwnd).ButtonControl(Name="删除", searchDepth=30)
            if yes.Exists(1, 0.3):
                click(*center(yes))
                time.sleep(1)
        return "心动星星" not in likes_file(app), f"likes.json: {likes_file(app)[:160]!r}"

    menu_item(app, "row", "心动小鹿", "编辑", opened)
    menu_item(app, "row", "心动星星", "删除", gone)


def clear_cancelled(app: App) -> None:
    """设置 › 关于 › 清空数据: the question opens; 取消 (or closing it) keeps every list as it was."""
    if not open_settings(app, "关于"):
        record("清空数据 › 取消 keeps the data", False, "设置 › 关于 not reachable")
        return
    button = app.main.ButtonControl(Name="清空", searchDepth=30)
    if not button.Exists(2, 0.3):
        record("清空数据 › 取消 keeps the data", False, "UIAutomation does not see 清空")
        return
    lists_before = (app.list_file(), likes_file(app))
    windows = set(own_windows(app.proc.pid))
    click(*center(button))
    time.sleep(1)
    asked = list(set(own_windows(app.proc.pid)) - windows)
    how = "no question opened"
    if asked:
        cancel = auto.ControlFromHandle(asked[0]).ButtonControl(Name="取消", searchDepth=30)
        if cancel.Exists(1, 0.3):
            click(*center(cancel))
            how = "取消 clicked"
        else:
            user32.PostMessageW(asked[0], 0x0010, 0, 0)
            how = "closed"
        time.sleep(1)
    kept = (app.list_file(), likes_file(app)) == lists_before and "示例坏人" in app.list_file()
    record("清空数据 › 取消 keeps the data", bool(asked) and kept and app.proc.poll() is None, f"{how}; lists kept {kept}")


TRAY_CALLBACK = 0x8000 + 1  # WM_APP + 1 (win/src/tray/shell.rs CALLBACK)


def tray_window(app: App) -> int:
    found = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def each(hwnd, _):
        klass = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, klass, 64)
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if klass.value == "BlacklistDetectTray" and owner.value == app.proc.pid:
            found.append(hwnd)
        return True

    user32.EnumWindows(proc(each), 0)
    return found[0] if found else 0


def tray_menu_item(app: App, tray: int, item: str) -> bool:
    """The tray's right-click menu (TrackPopupMenuEx), then `item` in it, clicked where it is."""
    user32.PostMessageW(tray, TRAY_CALLBACK, 200 | (200 << 16), 0x007B)  # WM_CONTEXTMENU at (200, 200)
    entry = auto.MenuItemControl(Name=item, searchDepth=4)
    if not entry.Exists(3, 0.3):
        send(key(0x1B), key(0x1B, True))
        return False
    click(*center(entry))
    return True


def tray(app: App) -> None:
    """The tray: a click on the icon and the menu's 显示主窗口 each bring the hidden window back."""
    icon = tray_window(app)
    if not icon:
        record("tray", False, "no tray window (BlacklistDetectTray)")
        return
    # The window's X, as the player closes it: with 关闭时 at its default (to the tray) the app hides it itself.
    # (ShowWindow from outside left the app thinking it was shown, so nothing brought it back.)
    user32.PostMessageW(app.hwnd, 0x0010, 0, 0)
    time.sleep(0.5)
    user32.PostMessageW(icon, TRAY_CALLBACK, 0, 0x0400)  # NIN_SELECT: a click on the icon
    end = time.time() + 5
    while time.time() < end and not user32.IsWindowVisible(app.hwnd):
        time.sleep(0.3)
    record("tray icon click shows the window", bool(user32.IsWindowVisible(app.hwnd)), "")
    user32.PostMessageW(app.hwnd, 0x0010, 0, 0)
    time.sleep(0.8)
    picked = tray_menu_item(app, icon, "显示主窗口")
    end = time.time() + 5
    while time.time() < end and not user32.IsWindowVisible(app.hwnd):
        time.sleep(0.3)
    record("tray menu › 显示主窗口", picked and bool(user32.IsWindowVisible(app.hwnd)), f"menu item found {picked}")
    app.front()


def tray_quit(app: App) -> None:
    """The tray menu's 退出, last of all: the app ends."""
    icon = tray_window(app)
    picked = bool(icon) and tray_menu_item(app, icon, "退出")
    try:
        app.proc.wait(10)
    except subprocess.TimeoutExpired:
        pass
    record("tray menu › 退出 ends the app", picked and app.proc.poll() is not None, f"menu item found {picked}")


def dialog_buttons(app: App, tab: str, opener: str, leave: set[str]) -> None:
    """A dialog opened from a page, and every button in it: each must redraw the dialog, open a window or close it.
    After a button that closes it, the dialog is opened again for the buttons not yet pressed."""
    tried: set[str] = set()
    for round_ in range(8):
        if not open_tab(app, tab):
            record(f"{opener} dialog", False, "tab not reachable")
            return
        button = app.main.ButtonControl(Name=opener, searchDepth=30)
        if not button.Exists(2, 0.3):
            record(f"{opener} dialog", False, "UIAutomation does not see the button")
            return
        windows = set(own_windows(app.proc.pid))
        click(*center(button))
        time.sleep(1.2)
        opened = [h for h in own_windows(app.proc.pid) if h not in windows]
        if round_ == 0 or not opened:
            record(f"{opener} dialog opens" + (f" (again, round {round_ + 1})" if round_ else ""), bool(opened),
                   window_info(opened[0]) if opened else "")
        if not opened:
            return
        dialog = opened[0]
        root = auto.ControlFromHandle(dialog)
        names = [c.Name for c, _ in auto.WalkControl(root, maxDepth=30) if c.ControlTypeName == "ButtonControl" and c.Name]
        if round_ == 0:
            notes.append(f"{opener} buttons: {names}")
        todo = [name for name in dict.fromkeys(names) if name not in leave and name not in SKIP and name not in tried]
        closed = False
        for name in todo:
            tried.add(name)
            control = root.ButtonControl(Name=name, searchDepth=30)
            if not control.Exists(1, 0.3) or not user32.IsWindowVisible(dialog):
                continue
            if not control.IsEnabled:
                notes.append(f"{opener}: {name} is disabled, not pressed")
                continue
            user32.SetForegroundWindow(dialog)
            x, y = center(control)
            move(x, y)
            time.sleep(0.3)
            before, now = grab(dialog), set(own_windows(app.proc.pid))
            click(x, y)
            time.sleep(1.2)
            new = [h for h in own_windows(app.proc.pid) if h not in now]
            shown = user32.IsWindowVisible(dialog) and differs(before, grab(dialog))
            closed = not user32.IsWindowVisible(dialog)
            record(f"{opener}: button {name!r}", bool(new) or shown or closed,
                   f"windows opened {len(new)}, redrawn {shown}, closed {closed}")
            for hwnd in new:
                user32.PostMessageW(hwnd, 0x0010, 0, 0)
            time.sleep(0.5)
            if closed:
                break
        if user32.IsWindowVisible(dialog):
            user32.PostMessageW(dialog, 0x0010, 0, 0)
            time.sleep(0.8)
        if not closed:
            return  # every button pressed


def preview_plays(app: App) -> None:
    """场景管理's 播放/预览/试听: the scene plays (its log line) and the dialog's picture moves."""
    if not open_tab(app, "嘉宾"):
        record("场景管理 › 预览 plays", False, "tab not reachable")
        return
    opener = app.main.ButtonControl(Name="场景管理", searchDepth=30)
    if not opener.Exists(2, 0.3):
        record("场景管理 › 预览 plays", False, "UIAutomation does not see 场景管理")
        return
    windows = set(own_windows(app.proc.pid))
    click(*center(opener))
    time.sleep(1.2)
    opened = [h for h in own_windows(app.proc.pid) if h not in windows]
    if not opened:
        record("场景管理 › 预览 plays", False, "no dialog")
        return
    dialog, root = opened[0], auto.ControlFromHandle(opened[0])
    play = next((c for c, _ in auto.WalkControl(root, maxDepth=30)
                 if c.ControlTypeName == "ButtonControl" and c.Name in PLAY), None)
    if play is None:
        record("场景管理 › 预览 plays", False, "no 播放/预览/试听 button")
    else:
        user32.SetForegroundWindow(dialog)
        start, before = len(app.log_text()), grab(dialog)
        click(*center(play))
        playing = app.wait_log(": playing", start, 8)
        moved, end = False, time.time() + 4  # a scene may hold still a moment: watch it for a few seconds
        while not moved and time.time() < end:
            moved = differs(before, grab(dialog))
            time.sleep(0.3)
        line = next((ln for ln in app.log_text()[start:].splitlines() if "Preview" in ln), "")
        record(f"场景管理 › {play.Name} plays", playing and moved, f"log {line[-120:]!r}; dialog redrawn {moved}")
    # 音量: a click a quarter along sets the shown 场景's 音量 (its log line), no longer 100%. 经典 plays no 配乐 of its
    # own, so with no song uploaded its 音量 is greyed (as v1.0.1): 玫瑰花边, which has its tune, is shown first.
    lace = next((c for c, _ in auto.WalkControl(root, maxDepth=30) if c.Name == "玫瑰花边"), None)
    if lace is not None:
        user32.SetForegroundWindow(dialog)
        click(*center(lace))
        time.sleep(0.8)
    slider = next((c for c, _ in auto.WalkControl(root, maxDepth=30) if c.Name == "配乐音量"), None)
    if slider is None:
        record("场景管理 › 音量 is set", False, "UIAutomation does not see 配乐音量")
    else:
        user32.SetForegroundWindow(dialog)
        box, start = slider.BoundingRectangle, len(app.log_text())
        click(box.left + 9 + (box.right - box.left - 18) // 4, (box.top + box.bottom) // 2)
        set_now = app.wait_log("音量 ", start, 5)
        line = next((ln for ln in app.log_text()[start:].splitlines() if "音量 " in ln), "")
        record("场景管理 › 音量 is set", set_now and "100%" not in line, f"log {line[-80:]!r}")
    user32.PostMessageW(dialog, 0x0010, 0, 0)
    time.sleep(0.8)


# --- What a player does in the dialogs, to the end: typed, saved, in the file and on the page. ---


def new_window(app: App, before: set[int], budget: float = 6, wanted=lambda hwnd: True) -> int:
    """The window that came since `before` (0 when none did), once it had a moment to draw."""
    end = time.time() + budget
    while time.time() < end:
        hwnd = next((h for h in own_windows(app.proc.pid) if h not in before and h != app.hwnd and wanted(h)), 0)
        if hwnd:
            time.sleep(1)
            return hwnd
        time.sleep(0.3)
    return 0


def gone(hwnd: int, budget: float = 5) -> bool:
    end = time.time() + budget
    while time.time() < end and user32.IsWindowVisible(hwnd):
        time.sleep(0.2)
    return not user32.IsWindowVisible(hwnd)


def until(check, budget: float = 5):
    """`check()` once it is true, or as it is when the time is up."""
    end = time.time() + budget
    while not (value := check()) and time.time() < end:
        time.sleep(0.2)
    return value


def page_dialog(app: App, name: str, tab: str, opener: str) -> int:
    """A page's button clicked; its dialog, or 0 and `name` failed."""
    if not (open_tab(app, tab) or open_tab(app, tab)):
        record(name, False, f"tab {tab} not reachable; {lying_over(app)}")
        return 0
    button = app.main.ButtonControl(Name=opener, searchDepth=30)
    if not button.Exists(3, 0.3):
        record(name, False, f"UIAutomation does not see {opener}")
        return 0
    before = set(own_windows(app.proc.pid))
    click(*center(button))
    dialog = new_window(app, before)
    if not dialog:
        record(name, False, f"{opener} opened no window; {lying_over(app)}")
    return dialog


def press_in(dialog: int, starts: tuple[str, ...]) -> str:
    """Clicks the dialog's button whose name starts with one of `starts`; the name, or "" when it has none."""
    for control, _ in auto.WalkControl(auto.ControlFromHandle(dialog), maxDepth=30):
        if control.ControlTypeName == "ButtonControl" and control.Name.startswith(starts):
            name = control.Name
            click(*center(control))
            return name
    return ""


def boxes(dialog: int) -> list:
    return [c for c, _ in auto.WalkControl(auto.ControlFromHandle(dialog), maxDepth=30) if c.ControlTypeName == "EditControl"]


def value_of(box) -> str:
    try:
        return box.GetValuePattern().Value
    except Exception as error:  # noqa: BLE001 - reported, not raised
        return f"<no value: {error!r}>"


def paste_into(box, text: str) -> str:
    """A click in the box, what it held selected, and `text` pasted over it with Ctrl+V; what the box holds then."""
    if not set_clipboard(text):
        return f"<the clipboard does not take {text!r}>"
    click(*center(box))
    time.sleep(0.4)
    chord(0x11, 0x41)  # Ctrl+A
    chord(0x11, 0x56)  # Ctrl+V
    time.sleep(0.4)
    return value_of(box)


def said_in(dialog: int) -> list[str]:
    """The words a dialog shows: what it says when it refuses."""
    return [c.Name for c, _ in auto.WalkControl(auto.ControlFromHandle(dialog), maxDepth=30)
            if c.ControlTypeName == "TextControl" and c.Name]


def rows_of(text: str, key: str) -> list[dict]:
    try:
        return json.loads(text or "{}").get(key) or []
    except ValueError:  # read while it was written
        return []


def entries(app: App) -> list[dict]:
    return rows_of(app.list_file(), "entries")


def row_shown(app: App, name: str, budget: float = 3) -> bool:
    return bool(app.main.ListItemControl(Name=name, searchDepth=30).Exists(budget, 0.3))


def finish_add(app: App) -> None:
    """黑名单 › 添加: a name and a 原因, saved and on the page; the same name again is refused (已经在黑名单里了)."""
    step, name, why = "黑名单 › 添加 saves the name and its 原因", "示例新人", "反复占位"
    held = [e.get("name") for e in entries(app)]
    shown_before = open_tab(app, "黑名单") and row_shown(app, name, 1)
    for again in (False, True):
        if again:
            step = "黑名单 › 添加 refuses a name already there"
        dialog = page_dialog(app, step, "黑名单", "添加")
        if not dialog:
            return
        found = boxes(dialog)  # 名字, then 原因
        if len(found) < 2:
            record(step, False, f"UIAutomation sees {len(found)} text boxes in 添加, not 名字 and 原因")
            user32.PostMessageW(dialog, 0x0010, 0, 0)
            return
        typed = paste_into(found[0], name), paste_into(found[1], why)
        pressed = press_in(dialog, ("添加",))
        if not again:
            closed = gone(dialog)
            saved = until(lambda: [e for e in entries(app) if e.get("name") == name])
            shown = row_shown(app, name)
            ok = (closed and not shown_before and name not in held and shown and len(saved) == 1
                  and why in str(saved[0].get("reason")))
            record(step, ok, f"typed {typed}, pressed {pressed!r}, dialog closed {closed}; blacklist.json has {saved}; "
                             f"row shown {shown} (before: {shown_before})" + ("" if closed else f"; it says {said_in(dialog)}"))
            if not closed:
                user32.PostMessageW(dialog, 0x0010, 0, 0)
                time.sleep(1)
            if not ok:
                return
        else:
            time.sleep(1)
            stays = bool(user32.IsWindowVisible(dialog))
            words = said_in(dialog) if stays else []
            count = [e.get("name") for e in entries(app)].count(name)
            record(step, stays and "已经在黑名单里了" in words and count == 1,
                   f"typed {typed}, pressed {pressed!r}; dialog still open {stays}, it says {words}; {count} of it in blacklist.json")
            user32.PostMessageW(dialog, 0x0010, 0, 0)
            gone(dialog)


def finish_import(app: App) -> None:
    """黑名单 › 批量导入: a list from the clipboard, 导入, the rows on the page and in the file; 撤销 takes them out."""
    step = "批量导入 › 导入 puts the rows in the list"
    want = {"示例导入甲": ("反复占位", []), "示例导入乙": ("", ["挂机"])}
    before = entries(app)
    undo = app.main.TextControl(Name="撤销", searchDepth=30)
    until(lambda: not undo.Exists(0.2, 0.1), 12)  # 添加's own 撤销 goes after eight seconds
    dialog = page_dialog(app, step, "黑名单", "批量导入")
    if not dialog:
        return
    copied = set_clipboard("示例导入甲（反复占位）\r\n示例导入乙（挂机）")
    pasted = press_in(dialog, ("从剪贴板粘贴",))
    time.sleep(1)
    windows = set(own_windows(app.proc.pid))
    pressed = press_in(dialog, ("导入 ", "下一步")) or f"nothing: it says {said_in(dialog)}"
    if pressed.startswith("下一步"):  # 确认导入: the 标签 to choose first
        confirm = new_window(app, windows)
        pressed += " › " + (press_in(confirm, ("导入",)) if confirm else "no 确认导入")
    # 撤销 is there for eight seconds: found first, then everything else looked at.
    offered = undo.Exists(5, 0.2)
    place = center(undo) if offered else (0, 0)
    after = until(lambda: [e for e in entries(app) if e.get("name") in want], 2)
    got = {e.get("name"): (e.get("reason"), e.get("tags")) for e in after}
    shown = [name for name in want if row_shown(app, name, 1)]
    if offered:
        where = app.under(*place)
        click(*place)
    record(step, got == want and len(shown) == 2 and not any(e.get("name") in want for e in before),
           f"clipboard set {copied}, pressed {pasted!r} then {pressed!r}; blacklist.json has {got}; rows shown {shown}; {lying_over(app)}")
    step = "批量导入 › 撤销 takes the rows out again"
    if not offered or not got:
        record(step, False, f"撤销 offered {offered}, imported {list(got)}; log: {app.log_text().strip()[-200:]!r}")
    else:
        back = until(lambda: entries(app) == before)
        left = [name for name in want if row_shown(app, name, 0.6)]
        record(step, back and not left, f"under the click: {where}; the list as before {back}; rows still shown {left}")
    app.close_extra(set())


def finish_guest(app: App) -> None:
    """嘉宾 › 添加嘉宾: a name, 冰蓝极光 ticked, saved in likes.json and on the page."""
    step, name = "添加嘉宾 saves the 嘉宾 with the 场景", "示例嘉宾"
    held = name in likes_file(app)
    dialog = page_dialog(app, step, "嘉宾", "添加嘉宾")
    if not dialog:
        return
    found = boxes(dialog)
    typed = paste_into(found[0], name) if found else "UIAutomation sees no text box"
    scene = auto.ControlFromHandle(dialog).TextControl(Name="冰蓝极光", searchDepth=30)
    seen = scene.Exists(2, 0.3)
    if seen:
        # The row's box has no name of its own: 136 px right of where the name begins (guestedit/parts.slint SceneRow,
        # 200 px wide: the name at 40, the 16 px box 32 from the right).
        r = scene.BoundingRectangle
        scale = (user32.GetDpiForWindow(dialog) or 96) / 96
        click(r.left + round(136 * scale), (r.top + r.bottom) // 2)
        time.sleep(0.5)
        try:
            grab(dialog).save(app.out / "add-guest.png")
        except OSError as error:
            notes.append(f"screenshot add-guest: {error}")
    pressed = press_in(dialog, ("添加",))
    closed = gone(dialog)
    words = [] if closed else said_in(dialog)
    saved = until(lambda: [g for g in rows_of(likes_file(app), "likes") if g.get("name") == name])
    shown = row_shown(app, name)
    ok = (not held and closed and shown and len(saved) == 1 and saved[0].get("scenes") == ["ice"]
          and saved[0].get("random") is False)
    record(step, ok, f"typed {typed!r}, 冰蓝极光 seen {seen}, pressed {pressed!r}, dialog closed {closed} {words}; "
                     f"likes.json has {saved}; row shown {shown}")
    app.close_extra(set())


def songs_kept(app: App) -> list[tuple[str, str]]:
    """Every uploaded song settings.json lists: its file in custom_sounds, and the name it came with."""
    sounds = app.settings().get("scene_sounds") or {}
    return [(song.get("file", ""), song.get("name", "")) for sound in sounds.values() for song in sound.get("songs") or []]


def song_rows(dialog: int) -> list[str]:
    return [c.Name for c, _ in auto.WalkControl(auto.ControlFromHandle(dialog), maxDepth=30)
            if c.ControlTypeName == "RadioButtonControl" and c.Name.startswith("示例配乐")]


def choose_file(app: App, before: set[int], path: Path) -> str:
    """Windows' own open-file window: the path pasted into 文件名, Enter (or 打开). "" once it is gone, else what is wrong."""
    def native(hwnd: int) -> bool:
        klass = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, klass, 64)
        return klass.value == "#32770"

    picker = new_window(app, before, 20, native)
    if not picker:
        return f"no file window within 20 s; {lying_over(app)}"
    name = auto.ControlFromHandle(picker).EditControl(AutomationId="1148", searchDepth=12)  # 文件名's box (cmb13)
    if not name.Exists(5, 0.3):
        return f"no 文件名 box in {window_info(picker)}"
    held = paste_into(name, str(path))
    chord(0x0D)  # Enter
    if not gone(picker, 4):
        button = auto.ControlFromHandle(picker).ButtonControl(AutomationId="1", searchDepth=12)  # IDOK: 打开
        if button.Exists(2, 0.3):
            click(*center(button))
    if gone(picker, 6):
        return ""
    return f"the file window stays; 文件名 held {held!r}; {lying_over(app)}"


def upload_song(app: App) -> None:
    """场景管理 › 上传: a 7 s wav picked in Windows' file window, 选择片段's 确定, the song listed and its file kept; its ✕
    takes both away."""
    step = "场景管理 › 上传 keeps the song"
    song = app.home / "示例配乐.wav"
    tone = array("h", (round(9000 * math.sin(2 * math.pi * 440 * i / 44100)) for i in range(7 * 44100)))
    with wave.open(str(song), "wb") as out:
        out.setparams((1, 2, 44100, 0, "NONE", ""))
        out.writeframes(tone.tobytes())
    folder = app.data / "custom_sounds"
    before = songs_kept(app)
    dialog = page_dialog(app, step, "嘉宾", "场景管理")
    if not dialog:
        return
    windows = set(own_windows(app.proc.pid))
    pressed = press_in(dialog, ("上传配乐",))
    wrong = choose_file(app, windows, song) if pressed else f"no 上传配乐 button; {lying_over(app)}"
    if wrong:
        record(step, False, wrong)
        app.close_extra({dialog})
        app.close_extra(set())
        return
    # Longer than the 5 s a 场景 plays (sound/src/level.rs CLIP_S): 选择片段 opens on it.
    trim = new_window(app, windows, 20, lambda hwnd: window_title(hwnd) == "选择片段")
    cut = press_in(trim, ("确定",)) if trim else ""
    closed = bool(trim) and gone(trim)
    kept = until(lambda: [s for s in songs_kept(app) if s not in before], 10)
    rows = until(lambda: song_rows(dialog))
    there = [(folder / file).is_file() for file, _ in kept]
    record(step, bool(cut) and closed and len(kept) == 1 and there == [True] and len(rows) == 1,
           f"选择片段 opened {bool(trim)}, pressed {cut!r}, closed {closed}; settings.json has {kept}, files there {there}; rows {rows}; "
           f"{said_in(dialog)[-3:]}" + ("" if closed or not trim else f"; 选择片段 says {said_in(trim)}"))
    step = "场景管理 › ✕ deletes the song and its file"
    if not (kept and rows):
        record(step, False, "no song to delete")
    else:
        pressed = press_in(dialog, ("删掉这首",))
        cleared = until(lambda: not any(s in songs_kept(app) for s in kept) and not (folder / kept[0][0]).exists())
        left = song_rows(dialog)
        record(step, bool(pressed) and cleared and not left and song.is_file(),
               f"pressed {pressed!r}; off settings.json and its file gone {cleared}; rows left {left}; the player's own file kept {song.is_file()}")
    app.close_extra({dialog})
    app.close_extra(set())


def backup_files(app: App) -> dict[str, bytes]:
    folder = app.data / "backups"
    return {str(path.relative_to(folder)): path.read_bytes() for path in folder.rglob("*") if path.is_file()}


def clear_confirmed(app: App, exe: str) -> None:
    """设置 › 关于 › 清空数据, the question answered 清空, in an app and data folder of its own: the lists, the records and
    the yes to 使用声明 are gone, on the page too, and backups/ still holds the old names."""
    step = "清空数据 › 清空 empties the lists"
    app.proc.wait(10)  # one copy of the app at a time
    out = app.out / "reset"
    out.mkdir(parents=True, exist_ok=True)
    fresh = App(exe, app.home / "reset", out)
    try:
        if not fresh.find_main():
            record(step, False, "the second app's main window not found within 60 s")
            return
        time.sleep(3)
        print("清空数据's own app: first start", flush=True)
        agree(fresh)
        first_start(fresh)
        names = [e.get("name") for e in entries(fresh)]
        guests = [g.get("name") for g in rows_of(likes_file(fresh), "likes")]
        shown = open_tab(fresh, "黑名单") and row_shown(fresh, "示例坏人")
        older = backup_files(fresh)
        if not (open_settings(fresh, "关于") or open_settings(fresh, "关于")):
            record(step, False, f"设置 › 关于 not reachable; {lying_over(fresh)}")
            return
        windows, start = set(own_windows(fresh.proc.pid)), len(fresh.log_text())
        if not press_in(fresh.hwnd, ("清空",)):
            record(step, False, "UIAutomation does not see 清空")
            return
        asked = new_window(fresh, windows)
        pressed = press_in(asked, ("清空",)) if asked else ""
        said = fresh.wait_log("清空数据: data reset.", start, 15)

        def emptied() -> bool:
            try:
                found = [json.loads((fresh.data / f"{name}.json").read_text(encoding="utf-8"))
                         for name in ("blacklist", "likes", "history")]
            except (OSError, ValueError):  # being written
                return False
            return not any(found[at].get(key) for at, key in ((0, "entries"), (1, "likes"), (1, "combos"), (2, "scans")))

        empty, agreed = until(emptied), fresh.settings().get("disclaimer_accepted")
        record(step, "示例坏人" in names and "心动小鹿" in guests and shown and bool(pressed) and said and empty and not agreed,
               f"before: {names}, {guests}, row shown {shown}; question opened {bool(asked)}, pressed {pressed!r}, log line {said}; "
               f"files empty {empty}, 使用声明 agreed {agreed!r}; blacklist.json {fresh.list_file()[:120]!r}")
        kept = backup_files(fresh)
        lost = [name for name, held in older.items() if kept.get(name) != held]
        old_list = [name for name, held in kept.items() if "blacklist" in name and "示例坏人".encode() in held]
        old_guests = [name for name, held in kept.items() if "likes" in name and "心动小鹿".encode() in held]
        record("清空数据 keeps the old data in backups", bool(old_list and old_guests) and not lost,
               f"示例坏人 in {old_list}, 心动小鹿 in {old_guests}; copies changed or gone: {lost}; all: {sorted(kept)}")
        # A new app again: 使用声明, 环境测试's card and 欢迎使用 come as on a new PC, then the page shows nobody.
        time.sleep(1.5)
        print("清空数据's own app: after 清空", flush=True)
        agree(fresh)
        first_start(fresh)
        reached = open_tab(fresh, "黑名单")
        left = [name for name in names if row_shown(fresh, name, 1)]
        record("清空数据: 黑名单's page shows nobody after", reached and not left, f"page reached {reached}; rows still shown {left}")
        fresh.snapshot("after-reset")
    finally:
        if fresh.proc.poll() is None:
            fresh.proc.kill()
        notes.extend(["--- 清空数据's own app.log", fresh.log_text()])


def settings_sections(app: App) -> None:
    """Every section of 设置 and every button in it (清空数据 left out; 导出 has its own check)."""
    for section in ("常规", "帮助", "关于"):
        if not open_settings(app, section):
            record(f"设置 › {section}", False, "not reachable")
            continue
        record(f"设置 › {section}", True, "shown")
        click_buttons(app, f"设置/{section}")


def capture_hotkey(app: App) -> None:
    """The hotkey box takes a new key as it is pressed (MainWindow._take_hotkey), and the new key starts a check."""
    app.front()
    app.open_panel()
    box = app.main.ButtonControl(Name="快捷键", searchDepth=30)
    if not box.Exists(3, 0.5):
        record("hotkey box takes Alt+2", False, "UIAutomation does not see the box")
        return
    click(*center(box))
    time.sleep(0.8)
    send(key(0x12), key(0x32), key(0x32, True), key(0x12, True))  # Alt+2
    end, saved = time.time() + 5, None
    while time.time() < end and saved != "Alt+2":
        saved = app.settings().get("hotkey")
        time.sleep(0.3)
    record("hotkey box takes Alt+2", saved == "Alt+2", f"settings.json hotkey={saved!r}")
    if saved != "Alt+2":
        return
    time.sleep(1.5)  # registered again on the next turns of the window's timer
    start = len(app.log_text())
    send(key(0x12), key(0x32), key(0x32, True), key(0x12, True))
    ok = app.wait_log("Hotkey: 检查", start, 10)
    record("new hotkey Alt+2 starts a check", ok, f"log after the press: {app.log_text()[start:].strip()[-300:]!r}")


def bare(app: App) -> None:
    rect = wintypes.RECT()
    user32.GetWindowRect(app.hwnd, ctypes.byref(rect))
    missed = []
    for i in range(1, 6):
        for j in range(1, 5):
            x = rect.left + (rect.right - rect.left) * i // 6
            y = rect.top + 40 + (rect.bottom - rect.top - 40) * j // 5
            where = app.under(x, y)
            if not where.startswith(("main window", "app window")):
                missed.append(f"({x},{y}) {where}")
    record("clicks on a 5x4 grid reach the main window", not missed, "; ".join(missed[:4]) or "all 20 points")
    hung = bool(user32.IsHungAppWindow(app.hwnd))
    record("the window's thread answers", answers(app.hwnd) and not hung, f"IsHungAppWindow {hung}")
    windows = set(own_windows(app.proc.pid))
    start = len(app.log_text())
    send(key(0x12), key(0x31), key(0x31, True), key(0x12, True))  # Alt+1
    end, card = time.time() + 10, []
    while time.time() < end and not card and "Hotkey: 检查" not in app.log_text()[start:]:
        card = [h for h in own_windows(app.proc.pid) if h not in windows]
        time.sleep(0.5)
    logged = "Hotkey: 检查" in app.log_text()[start:]
    record("hotkey Alt+1 starts a check", bool(card) or logged,
           f"new windows {[window_info(h) for h in card]}, log line {logged}, log after: {app.log_text()[start:].strip()[-200:]!r}")


def guarded(step, app: App, *args) -> None:
    """One step; an exception in it is a FAIL in the table, and the next steps still run."""
    try:
        step(app, *args)
    except Exception as error:  # noqa: BLE001 - the report must still be written
        where = traceback.extract_tb(error.__traceback__)[1:]
        record(f"{step.__name__} crashed", False, f"{error!r}"[:300] + " at " + " < ".join(f"{f.name}:{f.lineno}" for f in reversed(where))[:300])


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
        time.sleep(3)  # start-up work on the window's thread settles
        agree(app)
        guarded(first_start, app)
        user32.SetForegroundWindow(app.hwnd)
        app.snapshot("start")
        evidence(app, "after start")
        if "--bare" in sys.argv[4:]:
            bare(app)
            evidence(app, "at the end")
            return finish(app)
        keys = app.log_text()
        notes.append("hotkey lines in the log: " + repr([ln for ln in keys.splitlines() if "otkey" in ln]))
        # 显示 first (完整模式 lets 方式 pick 自动), then 方式 both ways, then 显示 back.
        change_segment(app, "完整模式", "safe_mode", False)
        change_segment(app, "自动", "auto_capture", True)
        change_segment(app, "手动", "auto_capture", False)
        change_segment(app, "基础模式", "safe_mode", True)
        app.snapshot("after-segments")
        guarded(open_dialog, app)
        guarded(open_dialog, app, "直播模式说明")
        # 直播模式 on and off again (the panel's third row): settings.json stream_mode "on" / "".
        guarded(change_segment, app, "开启", "stream_mode", "on")
        guarded(change_segment, app, "关闭", "stream_mode", "")
        app.front()
        guarded(click_buttons, app)
        guarded(click_pages, app)
        guarded(export_logs, app)
        guarded(export_data, app)
        guarded(settings_sections, app)
        guarded(clear_cancelled, app)
        guarded(sort_names, app)
        guarded(sort_names, app, "最近遇到")
        guarded(eye, app)
        # Every button of the other dialogs a page opens, while 嘉宾 has two guests (添加组合 needs two).
        guarded(dialog_buttons, app, "嘉宾", "添加嘉宾", set(PLAY))
        guarded(dialog_buttons, app, "嘉宾", "添加组合", set(PLAY))
        guarded(dialog_buttons, app, "黑名单", "添加", set())
        # 从剪贴板粘贴 puts in whatever 复制名字 left on the clipboard, so 导入 is left to finish_import.
        guarded(dialog_buttons, app, "黑名单", "批量导入", {"导入"})
        guarded(finish_add, app)
        guarded(finish_import, app)
        guarded(row_menus, app)
        guarded(guest_menus, app)
        guarded(finish_guest, app)
        guarded(dialog_buttons, app, "嘉宾", "场景管理", set(PLAY))
        guarded(preview_plays, app)
        guarded(upload_song, app)
        app.front()
        guarded(press_hotkey, app)
        guarded(capture_hotkey, app)
        guarded(tray, app)
        evidence(app, "at the end")
        app.snapshot("end")
        guarded(tray_quit, app)
    finally:
        if app.proc.poll() is None:
            app.proc.kill()
    # Last, in a data folder of its own: it takes everything away.
    guarded(clear_confirmed, app, exe)
    return finish(app)


def finish(app: App) -> int:
    lines = ["### Real input on the main window", "", "| step | result | detail |", "|---|---|---|"]
    for name, ok, detail in results:
        verdict = "PASS" if ok else f"known gap: {KNOWN_GAPS[name]}" if name in KNOWN_GAPS else "**FAIL**"
        lines.append(f"| {name} | {verdict} | {detail.replace('|', '/')[:400]} |")
    lines += ["", "<details><summary>evidence</summary>", "", "```", *notes, "", "--- app.log", app.log_text(), "```",
              "", "</details>"]
    report = "\n".join(lines)
    (app.out / "report.md").write_text(report, encoding="utf-8")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(report + "\n")
    failed = [name for name, ok, _ in results if not ok and name not in KNOWN_GAPS]
    known = [name for name, ok, _ in results if not ok and name in KNOWN_GAPS]
    for name, ok, _ in results:
        if ok and name in KNOWN_GAPS:
            print(f"NOW PASSES (take it off KNOWN_GAPS): {name}")
    # The failures alone, for the last lines of the job's log (the report's own host may be out of reach).
    with open(app.out / "failures.txt", "a", encoding="utf-8") as f:
        f.writelines(f"FAIL {name}: {detail[:300]}\n" for name, ok, detail in results if not ok and name not in KNOWN_GAPS)
        f.writelines(f"KNOWN GAP {name}: {KNOWN_GAPS[name]}\n" for name in known)
        f.write(f"{len(results) - len(failed) - len(known)} passed, {len(failed)} failed, {len(known)} known gaps\n")
    print(f"{len(results) - len(failed) - len(known)} passed, {len(failed)} failed: {failed}; known gaps: {known}")
    return 1 if failed or not results else 0


if __name__ == "__main__":
    sys.exit(main())
