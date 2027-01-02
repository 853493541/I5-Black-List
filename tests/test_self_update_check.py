"""tools/self_update_check.py, the parts that do not need Windows: the swapped keys, the private feed, the buttons found."""

from __future__ import annotations

import base64
import http.client
import importlib.util
import json
import re
import ssl
import sys
import urllib.error
import urllib.request
from pathlib import Path

import pytest

pytest.importorskip("psutil")
from PIL import Image, ImageDraw  # noqa: E402

from blacklist_detect import updater  # noqa: E402

REPO = Path(__file__).resolve().parent.parent


def _load(name: str, path: Path):  # noqa: ANN202
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


check = _load("self_update_check", REPO / "tools" / "self_update_check.py")


def test_it_stands_on_what_the_app_has() -> None:
    rust = (REPO / "rust" / "data" / "src" / "update" / "mod.rs").read_text(encoding="utf-8")
    assert check.RELEASE_KEY.decode() == updater.PUBLIC_KEY and f'"{updater.PUBLIC_KEY}"' in rust
    assert {re.sub(r"https://|/$", "", prefix) for prefix in re.findall(r'^ {4}"(https://.*/)",$', rust, re.M)} == set(check.HOSTS[1:])
    assert check.MANIFEST in rust and check.DOWNLOADS in rust
    assert len(check.TLS_ROOT_KEY) == 97 and check.TLS_ROOT_KEY[0] == 4
    palette = (REPO / "rust/app/ui/kit/palettes.slint").read_text(encoding="utf-8").split("blue-dark:", 1)[1]
    assert re.search(r"accent: #(\w+)", palette)[1] == "%02x%02x%02x" % check.ACCENT
    assert "#%02x%02x%02x" % check.TOAST in (REPO / "rust/app/ui/list/page.slint").read_text(encoding="utf-8")


def test_a_key_that_is_not_there_is_not_swapped() -> None:
    assert check.swap(b"..old..old", b"old", b"new", "it") == b"..new..new"
    with pytest.raises(SystemExit):
        check.swap(b"....", b"old", b"new", "it")
    with pytest.raises(SystemExit):
        check.swap(b"old", b"old", b"newer", "it")


def _kit(tmp_path: Path) -> tuple[Path, str]:
    """A feed with a small zip; and the zip's address."""
    check.tls_identity(tmp_path / "tls")
    (tmp_path / "feed").mkdir()
    for name, body in {"version.json": b"{}", "version.json.sig": b"good", "forged.sig": b"forged", "a.zip": bytes(range(200))}.items():
        (tmp_path / "feed" / name).write_bytes(body)
    (tmp_path / "kit.json").write_text(json.dumps({"old": "v2.0.0", "new": "v2.0.1", "zip": "a.zip"}), encoding="utf-8")
    return tmp_path, f"{check.DOWNLOADS}v2.0.1/a.zip"


def test_the_feed_answers_as_github_and_as_every_address(tmp_path: Path) -> None:
    kit, url = _kit(tmp_path)
    feed = check.Feed(kit)
    trusting = ssl.create_default_context()
    trusting.check_hostname, trusting.verify_mode = False, ssl.CERT_NONE
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({"https": feed.proxy}), urllib.request.HTTPSHandler(context=trusting))

    def get(address: str) -> bytes:
        return opener.open(address, timeout=10).read()

    try:
        with pytest.raises(urllib.error.HTTPError):
            get(check.MANIFEST)
        feed.offer = "good"
        assert get(check.MANIFEST) == b"{}" and get(f"{check.MANIFEST}.sig") == b"good"
        feed.offer = "forged"
        assert get(f"https://wget.la/{check.MANIFEST}.sig") == b"forged"
        assert get(url) == get(f"https://gh-proxy.org/{url}") == bytes(range(200))
        feed.package = "changed"
        body = get(url)
        assert len(body) == 200 and body != bytes(range(200))
        feed.package = "cut"
        with pytest.raises((OSError, http.client.IncompleteRead)):  # the connection ends before the length it was told
            get(url)
        assert feed.zips() == ["github.com", "gh-proxy.org", "github.com", "github.com"]
        with pytest.raises(OSError):
            get("https://example.com/")
    finally:
        feed.stop()


@pytest.mark.parametrize("scale", [1.0, 1.5])
def test_the_buttons_are_found_by_their_color(scale: float) -> None:
    image = Image.new("RGB", (int(900 * scale), int(560 * scale)), "#15171b")
    draw = ImageDraw.Draw(image)

    def box(x: float, y: float, width: float, height: float, color: tuple = check.ACCENT) -> tuple:
        at = tuple(round(v * scale) for v in (x, y, x + width, y + height))
        draw.rounded_rectangle((at[0], at[1], at[2] - 1, at[3] - 1), 6 * scale, color)
        return at

    retry = box(600, 360, 56, 32)
    draw.text((retry[0] + 20, retry[1] + 10), "XX", fill="#0e1116")
    found = check.retry_button(check.solid_rects(image, check.ACCENT), scale)
    assert found is not None and max(abs(a - b) for a, b in zip(found, retry, strict=True)) <= 1
    assert check.now_button(check.solid_rects(image, check.ACCENT), scale) is None
    box(650, 11, 62, 28)  # 有更新; the card's right edge is under its own
    now = box(712 - 20 - 84, 150, 84, 32)
    box(20, 80, 84, 32)  # another button of the page, as wide
    found = check.now_button(check.solid_rects(image, check.ACCENT), scale)
    assert found is not None and max(abs(a - b) for a, b in zip(found, now, strict=True)) <= 1
    assert check.toast(check.solid_rects(image, check.TOAST), scale) is None
    box(380, 490, 140, 40, check.TOAST)
    assert check.toast(check.solid_rects(image, check.TOAST), scale)


def test_lost_data_is_seen() -> None:
    before = {"blacklist.json": "a", "settings.json": {"theme": "蓝色"}}
    assert check.data_difference(before, {**before, "backups/today.json": "x"}) == []
    assert check.data_difference(before, {"settings.json": {"theme": "紫色"}}) == ["blacklist.json: gone", "settings.json: changed"]


def test_the_certificate_is_in_the_swapped_roots_name(tmp_path: Path) -> None:
    from cryptography import x509

    assert len(check.tls_identity(tmp_path)) == len(check.TLS_ROOT_KEY)
    cert = x509.load_pem_x509_certificate((tmp_path / "server.pem").read_bytes())
    # The name as webpki-roots has ISRG Root X2's: PrintableString throughout.
    assert cert.issuer.public_bytes().endswith(b"\x13\x0cISRG Root X2") and b"\x13\x20Internet Security Research Group" in cert.issuer.public_bytes()
    assert base64.b64encode(check.TLS_ROOT_KEY).startswith(b"BM2b1Z")
