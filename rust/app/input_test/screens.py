"""Pictures of the Rust app's pages and dialogs, named as v1.0.1's tools/ui_shots.py names its own, for compare.py.

The exe starts in a data folder of its own, from a copy of the made-up v1.0.1 folder that ui_shots.py seeds (the
preview copies it at its first start), at 150 % (SLINT_SCALE_FACTOR), and is driven by real clicks where
UIAutomation puts its controls. Each picture is the window's client area, the mouse out of the way. Silent.

    python screens.py <exe> <v1 data folder (holds BlackListDetect)> <empty folder for APPDATA> <out folder>

The exe must be built with the `a11y` feature. Made-up names only (ui_shots.py's).
"""

import shutil
import subprocess
import sys
import time
from ctypes import byref, wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import drive  # noqa: E402  (per-monitor DPI awareness, the helpers)
from drive import App, auto, center, click, key, own_windows, right_click, send, user32  # noqa: E402
from PIL import ImageGrab  # noqa: E402

SCALE = "1.5"
taken: list[str] = []
missed: list[str] = []


def client(hwnd: int):
    """The window's client area: v1.0.1's shots are its widgets, without the system's frame."""
    rect = wintypes.RECT()
    user32.GetClientRect(hwnd, byref(rect))
    corner = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, byref(corner))
    return ImageGrab.grab(bbox=(corner.x, corner.y, corner.x + rect.right, corner.y + rect.bottom), all_screens=True)


def shoot(hwnd: int, name: str, out: Path) -> None:
    drive.move(2, 2)  # no hover on what is photographed
    time.sleep(0.6)
    client(hwnd).save(out / f"{name}.png")
    taken.append(name)
    print(f"shot {name}", flush=True)


def new_window(app: App, before: set[int], budget: float = 5) -> int | None:
    end = time.time() + budget
    while time.time() < end:
        new = [h for h in own_windows(app.proc.pid) if h not in before and h != app.hwnd]
        if new:
            time.sleep(1.0)  # drawn
            return new[0]
        time.sleep(0.3)
    return None


def close(hwnd: int) -> None:
    user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE
    end = time.time() + 5
    while time.time() < end and user32.IsWindowVisible(hwnd):
        time.sleep(0.3)


def dialog(app: App, control, name: str, out: Path) -> None:
    """Click `control` and photograph the window it opens."""
    if control is None or not control.Exists(2, 0.3):
        missed.append(f"{name}: its button is not there")
        return
    before = set(own_windows(app.proc.pid))
    click(*center(control))
    hwnd = new_window(app, before)
    if hwnd is None:
        missed.append(f"{name}: no window opened")
        return
    shoot(hwnd, name, out)
    close(hwnd)


def pages(app: App, out: Path) -> None:
    tabs = [c.Name for c, _ in auto.WalkControl(app.main, maxDepth=30)
            if c.ControlTypeName == "TabItemControl" and c.Name and c.Name not in drive.SEGMENTS]
    print(f"page tabs: {tabs}", flush=True)
    for tab in dict.fromkeys(tabs):
        if tab == "设置":
            for section in ("常规", "帮助", "关于"):
                if drive.open_settings(app, section):
                    shoot(app.hwnd, f"page_设置_{section}", out)
                else:
                    missed.append(f"page_设置_{section}: not reachable")
            continue
        if drive.open_tab(app, tab):
            shoot(app.hwnd, f"page_{tab}", out)
        else:
            missed.append(f"page_{tab}: not reachable")


def panel(app: App, out: Path) -> None:
    app.front()
    if app.open_panel():
        shoot(app.hwnd, "header_检查", out)
    else:
        missed.append("header_检查: the panel does not open")
    for name in ("显示说明", "直播模式说明"):
        app.front()
        app.open_panel()
        dialog(app, app.main.ButtonControl(Name=name, searchDepth=30), f"dlg_{name}", out)


def page_dialogs(app: App, out: Path) -> None:
    for tab, button, name in (("黑名单", "添加", "dlg_添加黑名单"), ("黑名单", "批量导入", "dlg_批量导入"),
                              ("嘉宾", "添加嘉宾", "dlg_添加嘉宾"), ("嘉宾", "添加组合", "dlg_添加组合"),
                              ("嘉宾", "场景管理", "dlg_场景管理")):
        if not drive.open_tab(app, tab):
            missed.append(f"{name}: tab {tab} not reachable")
            continue
        control = app.main.ButtonControl(Name=button, searchDepth=30)
        if button == "添加" and not control.Exists(2, 0.3):
            control = app.main.ButtonControl(Name="add", searchDepth=30)  # the list's + when it has rows
        dialog(app, control, name, out)
    if drive.open_settings(app, "关于"):
        dialog(app, app.main.ButtonControl(Name="查看", searchDepth=30), "dlg_使用声明", out)


def menu_dialogs(app: App, out: Path) -> None:
    """编辑 from a row's right-click menu: 黑名单's second entry (as ui_shots.py edits) and 心动小鹿."""
    for tab, row, name in (("黑名单", "路过的捣蛋鬼", "dlg_编辑黑名单"), ("嘉宾", "心动小鹿", "dlg_编辑嘉宾")):
        if not drive.open_tab(app, tab):
            missed.append(f"{name}: tab {tab} not reachable")
            continue
        target = app.main.ListItemControl(Name=row, searchDepth=30)
        if not target.Exists(2, 0.3):
            missed.append(f"{name}: no row {row}")
            continue
        right_click(*center(target))
        time.sleep(0.8)
        dialog(app, app.main.ButtonControl(Name="编辑", searchDepth=30), name, out)
        send(key(0x1B), key(0x1B, True))


def main() -> int:
    exe, v1_data, home, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4])
    out.mkdir(parents=True, exist_ok=True)
    home.mkdir(parents=True, exist_ok=True)
    copied = (v1_data / "BlackListDetect").is_dir()
    if copied:
        shutil.copytree(v1_data / "BlackListDetect", home / "BlackListDetect", dirs_exist_ok=True)
    else:
        print(f"no v1.0.1 data folder at {v1_data}: the Rust app starts empty")
    env = dict(drive.os.environ, APPDATA=str(home), LOCALAPPDATA=str(home), USERPROFILE=str(home),
               BLACKLIST_DETECT_SILENT="1", SLINT_SCALE_FACTOR=SCALE)
    env.pop("BLACKLIST_DETECT_SOUND", None)
    app = App.__new__(App)
    app.home, app.out, app.data = home, out, home / drive.FOLDER
    app.log, app.main, app.hwnd = home / drive.FOLDER / "logs" / "app.log", None, 0
    app.proc = subprocess.Popen([exe], env=env, cwd=str(home))
    try:
        if not app.find_main():
            print("the main window did not show within 60 s")
            return 1
        time.sleep(3)
        if not copied:
            drive.agree(app)  # a new data folder: 使用声明 asks first
        # then 环境测试's card (also after an update from v1.0.1) and, on a new PC, 欢迎使用: over the main window until answered
        drive.first_start(app, guide=not copied)
        app.front()
        for step in (pages, panel, page_dialogs, menu_dialogs):
            try:
                step(app, out)
            except Exception as error:  # noqa: BLE001 - the other pictures are still taken
                missed.append(f"{step.__name__} crashed: {error!r}"[:300])
    finally:
        if app.proc.poll() is None:
            app.proc.kill()
    print(f"{len(taken)} pictures; not taken: {missed}")
    (out / "missed.txt").write_text("\n".join(missed), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
