"""v1.0.1's screens beside the Rust app's: one picture per screen both have (v1.0.1 left, Rust middle, where they
differ in red right), and a table of how much of each differs, in the job's summary and its log.

    python compare.py <ui_shots.py folder, e.g. 150-normal> <screens.py folder> <out folder>

The share is a rough guide, not a verdict: the two apps draw text with different engines, so even a screen that
matches shows a few percent. A dialog is compared by its card (what differs from the corner's colour), a page whole.
Screens v1.0.1 has and the Rust run did not take are listed: those still need a look by other means.
"""

import os
import re
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # the runner's console is cp1252; -I ignores PYTHONIOENCODING

LIMIT = 10.0  # percent of pixels: above it, the screen is flagged
GAP = 16


def card(picture: Image.Image) -> Image.Image:
    """What differs from the corner's colour (a dialog's card on its dimmed backdrop), or the whole picture."""
    ground = Image.new("RGB", picture.size, picture.getpixel((0, 0)))
    mask = ImageChops.difference(picture, ground).convert("L").point(lambda value: 255 if value > 40 else 0)
    box = mask.getbbox()
    return picture.crop(box) if box and (box[2] - box[0]) * (box[3] - box[1]) > picture.width * picture.height // 10 else picture


def compare(left: Image.Image, right: Image.Image) -> tuple[float, Image.Image]:
    right = right.resize(left.size, Image.LANCZOS)
    diff = ImageChops.difference(left.convert("L"), right.convert("L")).point(lambda value: 255 if value > 48 else 0)
    share = 100.0 * sum(diff.histogram()[255:]) / (left.width * left.height)
    red = Image.new("RGB", left.size, "white")
    red.paste(Image.new("RGB", left.size, (220, 30, 30)), mask=diff)
    pair = Image.new("RGB", (left.width * 3 + GAP * 2, left.height + 24), "#9a9a9a")
    for index, (picture, label) in enumerate(((left, "v1.0.1"), (right, "Rust"), (red, "differs"))):
        x = index * (left.width + GAP)
        pair.paste(picture, (x, 24))
        ImageDraw.Draw(pair).text((x + 4, 5), label, fill="black")
    return share, pair


def main() -> int:
    python, rust, out = (Path(arg) for arg in sys.argv[1:4])
    out.mkdir(parents=True, exist_ok=True)
    v1 = {re.sub(r"^\d+_", "", path.stem): path for path in sorted(python.glob("*.png"))}
    mine = {path.stem: path for path in sorted(rust.glob("*.png"))}
    rows = []
    for name, path in v1.items():
        if name not in mine:
            continue
        left, right = Image.open(path).convert("RGB"), Image.open(mine[name]).convert("RGB")
        if name.startswith("dlg_"):
            left, right = card(left), card(right)
        share, pair = compare(left, right)
        pair.save(out / f"{name}.png")
        rows.append((share, name, left.size, right.size))
    rows.sort(reverse=True)
    lines = ["### Screens: Rust beside v1.0.1 (150 %, light, ui_shots.py's made-up data)", "",
             f"{len(rows)} compared, {sum(share > LIMIT for share, *_ in rows)} flagged (over {LIMIT:.0f} % of pixels "
             "differ; text alone makes a few %). Pictures: the input-report artifact, screens/pairs.", "",
             "| screen | differs | | v1.0.1 size | Rust size |", "|---|---|---|---|---|"]
    for share, name, size_left, size_right in rows:
        lines.append(f"| {name} | {share:.1f} % | {'**flagged**' if share > LIMIT else 'close'} | "
                     f"{size_left[0]}x{size_left[1]} | {size_right[0]}x{size_right[1]} |")
    only_v1 = [name for name in v1 if name not in mine]
    only_rust = [name for name in mine if name not in v1]
    lines += ["", f"Not taken in Rust ({len(only_v1)}): {', '.join(only_v1) or 'none'}",
              f"Rust only ({len(only_rust)}): {', '.join(only_rust) or 'none'}"]
    missed = rust / "missed.txt"
    if missed.exists() and missed.read_text(encoding="utf-8").strip():
        lines.append("Rust screens that could not be opened: " + "; ".join(missed.read_text(encoding="utf-8").splitlines()))
    report = "\n".join(lines)
    print(report)
    (out / "report.md").write_text(report, encoding="utf-8")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(report + "\n")
    return 0 if rows else 1


if __name__ == "__main__":
    sys.exit(main())
