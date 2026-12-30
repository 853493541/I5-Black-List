**Verdict: READY WITH NOTES.** Most of the text is already short, natural Chinese. The real problems are a few lines that say something untrue (1-6), about ten translated-sounding lines, and some terms used two ways. CONFIRMED means I checked the claim in the code or on a picture. Paths are under . Nothing was changed. Many of these strings are asserted in tests, golden data and pixel layouts, so grep each one before replacing it.

## A. Says something untrue or misleading (fix first)

1. `rust/app/ui/stream/guide.slint:80`, `rust/app/ui/dialogs/info.slint:173`, `build/使用说明.txt` (直播 paragraph) | 观众看不到黑名单，能看到嘉宾 | **观众看不到黑名单的名字，能看到嘉宾**
   - CONFIRMED. By default viewers do see the red card, with 玩家一 plus the tags (`stream_marks.rs:303,607`, `stream_card_off: false`). 设置 › 直播画面 itself says 观众看到的黑名单卡片.
   - The guide's 观众看到 picture (`stream-diff-1.jpg`) also shows no red card, so it is the old behaviour too.
2. `rust/app/src/stream/mod.rs:126,127` with `:143-149` (same words in `rust/win/src/livehime/mod.rs:66,67`) | 「直播画面」被隐藏了，显示后切换一次直播姬场景 / 「直播画面」被游戏挡住了，置顶后切换一次直播姬场景
   - CONFIRMED. `said_first` cuts at the first ，, so the player only reads the first half (picture slint-panel-behind). What to do never shows, and I found nothing else that shows the second half.
   - Better first halves, which fit the row: **「直播画面」被隐藏了** stays; the other becomes **「直播画面」要放在游戏上面**.
   - If the full line is ever shown: **「直播画面」被隐藏了，让它显示，再切换一次直播姬场景** and **「直播画面」被游戏挡住了，把它拖到游戏上面，再切换一次直播姬场景**. 显示后 and 置顶后 have no object, so the reader asks "show what?".
3. `rust/app/ui/dialogs/batch.slint:294` | 导入后下一步可以给他们加标签 | **下一步可以选标签**
   - CONFIRMED (`ui_app.rs:1172-1182`). When there are tags to suggest, pressing 导入 N 人 imports nothing yet; it opens 确认导入, and that dialog's 导入 does the import. 导入后 is therefore wrong, and 导入后下一步 says "next" twice.
   - Same cause, button at `:301`: 导入 \{count} 人 → **下一步（\{count} 人）** when a tag step follows. The step row already calls step 3 选标签并导入. With no tags to suggest the button imports at once, so keep 导入 \{count} 人 there. If the code cannot tell the two apart cheaply, fix only the gray line.
4. `build/使用说明.txt` 开始 3 | 第一次打开会先检查识别环境（几秒钟），然后请你阅读使用声明。 | **第一次打开先看使用声明，点「同意并继续」后会做一次环境测试（几秒钟）。**
   - CONFIRMED. The order is reversed: 使用声明 comes first, then the test (`main.rs:347-353`). 检查识别环境 is also a third name for 环境测试.
5. `build/使用说明.txt` 使用, 2nd dot | 这两项开启前会先说明风险。 | **第一次换成「完整模式」时会先说明风险。**
   - CONFIRMED. Only 完整模式 asks (`ui_events.rs first_ask`); 自动 asks nothing.
6. `rust/app/ui/dialogs/info.slint:164` | 完整模式还有花边 | **完整模式还会播放场景**
   - CONFIRMED. Every other place calls it 场景, and 玫瑰花边 is just one of eleven. A new player will not know what 花边 is.
   - Same fix in `build/使用说明.txt`: 遇到时会提醒你并播放场景 → **遇到时会提醒你，完整模式下还会播放场景**. In 基础模式 nothing plays on screen (`flow.rs:35-36`, `scenes.rs:203-211`).

## B. Sounds translated or stumbles

