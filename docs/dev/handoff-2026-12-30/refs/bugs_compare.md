**Verdict: READY WITH NOTES** at db7b2d3.
- No whole 1.0.1 feature is missing. The items the Dec 1 checklist marks "missing" that I looked for now have code (it is out of date), and most have a test.
- **Fix before publishing:** two false claims in the 2.0 release notes (b1, b2) and the 直播 guide (b3).
- I ran no Rust tests. This comes from reading both versions' code and the GitHub run logs.
- Paths are under . `app/` means rust/app/.

## (a) Lost or changed for the player
1. **CONFIRMED, medium. ↑/↓ in 嘉宾 does not scroll the list.** The picked row leaves the view, and Enter or Delete then acts on a row the player cannot see (Delete has 撤销).
   - app/ui/guests/page.slint:182-185 only sets `current`; nothing touches `GuestsBridge.scroll`.
   - 1.0.1's QTableWidget follows the current row. 2.0's 黑名单 does too (app/ui/list/page.slint:408-416).
   - Fix: use the same scroll lines as 黑名单.
2. **CONFIRMED in code, medium. Dragging a 嘉宾 row never scrolls at the edge.** With a long list, a row cannot be dragged past what is on screen.
   - app/ui/guests/page.slint:311-315 (`moved`) has no scrolling. 1.0.1 used Qt InternalMove, which scrolls by default (blacklist_detect/ui_likes.py:235).
   - 置顶 in the right-click menu is the only workaround.
3. **CONFIRMED, medium-low. Text boxes have no right-click menu (剪切 / 复制 / 粘贴).**
   - 1.0.1's Qt boxes had the built-in one. All 7 Slint boxes are bare `TextInput`, and there is no `ContextMenuArea` anywhere in app/ui: kit/fields:39, header:250, guestedit/parts:266, list/parts:167, dialogs/frame:276, batch:88, guests/page:89.
   - Ctrl+V works, and 批量导入 has 从剪贴板粘贴. 添加's 名字 and 原因 have neither a menu nor a button.
4. **CONFIRMED in code, medium-low. Uploading a 配乐 freezes the window while the file is read.**
   - app/src/ui_app_scene_music.rs:549-551 → :391 calls `sound::decode` on the UI thread.
   - 1.0.1 used an event loop, so the window kept painting (blacklist_detect/sound_import.py:239-284), with a wait cursor (ui_effects.py:829).
   - A long video may show 未响应. I did not time it.
5. **CONFIRMED, low. 嘉宾 column widths can no longer be dragged.**
   - 1.0.1: ui_likes.py:468, Interactive for 名字, 昵称, 场景 and 最近遇到.
   - 2.0: the header at guests/page.slint:166-172 is plain text. 黑名单 still has it.
6. **CONFIRMED, low. PageUp / PageDown / Home / End no longer move in 黑名单, 嘉宾 and 记录.** Only ↑/↓ are handled (list/page.slint:408, guests/page.slint:184, history/page.slint:278).
7. **CONFIRMED, low. First-start order changed:** now 使用声明 → 环境测试 → 欢迎使用 (app/src/main.rs:346-353). 1.0.1 ran 环境测试 first (ui.py:3353). It looks deliberate, but it makes b4 false.

Compared and the same: Ctrl+1–4 / F / N / I, tray menu and clicks, second start, close to tray, tag F2 / Delete, search ×, column drag in 黑名单, seat menu, 完整模式 question, hotkey notes, upload file types and dialog title, update flow (at start, in the tray, 跳过).

## (b) Untrue sentences
1. **CONFIRMED, high. docs/release-notes-2.0.md:** "竖琴清风 和 数学公式…每次播放都有一点不一样，电脑慢时自动换成轻一点的画面". Neither is built.
   - Both painters ignore the setting: `_play: Play` at rust/scenes/src/lyre/paint.rs:176 and equation/mod.rs:175. Nothing outside play.rs reads a play's `seed` or `level`.
   - Commit 775d6a7 itself says "ready for the … upgrades". Only the light over the ring, badge and card (41a1a4a) is real.
   - Fix: cut both claims or build them.
