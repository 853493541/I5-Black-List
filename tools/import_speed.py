"""批量导入's time in v1.0.1's own code on the extreme pastes (tests/fixtures/extreme), the same steps and timing as
rust/data/tests/extreme_lists.rs import_timed, in a data folder of its own: one line per file."""
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO))
from blacklist_detect import importing  # noqa: E402
from blacklist_detect.storage import Store  # noqa: E402

with tempfile.TemporaryDirectory() as folder:
    store = Store(Path(folder))
    for name in ("1 two thousand names.txt", "2 very long notes.txt", "3 odd text.txt"):
        text = (REPO / "tests" / "fixtures" / "extreme" / name).read_text(encoding="utf-8-sig")
        before = len(store.entries)
        began = time.perf_counter()
        rows = importing.plan_import(text, store.entries, store.tag_catalog(), store.likes)
        read_ms = (time.perf_counter() - began) * 1000
        chosen = [(row.name, row.tags, row.reason, row.target) for row in rows if row.checked]
        offered = importing.suggest_tags(chosen, store.tag_catalog())
        if offered:
            chosen = importing.with_tags(chosen, offered)
        store.import_rows(chosen)
        total_ms = (time.perf_counter() - began) * 1000
        print(f"IMPORT {name}: rows {len(rows)}, list before {before}, read {read_ms:.1f} ms, read+导入 {total_ms:.1f} ms")
