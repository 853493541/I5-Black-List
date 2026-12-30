**Verdict: NOT READY.** 选择片段 (finding 1) is visibly broken, and white-on-light-blue buttons in 深色 (2) are hard to read. The rest is polish.

I looked at all 81 pictures except kit/. Paths are under `rust/app/ui/` unless they start with `rust/`. Pixel figures are picture pixels at 150 %; "px" in code terms is logical.

## Broken or hard to read

1. **CERTAIN** `dialogs/trim`, `trim-keys`: the waveform lies over other things.
   - It touches the title 选择片段, completely hides the song's name, and runs under 播放 / 截取刚听到的 5 秒. The time "0:00.2 / 0:20.0" is printed on the wave at 1.8:1.
   - Cause: `dialogs/sound.slint:154`. The FocusScope `wave-keys` round the 560x104 Waveform has no height, so the layout gives it almost none and the wave spills out both ways. The app opens this same component (`rust/app/src/ui_app_scene_music.rs:407`).
   - Fix: `height: 104px` on `wave-keys`, plus a test that the parts do not overlap.
2. **CERTAIN** `list/rust-normal-dark` 添加, `notices/update_failed_dark` 重试: white words on #6aa6f0 measure 2.52:1. Other dialogs use dark words there (7.5:1), so 深色 has two looks for the main button.
   - Cause: hard-coded `#ffffff` in `list/parts.slint:99`, `guests/parts.slint:74` (添加嘉宾) and `notices/update.slint:18` (重试, 立即更新, 前往下载).
   - Fix: `p.on-accent`.
3. **CERTAIN** `stream/slint-panel-*-dark`: in 深色, 已连上直播姬 is dark green on dark (3.04:1), and the chosen 关闭 / 开启 is white on light blue (2.52:1).
   - Cause: `StreamTones.dark` (`stream/parts.slint:10`) is set only by the picture window and by a guide the app does not open. The real panel (`shell/check_panel.slint:131`) never sets it.
   - Fix: use `p.green` and `p.on-accent`, and drop StreamTones.
4. **LIKELY** 检查 panel, no picture (from reading): 直播姬场景里还没有「直播画面」 is 15 characters x 12 px = 180 px, but the text gets 183 - 8 = 175 px, so its end becomes "…".
   - Cause: `shell/check_panel.slint:135`, `stream/panel.slint:39`.
   - Fix: `status-room` of about 192 px (the row has about 194 left), or shorter words.

## Text: lone words, uneven lines, wrong words

5. **CERTAIN** `dialogs/game-words*`: the gray hint wraps to leave "成标签。" alone. Cause: `dialogs/words.slint:38`. Fix: shorten it to one line, e.g. 常见游戏词已内置，这里加新的，导入时不会推荐成标签.
6. **LIKELY** `dialogs/confirm`: "…里找 / 回。" leaves one character alone. That sentence is made up in the picture test (`rust/app/src/dialogs/render.rs:320`), but any real question a little over 25 characters does the same in the 400 px card. Cause: `dialogs/names.slint`, ConfirmDialog. Fix: one sentence per line, and check each real question's length. 开启完整模式's question is 25 characters, 350 of 352 px.
7. **CERTAIN** `dialogs/disclaimer`: the text after "1." starts 5 pixels left of the text after "2." and "3.". Cause: the number has no fixed width, `dialogs/info.slint:34`. Fix: about `width: 16px`.
8. **CERTAIN** `dialogs/display`: the hint breaks inside a word, "完整模 / 式直接标在游戏上". Cause: `dialogs/info.slint:155`. Fix: two lines, 基础模式：右下角提示 / 完整模式：直接标在游戏上.
9. **CERTAIN** `dialogs/batch`, `batch-empty`: step 3 says 选标签并导入, but the button at step 2 already says 导入 5 人 and the foot says 导入后下一步可以给他们加标签. The player cannot tell whether the tags come before or after. Cause: `dialogs/batch.slint` (foot text and button in BatchAddDialog; Steps near the top). Fix: button 下一步（5 人）, foot 下一步选标签.
10. **CERTAIN** `dialogs/batch-empty`: 贴进来后，每个人会标出 explains four badges; the result table has a fifth, 已在嘉宾列表. Cause: `dialogs/batch.slint`, HowTo list. Fix: add it. The panel is full, so tighten the spacing.
11. **CERTAIN** `dialogs/batch-error`: 没有读到名字 in red above and 还没有名字 at the foot say the same thing twice, over an empty table headed 0/0. Cause: `dialogs/batch.slint`, DialogFooter text. Fix: no foot text while there is an error.
12. **CERTAIN** `notices/update_failed`: the title still says 正在更新到 v… after the download failed, and the failure is in the same small gray as a normal hint. Cause: `rust/app/src/notices/update.rs:81` (title never changes) and the status Text in `notices/update.slint` (always `p.muted`). Fix: title 更新失败, message in `p.red`.
13. **LIKELY** `dialogs/stream` against `settings/general`: the guide says 观众看不到黑名单, while 设置 offers 直播画面 "观众看到的黑名单卡片: 玩家一、玩家二" as the default. The guide's 观众看到 picture also keeps the red edge but shows no card. Cause: `dialogs/info.slint:173`. Fix: 观众看不到黑名单的名字, and a matching picture.

## The same thing drawn differently on different screens