2. **CONFIRMED. Same file:** "设置 › 环境测试 › 开始 能用了". The file compares with 1.0.1, where the button worked (ui.py:3360; the file's own table gives 1.0.1 timings for it). Only pre-release 2.0 builds were broken. The path is also 设置 › 帮助 › 环境测试.
3. **CONFIRMED, medium-high. "观众看不到黑名单，能看到嘉宾" and its picture.**
   - By default viewers now see a red 黑名单 card with 玩家一、玩家二 and the tags (app/src/stream_marks.rs:303-304, settings/rows.rs:73). The picture's "观众看到" half shows no card.
   - A streamer reading this will not expect "炸房" on stream. The feature was decided; the guide was not updated.
   - Places: app/ui/dialogs/info.slint:173-174, app/ui/stream/guide.slint:80-81, build/使用说明.txt:15, blacklist_detect/assets/stream-diff-1.jpg.
   - Fix: say "观众看不到黑名单的名字" and use a new picture.
4. **CONFIRMED, low. build/使用说明.txt, 【开始】 step 3:** "会先检查识别环境，然后请你阅读使用声明". It is the other way round now (a7).
5. **CONFIRMED, low. build/使用说明.txt, 【使用】:** "这两项开启前会先说明风险". Only 完整模式 asks (app/src/ui_events.rs:128); 自动 never does. It was already untrue in 1.0.1 (`CONSENT` has only "full").
6. **PLAUSIBLE. "每次检查从 1.4 秒变成 0.8 秒" (build/notes/v2.0.0.txt).** The release notes say this was measured on a build before a fix, on one virtual PC, and was not measured again.

The other behaviour sentences I read in the settings and guides hold.

## (c) Ten worst holes in the tests
1. **No automatic test compares name reading with 1.0.1.**
   - These print "skipped" and pass: rust/ocr/tests/det_golden.rs:47, rec_golden.rs:149/156, rust/pipeline/tests/golden_checks.rs:96, button_snap.rs:83. The test job never gets the models, frames or corpus.
   - The GitHub log at 1e34df8 shows the OCR skips on both Windows and Linux. The only real reading on GitHub is the sample lobby (marks.py, 环境测试).
2. **Every "scene matches Python" test passes without comparing.** The py_t*.png frames and most lobby_1920.png files are not in git (angel, classic, cyber, equation, fluffy, ice, lace, lyre, neon). A scene drawn wrong but still moving passes.
3. **The Linux `rust` job is red on 1e34df8:** `the_hotkey_note_is_muted_and_underlined`, the old known failure. A new Linux failure would be easy to miss.
4. **The newest work has no finished run.** `rust` and `rust-input` were still running on c58d659, and I saw no run for db7b2d3. The last green win10-check is 1e34df8, before the new 批量导入 and the scene light. The last upgrade-check is 9b59062.
5. **批量导入 on real Windows never presses 导入** (excluded at app/input_test/drive.py:1191). Clipboard paste and tick-all have only in-process tests.
6. **上传 and 选择片段:** the Windows file dialog has no test (rust/win/src/file_dialog.rs, 0). Other tests feed WAV files straight in.
7. **Sound out of real speakers is never checked.** Every run is silent; "follows headphones" is tested only as a name comparison (rust/sound/src/device.rs).
8. **Drag with a real mouse is not tested** (嘉宾 order, 黑名单 columns): only by calling the callback or with simulated events.
9. **开机启动 after a real Windows restart is never tested.**
10. **Only software graphics, one screen, and no 直播姬.** No real graphics card, no Windows 11 for 直播画面, no second monitor, no real 直播姬.

Also:
- Tests that return early without a graphics chip or font count as passed: app/src/wiring/preview_play.rs:229, rust/stage/src/scene_own_tests.rs:46/67/83, and most of rust/overlay/tests/layout.rs. The Linux job installs Mesa and a Chinese font, so they should run there.
- Two tests in rust/scenes/src/neon/fx.rs:374 and :386 only print and cannot fail.
- input_test/inventory.md says drive.py is checked against it, but nothing reads it, and 156 of its 216 rows no longer match the code.

## (d) Ten minutes on a real PC with the real game
1. Update the normal 1.0.1 inside the app. 已更新到 shows; names, 嘉宾, 组合 and songs are all there.
2. Enter a real 推演成功 lobby and press Alt+1 in 基础模式. The corner message is right.
3. Switch to 完整模式 + 自动 and enter another lobby. The ring sits on the button, the names are right, clicks reach the game, and the marks go when the lobby closes.
4. Repeat with the game windowed, and on a second screen with another scale if there is one.
5. With a 嘉宾 there: the scene is smooth and its music is heard. Plug in headphones and play again.
6. Turn 直播模式 on with 直播姬 open. Look at what viewers see: ring and 玩家一, no real names. Nothing red is left on your own desktop.
7. 批量导入: copy a real list, 从剪贴板粘贴, 导入, then 撤销.
8. 嘉宾: drag a row; use ↓ past the bottom of the list. 场景管理: 上传 a phone video, cut it, play it.
9. Set 开机启动 to 开启 and restart Windows. The app is in the tray, and one click opens it. Double-click the exe: the same window comes, not a second one.
10. Close with ×, check it is still in the tray, then 退出 from the tray.

## Not reached
- Whether log files can contain names.
- The words of each error message against its cause.
- Pixel comparison of screens.
- 修复更新.bat against the 2.0 folder layout.
- Checklist rows marked "done" got a spot check (shortcuts, keys, menus, tray, updater, first start), not one by one.
