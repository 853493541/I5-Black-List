r"""Do 直播姬 and OBS run on a Windows machine with no graphics card and no account? (stream-probe.yml)

    python -I stream_probe.py livehime|obs <work folder>

Prints what it finds, and pictures of the screen as base64 (=== PNG-BASE64 name ... === PNG-END), for sessions that can read
the log but not the run's artifacts.
"""

import base64
import ctypes
import io
import json
import os
import subprocess
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

from PIL import Image, ImageGrab

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # -I leaves PYTHONIOENCODING out
ctypes.windll.shcore.SetProcessDpiAwareness(2)
AGENT = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"}


def get(url: str) -> bytes:
    with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=120) as answer:
        return answer.read()


def show(name: str, picture: Image.Image, width: int = 1280) -> None:
    picture = picture.convert("RGB")
    picture.thumbnail((width, width))
    data = io.BytesIO()
    picture.save(data, "JPEG", quality=70)
    print(f"=== PNG-BASE64 {name}\n{base64.b64encode(data.getvalue()).decode()}\n=== PNG-END", flush=True)


def powershell(line: str) -> str:
    done = subprocess.run(["powershell", "-NoProfile", "-Command", line], capture_output=True, timeout=120)
    return done.stdout.decode("utf-8", "replace").strip() or done.stderr.decode("utf-8", "replace").strip()


def windows() -> str:
    import uiautomation as auto

    return "; ".join(f"{w.Name!r} {w.ClassName} pid {w.ProcessId} {w.BoundingRectangle}" for w in auto.GetRootControl().GetChildren())


