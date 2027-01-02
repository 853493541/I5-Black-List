"""Self-update check on Windows: 2.0 as built for release finds, downloads, checks, installs and starts a newer version.

    python tools/self_update_check.py make --app-exe old.exe --newer-exe new.exe --v1-zip BlackListDetect-v1.0.1-full.zip \
        --onnxruntime onnxruntime.dll --models models --out kit
    python tools/self_update_check.py run --kit kit --out report

`make` lays both versions out with build/make_rust_release.py. The app has no setting that points its updater elsewhere,
so nothing can switch one on in a player's copy: the kit's exe is the release's exe with two public keys inside it
overwritten, byte for byte, by throwaway ones of the same length (as tools/upgrade_check.py does in v1.0.1's updater.py):
the release key, and the key of one TLS root. A release exe has neither, which `run` also shows: the exe with its own
release key refuses the kit's update. build/make_rust_release.py refuses to release an exe without the real key.

`run` needs psutil and pillow only, on any Windows PC (the Windows 10 machine too). It starts a proxy on this PC, named
to the app by HTTPS_PROXY, that answers as github.com and as every download address, so nothing public is asked. Each
case has a release folder, under a Chinese path, and an APPDATA of its own, with the lists v1.0.1's own code made
(300 黑名单, 425 嘉宾, songs; made-up names). Silent. Buttons are found by their color and clicked with the real mouse.
Writes out/report.json, out/report.md and pictures; exit 0 when every check holds.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import shutil
import ssl
import subprocess
import sys
import threading
import time
import traceback
import zipfile
from pathlib import Path
from socketserver import StreamRequestHandler, ThreadingTCPServer

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools"))
import upgrade_check as up  # noqa: E402

FOLDER, LAUNCHER, APP_EXE = up.FOLDER, up.LAUNCHER, up.APP_EXE
RELEASE_KEY = b"N4neQZQZcRKxH5DP/85SZr1cCq3s2sMaZFzG3lCiO14="  # rust/data/src/update/mod.rs PUBLIC_KEY
# ISRG Root X2's public key as webpki-roots carries it in the exe (an uncompressed P-384 point).
TLS_ROOT_KEY = base64.b64decode(
    "BM2b1Z+AgwrsCUrzFko+XM93rN5nBQ0dB7bcFvtaixTb4nFgxLpFlRGJjuoG3/cqFhykucXFMuAD4B6CGDiL10XYCmpu5gB3+wJRfSLYCm6aW3ff8PpB7DncdcpoBwwf6g==")
HOSTS = ("github.com", "gh-proxy.org", "ghproxy.net", "cdn.gh-proxy.org", "edgeone.gh-proxy.org", "ghfast.top", "wget.la")
MANIFEST = f"https://github.com/{up.GH_REPO}/releases/latest/download/version.json"
DOWNLOADS = f"https://github.com/{up.GH_REPO}/releases/download/"
ACCENT = (0x6A, 0xA6, 0xF0)  # 蓝色, 深色 (ui/kit/palettes.slint blue-dark accent): what v1.0.1's filled settings choose
TOAST = (0x2D, 0x32, 0x3B)  # the 黑名单 page's toast in 深色 (ui/list/page.slint)
# Settings the app keeps up to date as it runs; every other one must stay.
MOVING = {"env_checked", "window_geometry", "window_size", "panel_pos", "column_widths"}
MARKS = ("update.new", "update.part", "update.old", "update.check", "update.starting", "update.tries", "update.result")


class Problem(Exception):
    """A step that did not happen, with what was seen instead."""


# ---- make


def swap(data: bytes, old: bytes, new: bytes, what: str) -> bytes:
    """data with old overwritten by new wherever it is; both the same length, and old there at least once."""
    if len(old) != len(new) or old not in data:
        raise SystemExit(f"The exe does not hold {what}: is it the app's release build?")
    return data.replace(old, new)


def tls_identity(folder: Path) -> bytes:
    """A throwaway root key and a server certificate for HOSTS signed with it in ISRG Root X2's name; the root's public half."""
    from datetime import datetime, timedelta, timezone

    from cryptography import x509
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat, PublicFormat
    from cryptography.x509.name import _ASN1Type
    from cryptography.x509.oid import NameOID

    root, leaf = ec.generate_private_key(ec.SECP384R1()), ec.generate_private_key(ec.SECP256R1())
    # Matched byte for byte with the root's name, which is in PrintableString.
    named = [(NameOID.COUNTRY_NAME, "US"), (NameOID.ORGANIZATION_NAME, "Internet Security Research Group"), (NameOID.COMMON_NAME, "ISRG Root X2")]
    issuer = x509.Name([x509.NameAttribute(oid, text, _ASN1Type.PrintableString) for oid, text in named])
    now = datetime.now(timezone.utc)
    cert = (x509.CertificateBuilder().subject_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "self-update-check")]))
            .issuer_name(issuer).public_key(leaf.public_key()).serial_number(x509.random_serial_number())
            .not_valid_before(now - timedelta(days=2)).not_valid_after(now + timedelta(days=90))
            .add_extension(x509.SubjectAlternativeName([x509.DNSName(host) for host in HOSTS]), critical=False)
            .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
            .sign(root, hashes.SHA384()))
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "server.pem").write_bytes(cert.public_bytes(Encoding.PEM) + leaf.private_bytes(
        Encoding.PEM, PrivateFormat.PKCS8, NoEncryption()))
    return root.public_key().public_bytes(Encoding.X962, PublicFormat.UncompressedPoint)


def package(out: Path, exe: Path, version: str, launcher: Path, pem: Path, public: str, notes: list[str], args: argparse.Namespace) -> None:
    subprocess.run([sys.executable, str(REPO / "build" / "make_rust_release.py"), "--version", version, "--app-exe", str(exe),
                    "--onnxruntime", str(args.onnxruntime), "--models", str(args.models), "--launcher", str(launcher),
                    "--key", str(pem), "--public-key", public, "--out", str(out), "--notes", *notes], check=True)


def make(args: argparse.Namespace) -> int:
    kit, work = args.out.resolve(), args.out.resolve().parent / "self-update-work"
    for folder in (kit, work):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
    pristine = up.unpack_v1(args.v1_zip, work / "v1.0.1")
    v1 = up.V1Runtime(pristine, work)
    env = up.env_for(work)
    data = kit / "data" / FOLDER
    data.mkdir(parents=True)
    v1.run("fill", str(data), env=env)
    v1.run("guests", str(data), env=env)

    pem, public, key = up.keygen()
    (work / "key.pem").write_bytes(pem)
    root_key = tls_identity(kit / "tls")
    exes = {}
    for name, source in (("old", args.app_exe), ("new", args.newer_exe)):
        tls_only = swap(source.read_bytes(), TLS_ROOT_KEY, root_key, "the TLS root's key")
        if name == "old":
            (kit / "release-key.exe").write_bytes(tls_only)
        exes[name] = work / f"{name}.exe"
        exes[name].write_bytes(swap(tls_only, RELEASE_KEY, public.encode("ascii"), "the release key"))
    # Players who came from v1.0.1 keep its launcher (an update zip carries none); a full download has this checkout's.
    (kit / "launchers").mkdir()
    shutil.copyfile(pristine / LAUNCHER, kit / "launchers" / "v1.0.1.exe")
    shutil.copyfile(args.launcher, kit / "launchers" / "built.exe")
    package(work / "old", exes["old"], args.version, pristine / LAUNCHER, work / "key.pem", public, [], args)
    package(work / "new", exes["new"], args.newer, pristine / LAUNCHER, work / "key.pem", public, ["示例更新一", "示例更新二"], args)
    with zipfile.ZipFile(work / "old" / f"{FOLDER}-{args.version}-full.zip") as bundle:
        bundle.extractall(kit / "app")
    feed = kit / "feed"
    feed.mkdir()
    update = f"{FOLDER}-{args.newer}-update.zip"
    for name in ("version.json", "version.json.sig", update):
        shutil.copyfile(work / "new" / name, feed / name)
    # The same version.json signed with another key: what a forged update has.
    (feed / "forged.sig").write_text(base64.b64encode(up.keygen()[2].sign((feed / "version.json").read_bytes())).decode(), encoding="ascii")
    (kit / "kit.json").write_text(json.dumps({"old": args.version, "new": args.newer, "zip": update}), encoding="utf-8")
    shutil.rmtree(work, ignore_errors=True)
    print(f"{kit}: {args.version} -> {args.newer}, {up.size_of(kit) / 1e6:.0f} MB")
    return 0


# ---- the feed


class Feed:
    """A proxy on this PC that answers as every host of HOSTS, over TLS with the kit's certificate."""

    def __init__(self, kit: Path) -> None:
        about = json.loads((kit / "kit.json").read_text(encoding="utf-8"))
        folder = kit / "feed"
        self.manifest, self.sig = (folder / "version.json").read_bytes(), (folder / "version.json.sig").read_bytes()
        self.forged, self.zip = (folder / "forged.sig").read_bytes(), (folder / about["zip"]).read_bytes()
        self.zip_url = f"{DOWNLOADS}{about['new']}/{about['zip']}"
        # offer: nothing | good | forged; package: good | changed | cut.
        self.offer, self.package = "nothing", "good"
        self.asked: list[tuple[str, str]] = []
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(kit / "tls" / "server.pem")
        feed = self

        class Handler(StreamRequestHandler):
            def handle(self) -> None:
                try:
                    feed.serve(self, tls)
                except (OSError, ValueError):
                    pass  # the app closed the connection

        self.server = ThreadingTCPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.proxy = f"http://127.0.0.1:{self.server.server_address[1]}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def serve(self, handler: StreamRequestHandler, tls: ssl.SSLContext) -> None:
        def head(stream) -> list[str]:  # noqa: ANN001
            lines = []
            while line := stream.readline(8192).strip():
                lines.append(line.decode("latin-1"))
            return lines or ["- - -"]

        method, host, _ = head(handler.rfile)[0].split(" ", 2)
        host = host.removesuffix(":443")
        if method != "CONNECT" or host not in HOSTS:
            self.asked.append((host, f"refused: {method}"))
            handler.wfile.write(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
            return
        handler.wfile.write(b"HTTP/1.1 200 Connection established\r\n\r\n")
        with tls.wrap_socket(handler.connection, server_side=True) as inside:
            path = head(inside.makefile("rb"))[0].split(" ")[1]
            # Through a proxy ureq asks for the whole address inside the tunnel too (servers must take both forms).
            path = path.removeprefix(f"https://{host}")
            # A download address of MIRRORS ends in "/" and GitHub's whole address comes right after it.
            url = f"https://github.com{path}" if host == "github.com" else path[1:]
            self.asked.append((host, url.rsplit("/", 1)[-1]))
            body, send = self.answer(url)
            status = "404 Not Found" if body is None else "200 OK"
            inside.sendall(f"HTTP/1.1 {status}\r\nContent-Length: {len(body or b'')}\r\nConnection: close\r\n\r\n".encode() + (body or b"")[:send])
            inside.unwrap()

    def answer(self, url: str) -> tuple[bytes | None, int]:
        """What url gives, and how much of it is sent before the connection ends."""
        body = None
        if url == MANIFEST and self.offer != "nothing":
            body = self.manifest
        elif url == f"{MANIFEST}.sig" and self.offer != "nothing":
            body = self.forged if self.offer == "forged" else self.sig
        elif url == self.zip_url:
            body = self.zip
            if self.package == "changed":
                half = len(body) // 2
                body = body[:half] + bytes([body[half] ^ 0xFF]) + body[half + 1:]
            elif self.package == "cut":
                return body, len(body) // 2
        return body, len(body or b"")

    def zips(self, since: int = 0) -> list[str]:
        """The addresses the zip was asked from."""
        return [host for host, name in self.asked[since:] if name.endswith(".zip")]

    def stop(self) -> None:
        self.server.shutdown()
        self.server.server_close()


# ---- the app on screen


def solid_rects(image, color: tuple[int, int, int], least: int = 300) -> list[tuple[int, int, int, int]]:  # noqa: ANN001
    """The boxes (left, top, right, bottom) of the patches of this color (touching pixels, at least so many)."""
    width, height = image.size
    raw = image.convert("RGB").tobytes()
    found = {i // 3 for i in range(0, len(raw), 3)
             if abs(raw[i] - color[0]) <= 2 and abs(raw[i + 1] - color[1]) <= 2 and abs(raw[i + 2] - color[2]) <= 2}
    rects = []
    while found:
        todo, patch = [found.pop()], []
        while todo:
            at = todo.pop()
            patch.append(at)
            x = at % width
            for near, ok in ((at - 1, x > 0), (at + 1, x < width - 1), (at - width, True), (at + width, True)):
                if ok and near in found:
                    found.remove(near)
                    todo.append(near)
        if len(patch) >= least:
            xs, ys = [at % width for at in patch], [at // width for at in patch]
            rects.append((min(xs), min(ys), max(xs) + 1, max(ys) + 1))
    return sorted(rects, key=lambda r: (r[1], r[0]))


def button(rects: list[tuple[int, int, int, int]], scale: float, width: int) -> list[tuple[int, int, int, int]]:
    """The accent-colored buttons among rects: 32 px high (ui/notices/update.slint PrimaryButton), about width px wide."""
    return [r for r in rects if abs(r[3] - r[1] - 32 * scale) <= 3 and abs(r[2] - r[0] - width * scale) <= 10 * scale]


def retry_button(rects: list, scale: float) -> tuple | None:
    """重试 on 更新失败's card: the only button in the accent color, as the page behind the card is dimmed."""
    found = button(rects, scale, 56)
    return found[0] if len(found) == 1 else None


def now_button(rects: list, scale: float) -> tuple | None:
    """立即更新 on 发现新版本: the card's right edge is under 有更新's, and the button ends 20 px inside it."""
    pills = [r for r in rects if r[1] < 100 * scale and 24 * scale < r[3] - r[1] < 31 * scale]  # 28 px, less the card's shadow
    found = [r for r in button(rects, scale, 84) for pill in pills if r[1] > pill[3] and abs(pill[2] - 20 * scale - r[2]) <= 5 * scale]
    return found[0] if found else None


def toast(rects: list, scale: float) -> tuple | None:
    """The 黑名单 page's toast: 40 px high, as wide as its words and 32 px."""
    return next((r for r in rects if abs(r[3] - r[1] - 40 * scale) <= 3 and r[2] - r[0] > 90 * scale), None)


class Copy:
    """One case: a release folder and a data folder of its own, the app started in them, its log and its window."""

    def __init__(self, name: str, kit: Path, settled: Path | None, work: Path, out: Path, feed: Feed, launcher: str = "v1.0.1") -> None:
        base = work / name
        self.name, self.out, self.feed = name, out, feed
        self.root = base / "模仿者 测试" / FOLDER
        shutil.copytree(kit / "app" / FOLDER, self.root)
        shutil.copyfile(kit / "launchers" / f"{launcher}.exe", self.root / LAUNCHER)
        self.data = base / "AppData" / FOLDER
        shutil.copytree(settled or kit / "data" / FOLDER, self.data)
        self.env = up.env_for(base)
        for key in [key for key in self.env if key.lower() in ("no_proxy", "https_proxy", "all_proxy", "http_proxy")]:
            del self.env[key]
        self.env |= {"HTTPS_PROXY": feed.proxy, "BLACKLIST_DETECT_SILENT": "1"}
        self.log_from = 0
        self.mark()

    def mark(self) -> None:
        """The log is read from here on."""
        path = up.app_log(self.data)
        self.log_from = path.stat().st_size if path.is_file() else 0

    def log(self) -> str:
        path = up.app_log(self.data)
        if not path.is_file():
            return ""
        data = path.read_bytes()
        return data[self.log_from if len(data) >= self.log_from else 0:].decode("utf-8", "replace")

    def start(self) -> None:
        subprocess.Popen([str(self.root / LAUNCHER)], cwd=self.root, env=self.env)

    def stop(self) -> None:
        for proc in launchers(self.root):
            up.kill_tree(proc.pid)
        up.stop_app(self.root)

    def window(self, version: str | None = None) -> int | None:
        """The main window ("模仿者小工具 v2.0.0", as v1.0.1 names its own); with version, only that version's."""
        want = f"模仿者小工具 {version}" if version else "模仿者小工具 "
        pids = {proc.pid for proc in up.app_procs(self.root)}
        return next((hwnd for hwnd, _pid, title in windows(pids) if title.startswith(want)), None)

    def until(self, what: str, condition, budget: float):  # noqa: ANN001, ANN201
        """What condition gives once it is true; a Problem with the evidence when it is not within budget seconds."""
        end = time.monotonic() + budget
        while time.monotonic() < end:
            if got := condition():
                return got
            time.sleep(0.25)
        self.shot("stuck", whole=True)
        seen = {"windows": [title for _h, _p, title in windows({p.pid for p in [*up.app_procs(self.root), *launchers(self.root)]})],
                "marks": self.marks(), "asked of the feed": self.feed.asked[-12:], "log": self.log().splitlines()[-25:]}
        raise Problem(f"{what}: not within {budget:.0f} s\n{json.dumps(seen, ensure_ascii=False, indent=1)}")

    def said(self, text: str, budget: float) -> None:
        self.until(f"app.log says {text!r}", lambda: text in self.log(), budget)

    def opened(self, version: str, budget: float = 180) -> int:
        return self.until(f"the window of {version}", lambda: self.window(version), budget)

    def marks(self) -> list[str]:
        return [name for name in MARKS if (self.root / name).exists()]

    def shot(self, name: str, whole: bool = False):  # noqa: ANN201
        """The screen where the main window is, and the window's scale; also kept as a picture."""
        import ctypes
        from ctypes import wintypes

        from PIL import ImageGrab

        hwnd, rect = self.window(), wintypes.RECT()
        box = None
        if hwnd and not whole:
            ctypes.windll.user32.GetWindowRect(hwnd, ctypes.byref(rect))
            box = (rect.left, rect.top, rect.right, rect.bottom)
        image = ImageGrab.grab(bbox=box, all_screens=box is not None)
        image.save(self.out / f"{self.name}-{name}.png")
        return image, (rect.left, rect.top), (ctypes.windll.user32.GetDpiForWindow(hwnd) / 96 if hwnd else 1.0)

    def front(self) -> int | None:
        """The main window, raised above whatever else is open here, and the mouse off its buttons."""
        import ctypes
        from ctypes import wintypes

        user32, hwnd = ctypes.windll.user32, self.window()
        if hwnd:
            for after in (-1, -2):  # HWND_TOPMOST, HWND_NOTOPMOST
                user32.SetWindowPos(wintypes.HWND(hwnd), wintypes.HWND(after), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010)
            rect = wintypes.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            user32.SetCursorPos(rect.left + 2, rect.bottom - 2)
        return hwnd

    def toast(self, name: str) -> tuple | None:
        self.front()
        image, _at, scale = self.shot(name)
        return toast(solid_rects(image, TOAST), scale)

    def click(self, what: str, find, offset: float = 0.0) -> None:  # noqa: ANN001
        """A real click on the button find picks among the accent-colored patches, or offset px left of its left edge."""
        import ctypes

        user32 = ctypes.windll.user32

        def look() -> tuple[int, int] | None:
            if not self.front():
                return None
            time.sleep(0.4)  # the button loses its under-the-mouse color
            image, (left, top), scale = self.shot(what)
            found = find(solid_rects(image, ACCENT), scale)
            if not found:
                return None
            x = (found[0] + found[2]) // 2 if not offset else found[0] - offset * scale
            return round(left + x), top + (found[1] + found[3]) // 2

        x, y = self.until(f"{what} on screen", look, 40)
        user32.SetCursorPos(x, y)
        time.sleep(0.2)
        user32.mouse_event(0x0002, 0, 0, 0, 0)  # LEFTDOWN
        time.sleep(0.05)
        user32.mouse_event(0x0004, 0, 0, 0, 0)  # LEFTUP


def windows(pids: set[int]) -> list[tuple[int, int, str]]:
    """The visible windows of these processes: handle, process, title."""
    import ctypes
    from ctypes import wintypes

    user32, found = ctypes.windll.user32, []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _lparam):  # noqa: ANN001, ANN202
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids and user32.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(hwnd, title, 256)
            found.append((hwnd, pid.value, title.value))
        return True

    user32.EnumWindows(each, 0)
    return found


def launchers(root: Path) -> list:
    import psutil

    exe = str((root / LAUNCHER).resolve()).lower()
    return [proc for proc in psutil.process_iter(["exe"]) if (proc.info["exe"] or "").lower() == exe]


def close_notice(root: Path) -> int:
    """更新没装上, the launcher's own message, closed as 确定 or Esc does; how many were open."""
    import ctypes

    found = [hwnd for hwnd, _pid, title in windows({proc.pid for proc in launchers(root)}) if title == "模仿者小工具"]
    for hwnd in found:
        ctypes.windll.user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE
    return len(found)


# ---- what must hold


def player_files(data: Path) -> dict[str, object]:
    """The player's own files: each one's SHA-256, and settings.json's settings but the ones the app moves itself."""
    files: dict[str, object] = {rel: sha for rel, sha in up.tree(data).items() if not rel.startswith("updates/")}
    if "settings.json" in files:
        settings = json.loads((data / "settings.json").read_text(encoding="utf-8-sig"))
        files["settings.json"] = {key: value for key, value in settings.items() if key not in MOVING}
    return files


def data_difference(before: dict[str, object], after: dict[str, object]) -> list[str]:
    """The files gone or changed since before. Files added (a dated backup) are no loss."""
    return [f"{rel}: {'gone' if rel not in after else 'changed'}" for rel in before if after.get(rel) != before[rel]]


def folder_hashes(root: Path) -> dict[str, str]:
    """The files of the two folders an update lays over."""
    return {path.relative_to(root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for top in ("runtime", "blacklist_detect") for path in (root / top).rglob("*") if path.is_file()}


def zip_hashes(path: Path) -> dict[str, str]:
    with zipfile.ZipFile(path) as bundle:
        names = [name for name in bundle.namelist() if name.startswith((f"{FOLDER}/runtime/", f"{FOLDER}/blacklist_detect/"))]
        return {name.removeprefix(f"{FOLDER}/"): hashlib.sha256(bundle.read(name)).hexdigest() for name in names}


def need(ok: object, what: str) -> None:
    if not ok:
        raise Problem(what)


def same_data(copy: Copy, before: dict[str, object]) -> None:
    changed = data_difference(before, player_files(copy.data))
    need(not changed, f"the player's files changed: {changed}")


def updated_well(copy: Copy, about: dict, before: dict[str, object], zip_files: dict[str, str]) -> None:
    """The new version, just started by the launcher: whole, told to the launcher, said to the player, the old one gone."""
    old, new = about["old"], about["new"]
    copy.opened(new, 240)
    copy.said(f"==== Start {new} (Rust, windows) ====", 20)
    copy.said("update installed", 30)
    # 环境测试 runs first after an update, its card over the window; the toast comes once it is gone and stays 4 s.
    copy.said(f"Update: the player reads 已更新到 {new}.", 180)
    copy.until("已更新到 on screen", lambda: copy.toast("updated"), 3)
    time.sleep(5)
    need(not copy.toast("updated-later"), "the toast's color is there without a toast: the look for it proves nothing")
    copy.said("After start: confirmed", 180)
    copy.until("the old version's files and the update's marks are gone", lambda: not copy.marks(), 60)
    installed = folder_hashes(copy.root)
    need(installed == zip_files, "the folder is not the new version's, file by file: "
         f"{sorted(rel for rel in installed.keys() | zip_files.keys() if installed.get(rel) != zip_files.get(rel))[:20]}")
    need(not list((copy.data / "updates").glob("*")), "the downloaded zip is still in the data folder")
    need(f"==== Start {old}" not in copy.log().split(f"==== Start {new}", 1)[1], "the old version started again")
    same_data(copy, before)


def second_start(copy: Copy, about: dict, before: dict[str, object]) -> None:
    """Opened again: the new version, with nothing to install and nothing said of an update."""
    copy.stop()
    copy.mark()
    copy.start()
    copy.opened(about["new"])
    copy.said("Update: this is the newest.", 60)
    time.sleep(6)  # past the 3 s after which 已更新到 would show (wiring/life.rs CONFIRM_UPDATE_MS)
    need("已更新到" not in copy.log() and "Update: downloading" not in copy.log(), f"updated again:\n{copy.log()[-2000:]}")
    need(copy.window(about["new"]), "the second start did not stay open")
    same_data(copy, before)


def refused(copy: Copy, feed: Feed, about: dict, before: dict[str, object], tree: dict[str, str]) -> None:
    """Started at a feed whose signature the exe does not trust: no download, and the old version runs on."""
    feed.offer, feed.package, since = "forged" if copy.name == "forged" else "good", "good", len(feed.asked)
    copy.mark()
    copy.start()
    copy.opened(about["old"])
    copy.said("Update: 读不到更新信息，等会儿再试", 90)
    time.sleep(5)
    asked = feed.asked[since:]
    need({host for host, name in asked if name == "version.json.sig"} == set(HOSTS), f"not every address was asked: {asked}")
    need(not feed.zips(since), f"a zip was asked for: {asked}")
    need(copy.window(about["old"]), "the app is not open any more")
    need(not copy.marks() and folder_hashes(copy.root) == tree, f"the folder changed: {copy.marks()}")
    same_data(copy, before)


def clicked_update(copy: Copy, feed: Feed, about: dict, before: dict[str, object], tree: dict[str, str], zip_files: dict[str, str]) -> None:
    """The download cut half way from every address, then a changed zip, each refused with the old version open; 跳过, then
    发现新版本 and 立即更新, and the new version comes back by itself."""
    old = about["old"]

    def still_old(failure: str, zips_from: int) -> None:
        copy.said(f"Update: Failed({failure})", 240)
        need(set(feed.zips(zips_from)) == set(HOSTS), f"the zip was not asked from every address: {feed.asked[zips_from:]}")
        need(copy.window(old) and folder_hashes(copy.root) == tree and not copy.marks(), f"the old version is not as it was: {copy.marks()}")
        need(not list((copy.data / "updates").glob("*")), "part of the zip is left in the data folder")

    feed.offer, feed.package, since = "good", "cut", len(feed.asked)
    copy.mark()
    copy.start()
    copy.opened(old)
    copy.said(f"Update: {about['new']} is out.", 60)
    still_old("DownloadFailed", since)
    feed.package, since = "changed", len(feed.asked)
    copy.click("重试", retry_button)
    still_old("BadDownload", since)
    # 跳过 is 8 px left of 重试 and as wide (ui/notices/update.slint).
    copy.click("跳过", retry_button, offset=8 + 28)
    copy.said("Update: not installed: the window was closed", 10)
    copy.said(f"Update: {about['new']} offered again as 有更新.", 10)
    copy.said("Update: 发现新版本 shown.", 10)
    need("Update: restarting" not in copy.log(), "a refused update restarted the app")
    feed.package, pids = "good", {proc.pid for proc in up.app_procs(copy.root)}
    copy.click("立即更新", now_button)
    copy.said("Update: Staged", 240)
    copy.said(f"Update: restarting into {about['new']}", 10)
    updated_well(copy, about, before, zip_files)
    need(pids.isdisjoint(proc.pid for proc in up.app_procs(copy.root)), "the old version's process is still running")
    second_start(copy, about, before)


def locked_file(copy: Copy, feed: Feed, about: dict, before: dict[str, object], tree: dict[str, str], zip_files: dict[str, str]) -> None:
    """onnxruntime.dll held by another program, which lets others read but not move it: the launcher puts the old version
    back each time, the app stops trying after two restarts and runs on; let go, the next start is the new version."""
    old, new, notices = about["old"], about["new"], 0
    feed.offer, feed.package = "good", "good"
    copy.mark()
    held = copy.root / "blacklist_detect" / "onnxruntime.dll"
    with held.open("rb"):  # Python opens without FILE_SHARE_DELETE
        try:
            held.rename(held.with_suffix(".moved"))
        except PermissionError:
            pass
        else:
            raise Problem("the held file could be moved: this check proves nothing")
        copy.start()

        def gave_up() -> bool:
            nonlocal notices
            notices += close_notice(copy.root)
            return f"Update {new} did not install after 2 restarts" in copy.log()

        copy.until("the app stops restarting into the update", gave_up, 600)
        copy.opened(old, 30)
        copy.shot("stopped-trying")
        need(notices, "the launcher never said 更新没装上")
        need(f"==== Start {new}" not in copy.log(), "the new version ran from a folder it was not laid over whole")
        now = folder_hashes(copy.root)
        need(all(now.get(rel) == sha for rel, sha in tree.items()), "the old version's files are not all back: "
             f"{[rel for rel, sha in tree.items() if now.get(rel) != sha][:20]}")
        time.sleep(5)
        need(copy.window(old), "the old version is not open any more")
        same_data(copy, before)
    copy.stop()
    copy.mark()
    copy.start()
    updated_well(copy, about, before, zip_files)
    second_start(copy, about, before)


def run(args: argparse.Namespace) -> int:
    import ctypes

    ctypes.windll.shcore.SetProcessDpiAwareness(2)  # real pixels for the pictures and the mouse
    kit, out = args.kit.resolve(), args.out.resolve()
    work = out / "work"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    about = json.loads((kit / "kit.json").read_text(encoding="utf-8"))
    tree, zip_files = folder_hashes(kit / "app" / FOLDER), zip_hashes(kit / "feed" / about["zip"])
    feed = Feed(kit)
    results: dict[str, str] = {}

    def case(name: str, copy: Copy, step, *extra) -> bool:  # noqa: ANN001
        print(f"{time.strftime('%H:%M:%S')} {name}", flush=True)
        began = time.monotonic()
        try:
            step(copy, feed, about, *extra)
            results[name] = ""
        except Exception as error:  # noqa: BLE001 - every case is reported
            results[name] = str(error) if isinstance(error, Problem) else traceback.format_exc()
        finally:
            copy.stop()
            shutil.copyfile(up.app_log(copy.data), out / f"{copy.name}-app.log") if up.app_log(copy.data).is_file() else None
        print(f"  {results[name] or 'pass'} ({time.monotonic() - began:.0f} s)", flush=True)
        return not results[name]

    def settle(copy: Copy, _feed: Feed, _about: dict) -> None:
        """The old version's first start on v1.0.1's data, as at a player who updated to it: what it writes then is not the
        update's doing. Nothing newer is out, and nothing is offered."""
        copy.start()
        copy.opened(about["old"])
        copy.said("Update: this is the newest.", 60)
        copy.said("After start: confirmed", 180)
        # Done and kept, or its card would be over every case's window.
        copy.said("环境测试: the sample read right", 180)
        need("Update: downloading" not in copy.log(), "an update was offered with none out")

    first = Copy("settled", kit, None, work, out, feed)
    try:
        if case("The old version runs, and finds nothing newer when nothing is", first, settle):
            before = player_files(first.data)
            need(len(before) > 5 and "blacklist.json" in before and "likes.json" in before, f"no lists to compare: {sorted(before)}")
            new = lambda name, launcher="v1.0.1": Copy(name, kit, first.data, work, out, feed, launcher)  # noqa: E731
            own_key = new("release-key")
            shutil.copyfile(kit / "release-key.exe", own_key.root / APP_EXE)
            own_tree = folder_hashes(own_key.root)
            case("An exe with the real release key refuses this kit's update", own_key, refused, before, own_tree)
            case("A forged signature is refused, and the old version runs on", new("forged"), refused, before, tree)
            case("A cut and a changed download are refused; 立即更新 then installs, restarts and keeps the data", new("clicked"),
                 clicked_update, before, tree, zip_files)
            for launcher in ("v1.0.1", "built"):
                case(f"A locked file leaves the old version working, and the next start updates ({launcher} launcher)",
                     new(f"locked-{launcher}", launcher), locked_file, before, tree, zip_files)
    finally:
        feed.stop()
    strangers = sorted({host for host, _name in feed.asked if host not in HOSTS})
    lines = [f"### Self-update check {about['old']} -> {about['new']}", "", "| Check | |", "|---|---|"]
    lines += [f"| {name} | {'FAIL' if why else 'pass'} |" for name, why in results.items()]
    lines += [f"\n**{name}**\n```\n{why[:6000]}\n```" for name, why in results.items() if why]
    lines += [f"\nOther hosts asked for (refused): {strangers}"] if strangers else []
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "report.json").write_text(json.dumps({**about, "checks": results, "strangers": strangers}, ensure_ascii=False, indent=1),
                                     encoding="utf-8")
    shutil.rmtree(work, ignore_errors=True)
    print("\n".join(lines))
    return 1 if len(results) < 6 or any(results.values()) else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    steps = parser.add_subparsers(dest="step", required=True)
    making = steps.add_parser("make")
    for name in ("--app-exe", "--newer-exe", "--v1-zip", "--onnxruntime", "--models", "--launcher", "--out"):
        making.add_argument(name, type=Path, required=True)
    making.add_argument("--version", required=True, help="the version --app-exe reports")
    making.add_argument("--newer", required=True, help="the version --newer-exe reports")
    running = steps.add_parser("run")
    running.add_argument("--kit", type=Path, required=True)
    running.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    return make(args) if args.step == "make" else run(args)


if __name__ == "__main__":
    sys.exit(main())