14. **CERTAIN** 黑名单 and 嘉宾 pages do not match, seen when switching tabs:
    - header row 38 px against about 41;
    - search words start 32 px in against 39;
    - 最近遇到 in black against gray, and "—" against blank when never met;
    - 添加 normal weight against 添加嘉宾 600;
    - 嘉宾 names sit 2 px right of their header (16 against 14).
    - Causes: `list/page.slint:292,330`, `list/parts.slint` (Button, Field), `guests/page.slint` (x 39px, x 16px, colour), `guests/parts.slint:73`. Fix: one set of numbers.
15. **CERTAIN** `main/history`: the 我 chip is gray after the name; on 嘉宾 it is green before the name. Cause: `history/page.slint`, SeatTile "me" (`p.chip-bg`). Fix: green ink on `p.surface`.
16. **CERTAIN** The "…" button is drawn three ways: spaced dots (黑名单), small dots (嘉宾), dots touching each other (记录). Causes: `list/parts.slint` "more", `guests/parts.slint:25`, and 记录's icon. Fix: one icon.
17. **CERTAIN** The dialogs' × is about 15 pixels in most, about 11 in the 嘉宾, 组合, 场景 and update dialogs. Causes: `dialogs/frame.slint` (20 px icon), `guestedit/parts.slint:317` (14 px), `notices/update.slint` (16 px). Fix: one size.
18. **CERTAIN** Dialog buttons are 32 px high in most dialogs and 34 in the guestedit ones. Cause: `guestedit/parts.slint:229`. Fix: 32.
19. **CERTAIN** `dialogs/suggest`: table headers are larger than the names under them and have no tint; 批量导入's step 2 has 13 px headers on a tint. Cause: PreviewTable in `dialogs/names.slint`. Fix: 13 px and `p.bg`.

## Alignment and lists

20. **CERTAIN** `guestedit/场景管理-long-song`: each song's ✕ sits in a different place (x = 661, 685, 1054). Cause: the filler Rectangle comes after ✕ in the row, `guestedit/scene_manager.slint` (song row). Fix: put the filler before ✕ so they line up on the right.
21. **CERTAIN** `guestedit/添加嘉宾`, `编辑嘉宾`, 组合, `我的场景`: 播放场景 sits 11 pixels lower than 名字 / 已添加的嘉宾 on the same row. Cause: ScenePane's 32 px TickBox beside a plain label, `guestedit/parts.slint:43,181`. Fix: align the first line.
22. **CERTAIN** `dialogs/game-words-full`: the list ends in a 2-pixel sliver of the next pills and has no scrollbar, so nothing says there are more. Cause: a bare Flickable of 220 px, `dialogs/words.slint:62`. Fix: a height that shows half a row, plus ScrollMark as in 批量导入.
23. **CERTAIN** `settings/*`: the lines between settings alternate 1 and 2 pixels at 150 % (y = 234 thin, 319 thick, 404 thin, 490 thick); dialog foot lines vary the same way. Cause: 57 px row steps with a 1 px Hairline, `kit.slint` Hairline, `settings/rows.slint:109`. Fix: `height: 1phx`, or an even row step.
24. **CERTAIN** `setup-running`, `setup-ok`: about 16 pixels under the last line against 36 at the sides; the card looks cut off. Cause: probably the negative spacer `Rectangle { height: 4px - 12px; }` in `settings/setup.slint` (I did not test this). Fix: remove it and set the gap directly.
25. **CERTAIN** Low contrast and nameless buttons:
    - 批量导入's unticked rows fade the 原因 to 2.0:1 (light) and 2.6:1 (dark), though the player must read them to decide. `dialogs/batch_table.slint` `fade` 0.5; use about 0.75.
    - Gray counts on the chosen 全部 row are 3.8:1 light, 3.9:1 dark. `list/cells.slint:50`; use `p.text` when chosen.
    - 选择片段's ◀ ▶ nudge buttons have an empty accessible name, and ▶ is the same sign as 播放. `dialogs/sound.slint:189`.

## Not defects (checked and dropped)

- 开机启动 gray: probably the Linux test run; not checked on Windows.
- `toast*` pictures: that window is only used by tests; the pages draw their own toast.
- `update_offer` cut off at the foot: the picture's size.
- `stream/slint-guide-*`: the app opens `dialogs/stream` instead.
- Bold digits beside thin 汉字: the stand-in font.
- No tooltips: the player asked for none.

## Clean pictures

`list/rust-empty`, `list/rust-stress`, `main/history/rust-empty`, `dialogs/add`, `add-tall`, `edit`, `guide`, `flow`, `flow-tall`, `soundwave`, all `notices/notice_*`, `update_downloading`, `update_restarting`, `update_full`, `update_tall`. `setup-failed` holds up with its long message.

## Not covered

- No pictures existed for: the open 检查 panel, menus and dropdowns, hover and focus, 记录 / 嘉宾 / 场景 / 环境测试 in 深色, the 嘉宾 list with 组合 rows, scenes and long names, and the real wording of every 确认 question. I only read parts of their code.
- 9,999 people was judged from code: the 批量导入 header drops to 12 px above 999 and still fits, with about 11 px to the next column.
- 100 % and 200 % scale and real Microsoft YaHei widths: not checked, so findings 5, 6 and 8 should be confirmed once on Windows.
- I went well past the 28-call mark because each picture counts as a call. Nothing in the repo was changed; two contact sheets are in the scratchpad.