def livehime(work: Path) -> None:
    answer = json.loads(get("https://api.live.bilibili.com/xlive/app-blink/v1/liveVersionInfo/getHomePageLiveVersion?system_version=2"))
    print(json.dumps(answer, ensure_ascii=False)[:1500])
    url = next(str(v) for v in answer["data"].values() if str(v).startswith("http") and ".exe" in str(v))
    setup = work / "livehime-setup.exe"
    setup.write_bytes(get(url))
    print(f"{url}: {setup.stat().st_size / 1e6:.0f} MB")
    print(powershell(f"$env:PSModulePath = [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine'); Get-AuthenticodeSignature '{setup}' | Format-List Status,StatusMessage,SignerCertificate | Out-String"))
    started = time.time()
    # An Inno Setup installer with a window of its own: asked to be silent, and where it still waits, its 立即安装 clicked.
    process = subprocess.Popen([str(setup), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"])
    try:
        print(f"installer, silent: exit {process.wait(60)} after {time.time() - started:.0f} s")
    except subprocess.TimeoutExpired:
        show("installer-asks", ImageGrab.grab(), 800)
        ctypes.windll.user32.SetCursorPos(957, 610)
        for flag in (2, 4):  # left down, left up
            ctypes.windll.user32.mouse_event(flag, 0, 0, 0, 0)
        try:
            print(f"installer, clicked: exit {process.wait(150)} after {time.time() - started:.0f} s")
        except subprocess.TimeoutExpired:
            print("the installer is still up")
            show("installer-after", ImageGrab.grab(), 800)
    roots = [Path(os.environ[k]) for k in ("ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "APPDATA")]
    found = [exe for root in roots for exe in root.glob("**/livehime*.exe")]
    print("installed:", [str(f) for f in found])
    if not found:
        show("no-exe", ImageGrab.grab())
        return
    exe = min(found, key=lambda f: len(f.parts))
    # What it captures windows with: OBS's own parts, by file name, version and what they hold.
    for part in sorted(exe.parent.glob("**/*.dll")):
        if any(word in part.name.lower() for word in ("obs", "capture", "winrt", "wgc", "d3d11")):
            held = part.read_bytes()
            says = [word for word in (b"GraphicsCaptureItem", b"IsBorderRequired", b"PrintWindow", b"BitBlt", b"WS_EX_NOACTIVATE",
                                      b"obs-studio", b"window_capture", b"winrt_capture") if word in held or word.decode().encode("utf-16-le") in held]
            print("part:", part.relative_to(exe.parent), f"{len(held) / 1024:.0f} KB", says)
    if not any(b"livehime" in line for line in subprocess.check_output("tasklist").splitlines()):
        subprocess.Popen([str(exe)], cwd=str(exe.parent))
    for seconds in (15, 45):
        time.sleep(seconds)
        print(f"windows after {seconds} s more:", windows())
        show(f"livehime-{seconds}", ImageGrab.grab())
    print(subprocess.check_output("tasklist").decode("mbcs", "replace").count("livehime"), "livehime processes")
    data = Path(os.environ["LOCALAPPDATA"]) / "bililive"
    print("its data:", [str(f.relative_to(data)) for f in data.glob("**/*") if f.is_file()][:80])
    log = data / "User Data/bililive_debug.log"
    if log.exists():
        text = log.read_text("utf-8", "replace").splitlines()
        print(f"log: {len(text)} lines; the first and last:", *text[:15], "...", *text[-40:], sep="\n")
        print("scene lines:", *[line for line in text if "game_and_widnow_info" in line][-3:], sep="\n")


def obs(work: Path) -> None:
    import websocket

    release = json.loads(get("https://api.github.com/repos/obsproject/obs-studio/releases/latest"))
    asset = next(a for a in release["assets"] if "windows" in a["name"].lower() and a["name"].lower().endswith("x64.zip"))
    print(release["tag_name"], asset["name"], f"{asset['size'] / 1e6:.0f} MB")
    zipfile.ZipFile(io.BytesIO(get(asset["browser_download_url"]))).extractall(work / "obs")
    exe = next((work / "obs").glob("**/obs64.exe"))
    config = exe.parents[2] / "config/obs-studio"
    (config / "plugin_config/obs-websocket").mkdir(parents=True)
    for name in ("global.ini", "user.ini"):
        (config / name).write_text("[General]\nFirstRun=true\nEnableAutoUpdates=false\n", encoding="utf-8")
    (config / "plugin_config/obs-websocket/config.json").write_text(json.dumps(
        {"alerts_enabled": False, "auth_required": False, "first_load": False, "server_enabled": True, "server_port": 4455}))
    subprocess.Popen(["notepad.exe"])
    subprocess.Popen([str(exe), "--portable", "--multi", "--disable-shutdown-check", "--disable-updater"], cwd=str(exe.parent))
    link = None
    for _ in range(40):
        time.sleep(1.5)
        try:
            link = websocket.create_connection("ws://127.0.0.1:4455", timeout=20)
            break
        except OSError:
            continue
    print("windows:", windows())
    show("obs-desktop", ImageGrab.grab())
    if link:
        print("hello:", link.recv()[:300])
        link.send(json.dumps({"op": 1, "d": {"rpcVersion": 1, "eventSubscriptions": 0}}))
        print("identified:", link.recv()[:200])

        def ask(kind: str, **data: object) -> dict:
            link.send(json.dumps({"op": 6, "d": {"requestType": kind, "requestId": kind, "requestData": data}}))
            while True:
                got = json.loads(link.recv())
                if got["op"] == 7:
                    return got["d"]

        print("version:", ask("GetVersion").get("responseData", {}).get("obsVersion"))
        scene = ask("GetCurrentProgramScene")["responseData"]["currentProgramSceneName"]
        made = ask("CreateInput", sceneName=scene, inputName="notepad", inputKind="window_capture",
                   inputSettings={"method": 2, "client_area": True, "cursor": False})
        print("input:", made)
        choices = ask("GetInputPropertiesListPropertyItems", inputName="notepad", propertyName="window")["responseData"]["propertyItems"]
        print("windows OBS offers:", choices)
        pick = next(c["itemValue"] for c in choices if "notepad" in c["itemValue"].lower())
        ask("SetInputSettings", inputName="notepad", inputSettings={"window": pick})
        time.sleep(4)
        for source in ("notepad", scene):
            shot = ask("GetSourceScreenshot", sourceName=source, imageFormat="png")
            print(source, shot.get("requestStatus"))
            if shot.get("responseData"):
                picture = Image.open(io.BytesIO(base64.b64decode(shot["responseData"]["imageData"].split(",")[1])))
                print(f"{source}: {picture.size}, colours {picture.convert('RGB').getextrema()}")
                show(f"obs-{source}", picture, 640)
        print("stats:", ask("GetStats").get("responseData"))
    for log in (config / "logs").glob("*.txt"):
        print(*[line for line in log.read_text("utf-8", "replace").splitlines() if any(
            word in line for word in ("Adapter", "D3D11", "WGC", "wgc", "capture", "rror", "ailed"))][:40], sep="\n")


if __name__ == "__main__":
    folder = Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    {"livehime": livehime, "obs": obs}[sys.argv[1]](folder)