7. `rust/app/ui/dialogs/info.slint:15` | 本工具会进行截图并且在工具内分析，然后展示结果，无注入游戏。 | **工具只截取屏幕，在你的电脑上识别名字并显示结果，不注入游戏。**
   - The worst line in the app, and the first one a friend reads. 进行截图, 并且…然后… and 无注入 (无 cannot sit before a verb here) are machine Chinese.
   - The 完整模式 consent still covers marks drawn on the game. If the text is a wording the owner chose, ask first.
8. `rust/app/src/ui_events.rs:97` | 提醒和场景直接显示在游戏窗口，可能被游戏当成异常。 | **提醒和场景会直接显示在游戏上，可能被游戏判定为异常。** | 显示在游戏窗口 lacks 上; 当成异常 is not a phrase people use.
9. `rust/app/ui/dialogs/words.slint:33` | BWIKI 里的游戏词已经内置。新出的说法可以加在这里，导入时它们不会被推荐成标签。 | **BWIKI 上的游戏词已经自带了。有新词可以加在这里，导入时就不会当成标签。** | 它们 + 被推荐成 is English order; 内置 has no object.
   - `rust/app/ui/list/page.slint:233`: 导入时不会推荐成标签 → **导入时不会当成标签**
   - `rust/data/src/import/words.rs:30`: 内置游戏词里已经有了 → **自带的游戏词里已经有了**
   - `words.slint:57`: 已加 \{count} 个，点一个可以删掉 → **已加 \{count} 个，点一下就能删掉**
10. `rust/app/src/list/model.rs:235` | 「{tag}」{users} 人正在使用，是否确定删除？ | **有 {users} 人用了标签「{tag}」，确定删除吗？** | It reads as if the players are using the tag right now, or will be deleted. Its twin at `:233` already ends 确定删除…吗？
11. `rust/app/src/settings/rows.rs:84` | 清空数据后无法恢复，是否确定清空？ | **清空后无法恢复，确定清空吗？** | 是否确定 is form language, and the three sibling questions say 确定清空吗？
12. `rust/app/src/list/ops.rs:72` | 将删除 {} 条黑名单，确定清空吗？ | **将删除黑名单里的 {} 人，确定清空吗？** | You cannot count a 黑名单 in 条; the toast after it says 已清空 {count} 人. The 记录 and 嘉宾 questions read fine.
13. `rust/app/src/wiring/envtest.rs:84` | 无法截屏：{} | drop the prefix and show the message alone | CONFIRMED doubled: it shows 无法截屏：截图失败，再试一次.
    - `:82`: 无法截屏：没有屏幕 → **没有找到屏幕**
    - `:101,115,121,141`: 无法识别：{} → **识别失败：{}**
    - `rust/app/src/wiring/runner.rs:478`: 环境测试出错：{} appends a raw English panic text to the card → **环境测试出错，再试一次**, with the panic text only in the log
14. `rust/app/src/wiring/runner.rs:439` | 环境测试正在进行，测完会显示结果 | **正在测试，测完会显示结果**
    - `:441`: 环境测试没开始：识别功能没准备好 → **识别还没准备好，等会儿再测** (says what to do)
    - `:442`: 环境测试没开始：缺少示例图，请重新下载完整版 → **缺少示例图，请重新下载完整版**
15. `rust/data/src/diag/flow.rs:125` | 第一次检查要先找大厅（{first:.1} 秒）；窗口不动，之后每次约 {warm:.1} 秒 | **第一次要先找大厅，用了 {first:.1} 秒；游戏窗口不动的话，之后每次约 {warm:.1} 秒** | 窗口不动 alone reads as "the window is frozen".
16. `rust/app/src/ui_app.rs:1374` | 检查已在用 {DEFAULT_EFFECT_HOTKEY}，场景快捷键未设置 | **{DEFAULT_EFFECT_HOTKEY} 已经给检查用了，场景快捷键要另设一个** | 检查 as subject of 已在用 reads as a verb.
    - `ui_app_scene_music.rs:301`: 检查已在用这个键，换一个 → **这个键已经给检查用了，换一个**
    - `:301` and `rust/win/src/hotkey.rs:182`: 场景已在用这个键，换一个 → **这个键已经给场景用了，换一个**. This also matches 这个键被别的程序占了，换一个.
