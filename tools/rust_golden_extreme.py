"""Golden data for the extreme 批量导入 pastes (tools/extreme_lists.py), from the released v1.0.1's own code.

    python tools/rust_golden_extreme.py

Exports the v1.0.1 tag's blacklist_detect into a temporary folder and imports the three files into an empty list one
after another, as a player does with 批量导入: the paste's rows, the 标签 it offers (all left on, as 导入 does), what
导入 adds and merges, then the whole list and its own 标签. rust/data/tests/extreme_lists.rs runs the same with the
2.0 code and must get exactly this. Writes rust/data/tests/golden/import/extreme.json.

Only the store and the import are used; v1.0.1's scenes import Qt at the top, so where PySide6 is missing a stand-in
module takes its place (nothing of it is called).
"""

from __future__ import annotations

import io
import json
import subprocess
import sys
import tarfile
import tempfile
import types
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools"))

import extreme_lists  # noqa: E402

OUT = REPO / "rust" / "data" / "tests" / "golden" / "import" / "extreme.json"
FIXTURES = REPO / "tests" / "fixtures" / "extreme"


def qt_stand_in() -> None:
    try:
        import PySide6  # noqa: F401
    except ImportError:
        class Any:
            def __init__(self, *args, **kwargs) -> None:
                pass

            def __getattr__(self, name: str) -> "Any":
                return Any()

            def __call__(self, *args, **kwargs) -> "Any":
                return Any()

            def __or__(self, other: object) -> "Any":
                return self

            __ror__ = __or__

        package = types.ModuleType("PySide6")
        sys.modules["PySide6"] = package
        for part in ("QtCore", "QtGui", "QtWidgets", "QtMultimedia", "QtSvg"):
            module = types.ModuleType(f"PySide6.{part}")
            module.__getattr__ = lambda name: type(name, (Any,), {})  # type: ignore[method-assign]
            sys.modules[module.__name__] = module
            setattr(package, part, module)


def main() -> None:
    built = extreme_lists.build()
    for name, text in built.items():
        on_disk = (FIXTURES / name).read_bytes()
        if on_disk != b"\xef\xbb\xbf" + text.encode("utf-8"):
            raise SystemExit(f"{name} is not what tools/extreme_lists.py makes: run it first")
    with tempfile.TemporaryDirectory() as tmp:
        archive = subprocess.run(["git", "archive", "v1.0.1", "blacklist_detect"], cwd=REPO, capture_output=True, check=True)
        tarfile.open(fileobj=io.BytesIO(archive.stdout)).extractall(tmp)
        sys.path.insert(0, tmp)
        qt_stand_in()
        from blacklist_detect import __version__, importing
        from blacklist_detect.storage import Store

        assert __version__ == "v1.0.1", __version__
        store = Store(Path(tmp) / "data")
        files = []
        for name in extreme_lists.FILES:
            text = built[name]
            rows = importing.plan_import(text, store.entries, store.tag_catalog(), store.likes)
            chosen = [(row.name, row.tags, row.reason, row.target) for row in rows if row.checked]
            offered = importing.suggest_tags(chosen, store.tag_catalog())
            if offered:
                chosen = importing.with_tags(chosen, offered)
            added, merged = store.import_rows(chosen)
            files.append({
                "file": name,
                "rows": [[row.name, list(row.tags), row.reason, row.status, row.target, row.checked] for row in rows],
                "offered": [[found.tag, found.existing, list(found.rows)] for found in offered],
                "added": added,
                "merged": merged,
            })
        golden = {
            "version": __version__,
            "files": files,
            "entries": [[entry.name, entry.reason, list(entry.tags)] for entry in store.entries],
            "custom_tags": list(store.custom_tags),
        }
    OUT.write_text(json.dumps(golden, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{OUT.relative_to(REPO)}: " + ", ".join(f"{f['file']} +{f['added']} ~{f['merged']}" for f in files)
          + f"; {len(golden['entries'])} on the list, {len(golden['custom_tags'])} own 标签")


if __name__ == "__main__":
    main()
