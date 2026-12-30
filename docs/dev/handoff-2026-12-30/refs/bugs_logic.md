**Verdict: NOT READY.** Finding 1 leaves the app dead until restart. Finding 2 can overwrite or delete the wrong person. Findings 3 to 5 are smaller.

All findings come from reading the code and its callers. I ran no tests and no Windows build. Paths are under `rust/`.

**1. HIGH, CONFIRMED (code path): after 清空数据 no check ever runs again until the app is restarted, and nothing says why.**
- Where: `app/src/ui_wiring.rs:48-57`, `app/src/wiring/runner.rs` `settings_reset`, `app/src/wiring/flow.rs:319`, `data/src/store/ops.rs` `reset`.
- Steps: 设置 › 清空数据 › 清空, then press the 检查 hotkey. Or switch to 完整模式 + 自动.
- What happens:
  - `Store::reset` sets `disclaimer_accepted = false`, and `settings_reset` hands that to the flow.
  - `Flow::hotkey` then returns None with only a log line. `Flow::start` refuses, and `quick_refusal` blocks the 场景 hotkey too.
  - In 自动, glances still run, so the pill looks healthy, but no check starts.
  - `ask_disclaimer` has one caller, the start-up timer at `app/src/main.rs:350`, so 使用声明 is not shown again until a restart.
- Expected: 使用声明 comes up again at once. The comment on `settings_reset` says "使用声明 to agree again".
- Tried to disprove: the reset tests in `ui_app_lists_tests.rs:41,275` and `ui_app_scene_music_tests.rs:254` do not check afterwards. v1.0.1's `_ask_reset`, as far as I read it, does not re-ask either, so this may be an old bug carried over.
- Fix: after the runner handles `SettingsAction::Reset` in main.rs's loop, call `pages.ask_disclaimer()`. Its yes already goes to `runner.begin()`. Add a test: reset, then `ask_disclaimer` is shown, then agree, then `hotkey` gives `Job::Check`.

**2. HIGH, code CONFIRMED, Windows steps PLAUSIBLE: the main window stays usable while a dialog is open, so 编辑 can save over or delete the wrong person.**
- Where: `app/src/ui_dialogs.rs` `opened_at` / `place_at` / `belong_to_main`; `app/src/ui_app.rs` `answer` (`About::Name(Some(index))`, `About::Guest`, `About::Combo`) and `save_name`.
- Cause:
  - A dialog is only an owned window laid over the main window's client area when it opens.
  - Nothing disables the owner: no `EnableWindow` or `set_enable` in `app/src` or `win/src`. Nothing moves the dialog along: `place` / `place_at` run only at opening.
  - v1.0.1's dialogs were modal.
- Steps:
  1. Open 编辑 on the 5th person.
  2. Drag the main window aside by its title bar, which the dialog does not cover. The list is now exposed.
  3. Delete the 2nd person in the list.
  4. Press 保存 or 删除 in the dialog.
- What happens: the dialog still holds index 4, so `update_at(4)` writes the edited name, tags and reason over the next person. 删除 removes that person instead.
  - After 保存 the older 撤销 is dropped (`drop_it`), so the overwritten person cannot be brought back.
  - 编辑嘉宾 and 编辑组合 hold an index the same way.
- Also reachable from the same cause:
  - With the title bar clicked, Ctrl+N or Ctrl+I replaces the open dialog and its typed text without asking (`shortcuts.rs` checks only `hotkey_waiting`).
  - The title bar's × sends the main window to the tray. `on_close_requested` closes no dialog, and Windows does not hide owned windows when the owner is hidden, so the dialog should stay on screen alone.
- Fix: disable the main window (`EnableWindow(owner, false)`) while any dialog is open, and enable it before the dialog hides. As a safety net, keep the entry's original name in `About::Name` / `About::Guest` and look the index up again on save and delete.