17. `rust/app/src/wiring/flow.rs:105-108` | 检查失败：读名字 / ：程序出错 / ：没能开始 / ：记录没存上 | 检查失败：**没读出名字** / keep / keep / **已检查，记录没存上** | The first is a noun where the others are sentences. The last is wrong: the check succeeded and only the save failed.
18. `rust/app/src/wiring/uncaught.rs:9` | 出了点问题 (label and tip the same) | label unchanged, tip **出了点问题，重新打开试试；还不行就导出日志** | Says neither what nor what next.
19. `rust/app/src/ui_wiring.rs:185` | 开机启动没设上 | **开机启动没设置成功，再试一次** | No next step. 没设上 is dialect-flavoured, though understandable.
20. `rust/app/src/ui_wiring.rs:222`, `rust/data/src/export.rs:231` | 桌面存不了文件，日志没导出 / …数据没导出 | **没能存到桌面，看看磁盘是不是满了，再试一次** | Reason and next step missing.
21. `rust/app/src/notices/update.rs:143` | 更新完成，正在重启… | **下载完成，正在重启安装…** | CONFIRMED: the update is installed only by the launcher after the restart. If the install fails, the player has already read 完成.
22. `rust/app/src/settings/rows.rs:71-73` | 直播画面 / 观众看到的黑名单卡片 / 玩家一、玩家二 | name **直播黑名单**, line **观众看到的黑名单名字**, choices **显示为玩家一** and 不显示 | 玩家一、玩家二 as a dropdown value reads as a list of two players. 直播画面 is also the name of the capture window, so one name means two things.
23. `rust/app/ui/dialogs/info.slint:84` | 右上角填写游戏名称 | **点右上角，填写你的游戏名** | No verb for the place. Everywhere else says 游戏名 and 点右上角填写游戏名.
24. `rust/app/ui/dialogs/info.slint:182`, `rust/app/ui/stream/guide.slint:89` | 在直播姬添加窗口捕捉 | **在直播姬添加「窗口」，放到游戏上面** | PLAUSIBLE: the picture beside it shows a dialog titled 窗口, not 窗口捕捉. The layering step is only in 使用说明, yet the app complains when it is missing. Check the menu name in 直播姬.
25. `rust/data/src/store/open.rs:68,85,102,109` | …文件读不了，这次改动不保存 / 这次记录不保存 | **…文件读不了，这次的改动不会保存，重新打开试试** (记录: **这次的记录不会保存，重新打开试试**) | 不保存 sounds like the app chose not to; no next step. The 坏了，已备份 halves are fine.
26. `build/launcher/Launcher.cs:64` | 缺少运行环境，请解压完整的压缩包后再打开。 | **文件不完整，请先把压缩包全部解压，再打开。** | 运行环境 is a technical word; also matches `engine.rs:138`.
    - `:205`: 新版本启动失败，已恢复到之前的版本。 → **新版本打不开，已换回之前的版本。**
    - `:213`: 更新未完成，已保留当前版本。 + raw system error → **更新没装上，还是原来的版本。** with the raw error only in the log. This prints a .NET message to the player.
27. `build/使用说明.txt` | 结果以消息显示在屏幕右下角 | **结果显示在屏幕右下角** | 以消息显示 is translated.
    - 会完整检查一次并给出报告 → **会完整测一遍，告诉你结果**
    - 如果安全软件拦截，请选择允许 → **杀毒软件拦截的话，选「允许」**
