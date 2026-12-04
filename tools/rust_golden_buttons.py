"""Where 准备案件还原 really is on each lobby-corpus frame, for rust/lobby/tests/button_fit.rs.

For every frame of rust/lobby/tests/golden whose lobby is found, the Python snap (layout.snap_button_box) is run on the
frame's own pixels from the guess the golden anchor holds. A frame is kept only where the button is fully drawn: the
snap moved the guess and the box it found is no more than 12 % taller than the guess (taller is the pale smoke the
button fades in from). Writes rust/lobby/tests/golden/buttons.json: frame number -> measured box (left, top, right,
bottom) in the frame's pixels. No names or pictures leave the corpus.

    PYTHONPATH=. python tools/rust_golden_buttons.py <corpus folder>
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from blacklist_detect.layout import snap_button_box  # noqa: E402

GOLDEN = ROOT / "rust" / "lobby" / "tests" / "golden"


def main(corpus: Path) -> None:
    files = sorted(path for path in corpus.iterdir() if path.suffix == ".jpg")
    measured = {}
    for path in sorted(GOLDEN.glob("frame_*.json")):
        frame = json.loads(path.read_text(encoding="utf-8"))
        guess = frame["anchor"]["button_box"]
        if not frame["anchor"]["found"] or guess is None:
            continue
        rgb = np.asarray(Image.open(files[frame["frame"] - 1]).convert("RGB"))
        guess = tuple(guess)
        snapped = snap_button_box(rgb, guess)
        if snapped == guess or (snapped[3] - snapped[1]) > 1.12 * (guess[3] - guess[1]):
            continue
        measured[str(frame["frame"])] = [int(value) for value in snapped]
    out = {
        "about": "准备案件还原 measured on the frame's pixels where the button is fully drawn (tools/rust_golden_buttons.py)",
        "buttons": measured,
    }
    (GOLDEN / "buttons.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{len(measured)} frames with the button drawn")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
