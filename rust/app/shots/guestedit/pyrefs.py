"""v1.0.1's 嘉宾 dialogs and 直播模式说明 as reference pictures for the Rust ones: each card grabbed alone, at 150 %,
light. Made-up names only.

    git archive v1.0.1 blacklist_detect | tar -x -C <v101>
    APPDATA=<tmp> HOME=<tmp> QT_QPA_PLATFORM=offscreen QT_SCALE_FACTOR=1.5 python3 rust/app/shots/guestedit/pyrefs.py <v101> <out> <tmp>/store
Then GUESTEDIT_SHOTS=<rust-out> cargo test -p app guestedit, and rust/app/shots/dialogs/pair.py <out> <rust-out> <pairs>
(the Rust pictures named without their rust- prefix). The 场景管理 hotkey box here is a plain one, not the app's own
(sized to its key), so its width is not v1.0.1's.
"""
import sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from PySide6.QtWidgets import QApplication, QLineEdit  # noqa: E402

app = QApplication([])
from blacklist_detect.model import Combo, Entry, Scenes  # noqa: E402
from blacklist_detect.storage import Store  # noqa: E402
from blacklist_detect.ui_music import ThemeMusic, sound_dir  # noqa: E402
from blacklist_detect.ui_likes import LikeDialog, MeDialog  # noqa: E402
from blacklist_detect.ui_guests import ComboDialog  # noqa: E402
from blacklist_detect.ui_effects import EffectsPage, EffectsDialog  # noqa: E402
from blacklist_detect.ui_dialogs import StreamGuideDialog  # noqa: E402

from blacklist_detect.ui_kit import Modal  # noqa: E402

# The offscreen screen is short: measure as on a tall one, so no card scrolls (each fits 1080p at 150 %).
_fit = Modal.fit_height
Modal.fit_height = lambda self, _height: _fit(self, 2000)
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
store = Store(Path(sys.argv[3]))
music = ThemeMusic(folder=sound_dir(), sounds=store.scene_sound)
likes = [Entry(n) for n in ("心动星星", "心动小鹿", "一起开黑的朋友")]
hotkey = QLineEdit("Alt+F12")
DIALOGS = {
    "添加嘉宾": lambda: LikeDialog(),
    "编辑嘉宾": lambda: LikeDialog("心动小鹿", "小鹿", "声音好听", allow_delete=True, scenes=Scenes(("stars",))),
    "我的场景": lambda: MeDialog(Scenes(("stars",)), "心动小鹿"),
    "添加组合": lambda: ComboDialog(likes),
    "编辑组合": lambda: ComboDialog(likes, Combo(("心动小鹿", "心动星星"), Scenes(("angel",)))),
    "场景管理": lambda: EffectsDialog(EffectsPage(store, music, hotkey)),
    "直播模式说明": lambda: StreamGuideDialog(),
}
for name, make in DIALOGS.items():
    dialog = make()
    dialog.show()
    for _ in range(8):
        app.processEvents()
    pix = dialog.card.grab()
    pix.save(str(out / f"{name}.png"))
    print(name, pix.width(), pix.height(), "card logical", dialog.card.width(), dialog.card.height())
    dialog.close()