28. `build/notes/v2.0.0.txt:1,2` | 打开从 6.5 秒变成 0.5 秒 / 每次检查从 1.4 秒变成 0.8 秒 | **打开程序从 6.5 秒缩短到 0.5 秒** / **检查一次从 1.4 秒缩短到 0.8 秒** | 打开 as a bare subject stumbles, and 变成 does not say it is an improvement.
29. `docs/release-notes-2.0.md`, only if players will read it:
    - “从剪贴板粘贴” uses curly quotes; use 「」.
    - 嘉宾特效 → **嘉宾场景**.
    - 设置 › 环境测试 › 开始 → **设置 › 帮助 › 环境测试**. The row sits under 帮助.
    - 每次检查 there is a 环境测试 number taken before the last fix. The file admits it; the in-app note does not.

## C. Terms used two ways (my pick in bold)

- **截屏 / 截图:** 截图失败 (`worker.rs:65`), 截屏失败 (`check.rs:24`), 屏幕截图 (`setup.rs:5`), 截屏 (`flow.rs:11`), 无法截屏. Pick **截屏**; the step name becomes **截屏**.
- **Same failure, two names:** header 读不到屏幕, corner card 截图失败，再试一次. Pick **截屏失败**, tip 再试一次.
- **Reading names:** 识别 / 读名字 / 读到 / 没有读到名字. Pick **识别** for the feature and its status; 读名字 and 读对 are fine for timings. 识别还没准备好 (`flow.rs:100`) and 识别功能没准备好 (`runner.rs:441`): pick **识别还没准备好**.
- **Not found:** 没有找到大厅, 没有找到「推演成功」大厅, 没找到「推演成功」大厅 (`anchor.rs:154,155`). Pick **没有找到「推演成功」大厅**; the corner title may stay short.
- **Adding a guest, four ways:**
  - Toasts: 「{shown}」加进嘉宾了 (`ui_app.rs:1215`), 已加入嘉宾「{}」 (`history/mod.rs:262`). Pick **已加入嘉宾「{shown}」**, a pair with 已加入黑名单「{}」.
  - Menu: 加入嘉宾列表 beside 加入黑名单 (`history/mod.rs:218,232`), but the button says 加入嘉宾 (`history/page.slint:233`). Pick **加入嘉宾**: same length as its neighbour.
  - Error: 已经是嘉宾了 and the 已在嘉宾列表 chip are both fine.
- **Adding to 黑名单:** 已添加「{}」 (`ui_app.rs:1267`) and 已加入黑名单「{}」 (`:472`) report the same result. Pick **已加入黑名单「{}」**.
- **Import toast:** 已添加 {added} 人，合并 {merged} 人 (`ops.rs:105`), while the import table says 新增 / 合并. Pick **新增 {added} 人，合并 {merged} 人**.
- **场景 / 花边 / 特效:** pick **场景** (items 6 and 29).
- **直播画面** (capture window) and **直播画面** (settings row): see item 22.
- **BWIKI / BWiki 第五人格WIKI** (`words.slint:33`, 使用说明): pick **BWIKI**.
- **Spaces around numbers:** 3个场景, 5分钟前, 2小时前, 3天前, 1个月前, 1年前 (`guests/model.rs:140,162-175`, `list/model.rs:105-118`) but 共 8 人, 导入 5 人, 1.2 秒, 已加 7 个 elsewhere. Pick **with a space** (3 个场景, 5 分钟前). Dates such as 12月30日 can stay. Low priority.
- **Full stops:** the confirm question for 完整模式 and the 游戏词 help end in 。, other gray help lines do not. That is consistent enough (full sentences only), so no change.

## Not covered

- I saw about 40 of the 81 pictures (dark and tall variants and the kit gallery skipped), and nothing running on Windows.
- The word lists in `suggest.rs` were only skimmed.
- English text in app.log and the log export was not judged.
- 源码运行时不能更新 was left out because installed players never see it.
- The item 24 menu name could not be checked without 直播姬.
- No tests were run.