**3. MEDIUM, code CONFIRMED, Windows steps PLAUSIBLE: Alt+F4 on a dialog hides it, but the app still thinks it is open.**
- Where: `app/src/ui_dialogs.rs` `opened_at` and `show_laid`. Only `update_port.rs:77` sets `on_close_requested`; every other dialog gets Slint's default, which just hides the window.
- Consequences by dialog:
  - **使用声明 at first start:** hidden with no answer sent. Checks stay refused in silence, and 环境测试 and 欢迎使用 never come, until a restart. The × means 不同意 and closes the app.
  - **环境测试's card** (`ui_app.rs` `show_setup`): `self.setup` stays `Some`, so later states are written into the hidden card. If the test fails, 重试 and 关闭 are never seen. Pressing 开始 in 设置 again shows nothing until a run ends well.
  - **场景管理:** `close_current` / `scenes_settle` never run. A song started with ▶ plays on with no window to stop it, and the preview keeps drawing.
- Fix: in `opened_at` and `show_laid`, set `on_close_requested` to do what the card's × does and return `KeepWindowShown`, as `update_port` does.

**4. LOW today, CONFIRMED by arithmetic: the new slow-PC level will call every PC slow.**
- Where: `scenes/src/play.rs:27` (`LATE_S = 0.05`) against `app/src/wiring/runner.rs:255` and main.rs's 50 ms timer.
- Cause:
  - `play.rs` assumes a 33 ms tick, but scenes over the game are drawn from `Runner::pump`, a repeating 50 ms Slint timer. Slint sets the next run no earlier than 50 ms after the last.
  - So `since > 0.05` holds on nearly every frame. After 8 frames, about 0.4 s, the play goes to `Light`, and `SLOW` keeps it for the session.
  - In `tick_streamed` the frame spacing is `EVERY_MS`, which I did not check.
- Not visible yet: `lyre::paint` and `equation::paint` take `_play` and ignore it, so neither the seed nor the level changes any picture. The unit tests feed 0.033 s and miss this.
- Fix before `Light` or the seed is used: draw scenes on a real 33 ms timer, or raise `LATE_S` to about 0.09. Add a test with a 0.050 to 0.063 s step that stays `Full`.

**5. LOW, CONFIRMED (code path): 今天 / 昨天 in 记录 and 最近遇到 go stale.**
- Where: `app/src/history/mod.rs` `day_and_clock`, `app/src/ui_app.rs` `refresh`.
- What happens: both are worked out only when something refreshes the pages. Left open past midnight, yesterday's checks still read 今天 and 5分钟前 stays 5分钟前 until the next check or edit.
- Fix: refresh when the date changes, and when the window comes to the front.

**Checked, no fault found**
- **批量导入** (`ui_dialogs/batch.rs`, `batch.slint`, `data/src/import/read.rs`):
  - ticks are kept by folded name, and names that fold to nothing are dropped
  - a duplicate becomes one row; a row on 嘉宾 cannot be ticked
  - 返回 brings back the paste and ticks
  - an empty clipboard says so
  - target indexes are planned fresh each time (finding 2 aside)
- **RefCell borrows** in `ui_app.rs`, `list/bind.rs`, `list/ops.rs` and the batch callbacks: no double borrow found.
- **Sort, search and filter:** rows carry the store index, so edits hit the right row.
- **撤销:** older offers are dropped across pages and after 清空数据.
- **Check flow:**
  - presses while busy or warming are ignored
  - a second look runs once
  - 场景 is refused during a check
  - a mode change takes the marks down
- **Hotkey boxes:** losing focus ends the wait, and a key held by another program is refused with the old one kept.
- **Names:**
  - 添加 / 编辑 and 添加嘉宾 / 编辑嘉宾 refuse a name already on their own list
  - 嘉宾 dialogs refuse a 黑名单 name; saving a 嘉宾's name to 黑名单 asks 移到黑名单
  - renaming a 嘉宾 follows into its 组合
- **Clock set back:** 最近遇到 reads 刚刚. In the record code I read, no panic.

**Not reached:** most of `ui_app_scene_music.rs` (upload, 选择片段, deleting a playing song), `stream_marks.rs`, `corner_port.rs`, `scene_feed.rs`, `wiring/updates.rs`, `wiring/startup.rs`, `wiring/worker.rs`, the rest of `guests/` and `settings/`, `batch_table.slint`, and the sheen code in `scenes/src/lyre` and `scenes/src/equation`. Findings 2 and 3 need one short try on Windows, because window ownership and Alt+F4 cannot be shown on Linux.
