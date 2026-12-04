# Feature checklist: v1.0.1 (Python) against the Rust rewrite

Built 2026-12-01 from `blacklist_detect/` (v1.0.1) and `rust/` at `claude/duet-blacklist-features` d98e45b. Rust status was
read along the code path: Slint callback -> `Bus` (`ui_events.rs`) -> `MainUi::pump/apply/answer` (`ui_app.rs`) ->
`ui_wiring::handle` (runner). An event no step handles is only logged (`main.rs:265`), so its button counts as missing.
Paths: Python under `blacklist_detect/`, Rust under `rust/app/` unless named (`win/`, `overlay/`). Status: done, missing,
differs (how). d98e45b added 嘉宾's 撤销; it was built and tested on Linux afterwards (guests::tests::undo_puts_a_deleted_guest_or_combo_back,
ui_app::tests::guest_delete_and_add_can_be_undone_from_the_toast).

## Header and 检查 panel

| Item | Python | Rust | Status |
|---|---|---|---|
| Tabs 记录 / 黑名单 / 嘉宾 / 设置 with counts | ui.py:653, 2001 | ui/shell/header.slint:8, src/shell/mod.rs:247 | done |
| Status pill (自动检查中 / 手动检查 · key) opens 检查 panel | ui.py:705, 4576 | header.slint:54, shell/mod.rs:104 | done |
| Pill shows problems (识别还没准备好 / 读不到屏幕 / 检查失败) | ui.py:3515 | ui_app.rs:150, wiring/flow.rs | done |
| Pill 出了点问题 on an uncaught error | ui.py:3510 | — | missing |
| Pill shows a settings load warning at start | ui.py:623 | wiring/startup.rs:187 | differs: log only |
| Pill 正在准备识别 while models load | ui.py:3287 | shell/mod.rs (正在准备识别) | done |
| 有更新 pill, opens 发现新版本 card (稍后 / 立即更新) | ui.py:688, 4688, 4711 | header.slint:113; shell/mod.rs:119 has_update always false; UpdateOfferWindow never made | missing |
| Profile chip: click to type 游戏名, Enter keeps, Esc reverts | ui.py:710, 1437 | header.slint:129, 198; shell/mod.rs:311; ui_app.rs:337 | done |
| Panel closes on Esc / tab change | ui.py:1593, 721 | main.slint:108 | done |
| 显示 基础模式 / 完整模式 | ui.py:1030, 2951 | check_panel.slint:79; ui_wiring.rs:14 | done |
| First 完整模式 asks 开启完整模式 / 保持基础模式 | ui.py:222, 2930 | — | missing |
| 基础模式 forces 手动 and remembers 自动 (auto_resume) | ui.py:2957 | wiring/life.rs:147 set_safe unused; ui_wiring.rs:14 plain replace | differs: 自动 stays on in the store |
| 显示 ⓘ guide (显示, 2 pictures) | ui.py:3350, ui_dialogs.py:803 | check_panel.slint:89; ui_dialogs.rs:378 | done |
| 方式 自动 / 手动; 自动 disabled in 基础模式 | ui.py:1036, 3071 | check_panel.slint:96-103; ui_wiring.rs:15 | done |
| 检查 hotkey box: click, 请按下快捷键, Esc cancels, rules notes (最多两个键 ...) | ui.py:3078-3245 | parts.slint:63; ui_app.rs:198; win/src/hotkey.rs:167 | done |
| Hotkey box disabled while 自动 | ui.py:3131 | check_panel.slint:108 | done |
| Note 这个键被别的程序占了，换一个 | ui.py:3147 | wiring/runner.rs:34 taken_note | differs: other words (被别的程序占用…关掉它或换一个键) |
| Note 快捷键 X 已不能用 (dropped key from an old version) | ui.py:3247, 3263 | — | missing |
| 直播模式 关闭 / 开启 | ui.py:1045, 3338 | check_panel.slint:124; ui_wiring.rs:16 | done |
| 直播模式 first 开启 opens its guide | ui.py:3338 | src/stream/mod.rs:185 on_choice never called | missing |
| 直播姬 state beside 直播模式 (✓ 已连上直播姬 / 4 warnings) | ui.py:3043, livehime.py:37 | shell/mod.rs:127 stream always None | missing |
| 直播模式 ⓘ guide (直播模式说明) | ui.py:3347, ui_dialogs.py:796 | ui_dialogs.rs:388 | differs: one of the 6 dialogs (handoff) |
| Global shortcuts Ctrl+1..4, Ctrl+F, Ctrl+N, Ctrl+I | ui.py:2124 | main.slint:106 handles only Esc | missing |

## 黑名单 page

| Item | Python | Rust | Status |
|---|---|---|---|
| Tag side: 全部 + tags with counts, click filters | ui.py:846, 1243 | ui/list/page.slint:139; list/bind.rs | done |
| + 新标签: heading becomes a box; 标签已存在 | ui.py:1290 | page.slint:130; list/ops.rs:140 | done |
| Tag rename in place (pencil / double-click) | ui.py:1318 | cells.slint:17; ops.rs:153 | done |
| Tag right-click 编辑 / 删除 | ui.py:1279 | cells.slint:55; page.slint:152 | done |
| 删除标签 question, then removed | ui.py:1356 | ui_events.rs:103, 80 | done |
| Tag list keys Enter/F2 rename, Delete remove | ui.py:2088-2100 | — | missing |
| Search box (名字、标签或原因) | ui.py:756 | page.slint:44 search-edited | done |
| Table 名字 / 标签 / 原因 / 最近遇到, hover row | ui.py:796, 1982 | page.slint:211, 229 | done |
| Sort by 名字 / 最近遇到 | ui.py:1862 | page.slint:222 | done |
| Column drag-reorder and resize, saved | ui.py:808, 1827-1853 | ListAction::ColumnOrder/Widths exist; no Slint callback sends them | missing |
| Eye on 名字: mask names; locked while 直播模式 | ui.py:1966 | page.slint:223; list/ops.rs:53 | done |
| Click / Enter on row opens 编辑 | ui.py:2306, 2088 | page.slint:303 | done |
| Delete key deletes row with 撤销 | ui.py:2098 | page.slint:307; ops.rs:112 | done |
| Row right-click 编辑 / 复制名字 / 删除 | ui.py:2197 | page.slint:264 | done |
| 复制名字 toast (masked when hidden), clipboard real name | ui.py:2238, 2846 | ops.rs:72; ui_app.rs:342 | differs: an older 撤销 stays on the copy toast |
| 更多 › 复制名单 (已复制 N 人) | ui.py:2251 | ops.rs:78 | done |
| 更多 › 按原因补标签 | ui.py:1286 | ops.rs:136 | done |
| 更多 › 清空黑名单 question, 已清空 N 人 + 撤销 | ui.py:2032 | ui_events.rs:102; ops.rs:119 | done |
| 删除 toast 已删除「名」 + 撤销 | ui.py:2242 | ops.rs:112 | done |
| 添加 dialog (名字, 标签, 原因; errors 请填写名字 …) | ui.py:2261, ui_dialogs.py:117 | ui_dialogs.rs:150 | done |
| 添加: 已添加「名」 toast + 撤销 | ui.py:2273 | ui_app.rs:550 store.add only | missing |
| 添加/编辑 a 嘉宾 name: 移到黑名单 question | ui.py:2058 | — | missing |
| 编辑 dialog, 删除 in it (with 撤销); masked name | ui.py:2312 | ui_dialogs.rs:150; ui_app.rs:556 | done |
| 批量导入 (preview, statuses 合并 / 已在黑名单 / 已在嘉宾列表, 导入 N 人) | ui.py:2275, ui_dialogs.py:310 | ui_dialogs.rs:204 | done |
| 确认导入 tag suggestions, 返回 | ui_dialogs.py:451 | ui_dialogs.rs:271; ui_app.rs:566 | done |
| Import toast 已添加 N 人，合并 N 人 + 撤销 / 都已经在黑名单里了 | ui.py:2294-2301 | ops.rs:87 | done |
| 撤销 timings: 4 s toast, 8 s with 撤销, dropped on a later change | ui.py:2070, ui_kit.py:611 | ListData.notice never cleared | differs: toast and 撤销 stay until the next toast |
| Empty state 黑名单还是空的 + 批量导入 / 添加; 没有找到「x」; 没有使用「t」标签的玩家 | ui.py:834, 1943 | page.slint:289; list/model.rs | done |

## 嘉宾 page

| Item | Python | Rust | Status |
|---|---|---|---|
| Toolbar 搜索, 场景管理, 添加组合, 添加嘉宾, 更多 | ui_likes.py:416-438 | guests/page.slint:98-106 | done |
| 我 row (green 我 tag, 点右上角填写游戏名) opens 我的场景 | ui_likes.py:534, 701 | guests/model.rs; ui_dialogs.rs:319 | done |
| 组合 rows (blue tag, struck-out gone 嘉宾) | ui_likes.py:560 | guests/model.rs | done |
| Table 名字 / 昵称 / 场景 (dots) / 原因 / 最近遇到 | ui_likes.py:455 | guests/page.slint:138 | done |
| Drag rows into order | ui_likes.py:225, 769 | page.slint:67; guests/mod.rs Move | done |
| Enter opens, Delete deletes | ui_likes.py:643 | page.slint:169-170 | done |
| Right-click 编辑 / 复制名字 / 置顶 / 删除; 组合 编辑 / 删除; 我 编辑 | ui_likes.py:825 | page.slint:285-322; guests/model.rs:57 | done |
| 删除嘉宾: 已删除「名」 + 撤销 (8 s) | ui_likes.py:781, 804 | guests/mod.rs DeleteGuest; ui_app.rs:223 | done (d98e45b, untested) |
| 删除组合: 已删除组合「a + b」 + 撤销 | ui_likes.py:753 | guests/mod.rs DeleteCombo | done (d98e45b, untested) |
| 添加嘉宾: 「名」加进嘉宾了 + 撤销 | ui_likes.py:667 | ui_app.rs:578 | done (d98e45b, untested) |
| 更多 › 复制名单 | ui_likes.py:789 | guests/mod.rs CopyList | done |
| 更多 › 清空嘉宾列表 question, 已清空 N 人 + 撤销 | ui_likes.py:796 | ui_events.rs:82 Yes::ClearGuests -> None | missing: the yes does nothing |
| 复制名字 toast | ui_likes.py:867 | guests/mod.rs CopyName | done |
| Toast 4 s, 8 s with 撤销 | ui.py:2070 | ui_app.rs:223, guest_toast_ms | done (d98e45b) |
| 添加嘉宾 / 编辑嘉宾 dialog (名字, 昵称, 原因, scenes, preview; errors 已经是嘉宾了 …) | ui_likes.py:260 | ui/guestedit/guest_dialog.slint; guestedit/mod.rs | differs: one of the 6 dialogs (handoff) |
| 编辑嘉宾 删除 | ui_likes.py:356 | ui_app.rs:604 | done |
| 我的场景 dialog | ui_likes.py:361 | ui_dialogs.rs:319 (me) | differs: one of the 6 dialogs |
| Empty state 嘉宾列表还是空的 + 场景管理 / 添加嘉宾; 没有找到「x」 | ui_likes.py:487, 617 | page.slint:329 | done |

## 组合

| Item | Python | Rust | Status |
|---|---|---|---|
| 添加组合 with < 2 嘉宾: tip 先添加至少两位嘉宾 | ui_likes.py:726 | guests/page.slint:102 button disabled, so guests/mod.rs:217 Say is never sent | differs: greyed button, no tip |
| 添加组合 / 编辑组合 dialog (tick 嘉宾, scenes, preview) | ui_guests.py:62 | guestedit/combo_dialog.slint; guestedit/dialogs.rs:142 | differs: one of the 6 dialogs |
| Errors 至少选两位嘉宾 / 已有这几位嘉宾的组合 | ui_guests.py:144-147 | guestedit/dialogs.rs combo_among (from `claude/duet-blacklist-group-tip`) | done on `claude/blacklist-2.0-gaps`. This row said done on Dec 1, but the checks were only on the unmerged group-tip branch: 2.0.0 at 1d69b91 saved a 组合 of 0 or 1 嘉宾, or a copy |
| Save / 编辑组合 删除 (with 撤销) | ui_likes.py:726-761 | ui_app.rs:609, 614 | done |

## 场景管理

| Item | Python | Rust | Status |
|---|---|---|---|
| Dialog opens from 嘉宾 (toolbar, empty state) | ui.py:2150, ui_effects.py:969 | ui_dialogs.rs:360 | differs: one of the 6 dialogs |
| Scene list, click shows and plays quietly in preview | ui_effects.py:564 | guestedit/dialogs.rs:226; ui_app.rs preview_click | done |
| Spot ✓: the 场景 hotkey plays this scene (saved) | ui_effects.py:574 | guestedit/dialogs.rs:234 ticks the row; GiveHotkey handled nowhere | missing: not saved |
| ▶ 播放 / 暂停: scene with its 配乐 | ui_effects.py:580, 622 | ui_app.rs preview_click (S::Play) | differs: silent, 配乐 not wired |
| 场景快捷键 box (takes a key, 未设置, Backspace clears, notes) | ui.py:665, 3163 | scene_manager.slint:62 plain text Field, no callback | missing |
| 配乐 list: 默认 · N 秒 / 默认（无声）, songs ▶, choose | ui_effects.py:136, 713 | guestedit/dialogs.rs:219 always 默认（无声）; ChooseSong/Listen unhandled | missing |
| 音量 slider (saved, heard once let go), 已静音 note | ui_effects.py:742-752, 732 | ui_dialogs.rs:366 fixed 100; Volume unhandled | missing |
| 上传 配乐 (file picker, 正在读取…, errors) | ui_effects.py:802 | scene_manager.slint 上传; SceneAction::Upload unhandled | missing |
| 选择片段 trim dialog (试听, 截取, 微调, 确定) | ui_sound_trim.py:281 | ui/dialogs/sound.slint:86 never opened | missing |
| ✕ 删掉这首 | ui_effects.py:786 | — | missing |
| Preview pauses when minimized / game in front | ui_effects.py:942-963 | — | missing |

## 记录 page

| Item | Python | Rust | Status |
|---|---|---|---|
| Day folders (今天 / 昨天 / M月D日), fold on click | ui.py:2380, 2461 | history/page.slint:50; ui_app.rs:310 | done |
| Check times with ⚠ count | ui.py:2405 | history/page.slint:71 | done |
| × on a time row deletes it | ui.py:2449 | — | missing |
| 更多 › 删除 / 清空记录 | ui.py:2535 | history/page.slint:232; ui_app.rs:318 | done (删除) |
| 清空记录 question, then cleared | ui.py:2538 | ui_events.rs:82 Yes::ClearRecords -> None | missing: the yes does nothing |
| Seats: red 黑名单 (黑名单：stored), rose 嘉宾, green 我, 未识别 | ui.py:2598 | history/mod.rs | done |
| Click a listed seat opens 编辑 / 编辑嘉宾 | ui.py:2851 | ui_events.rs:136; ui_app.rs:283 | done |
| Seat ♥ 加入嘉宾 / 🚫 加入黑名单 on hover, toasts + 撤销 | ui.py:2738, 2879, 2895 | — | missing |
| Seat right-click 编辑 / 加入黑名单 / 加入嘉宾列表 / 复制名字 | ui.py:2830 | — | missing |
| Keys: Enter on seat, Space/Enter folds day, Delete removes time | ui.py:2104-2116 | — | missing |
| Empty state 还没有记录 + how a check starts (mode-dependent) | ui.py:993, 4568 | history/page.slint:141 fixed hint | differs: hint always 自动 wording |

## 设置 常规 / 帮助 / 关于

| Item | Python | Rust | Status |
|---|---|---|---|
| Catalog 常规 / 帮助 / 关于, Enter to first control | ui.py:999, 2169 | settings/rows.rs:7; settings/page.slint:39 | done |
| 开机启动 关闭 / 开启 (shows Windows' state) | ui.py:1074 | rows.rs:44; ui_wiring.rs:99; ui_app.rs:142 passes autostart_on=false | differs: always shows 关闭; preview never writes |
| Toast 开机启动没设上 | ui.py:3489 | ui_wiring.rs:111 | differs: log only |
| 关闭窗口时 最小化到托盘 / 退出程序 | ui.py:1080 | rows.rs:51; settings/mod.rs:82 | done |
| 全局声音 播放 / 静音 (stops what plays) | ui.py:1087, 2998 | rows.rs:55; ui_wiring.rs:33 | done |
| 主题 浅色 / 深色 / 跟随系统 | ui.py:1093, 1550 | rows.rs:61; shell/mod.rs:128 dark only for "dark" | differs: 跟随系统 never follows Windows |
| 主题色 (hidden in v1.0.1, THEME_PICKER off) | ui.py:1138 | — | done (hidden in both) |
| 帮助 › 环境测试 开始: progress card (5 steps, 重试) | ui.py:3360, ui_setup.py:40 | ui_wiring.rs:45; runner.rs:293; SetupWindow never made | differs: runs silently, result in log |
| 环境测试 report (FlowReportDialog: bars, facts, 导出日志) | ui_dialogs.py:864 | info.slint:212 never opened | missing |
| 环境测试 by itself on first open and after an update | ui.py:3353 | — | missing |
| 帮助 › 导出日志: Desktop file, Explorer select, toast | ui.py:3321 | ui_wiring.rs:139 | differs: words under the row, not a toast |
| 关于 › 检查更新 with 当前版本; answer beside it (已是最新版本 / 检查更新失败 / 源码运行时不能更新) | ui.py:4662, 4755 | rows.rs:65; runner.rs:270; update_note never set | differs: button looks, no answer shown |
| 关于 › 使用声明 查看 (知道了) | ui.py:3318 | ui_app.rs:420 | done |
| 关于 › 清空数据 question, then reset everything | ui.py:1378 | ui_events.rs:82 Yes::Reset -> None | missing: the yes does nothing |

## 直播模式

| Item | Python | Rust | Status |
|---|---|---|---|
| 直播画面 window mirroring the marks (no 黑名单 names) | ui_stream.py:106 | src/stream_marks.rs:50; stream/mirror.rs | done |
| Names masked on pages while on | ui.py:1958 | list/ops.rs:53 | done |
| Placement following 直播姬's scene file | ui_stream.py:396-447 | stream/mirror.rs | done |
| 直播姬 status in panel | ui.py:3043 | — | missing (see header) |
| Guide on first 开启 | ui.py:3338 | — | missing (see header) |

## On-game marks, cards, notices, sounds

| Item | Python | Rust | Status |
|---|---|---|---|
| Gold 检查中 block on the button | ui.py:3874, ui_overlay.py:1164 | src/wiring/marks.rs (checking) | done |
| Ring + 黑名单 card (red) | ui.py:4478, ui_overlay.py:465 | overlay/src/marks.rs:47, cards.rs:186 | done |
| 嘉宾 card + rose ring / heart badge, 我 alone | ui.py:4509, ui_overlay.py:650 | overlay/src/cards.rs:211, marks.rs:137 | done |
| 未发现黑名单 ring + 人未识别 | ui.py:4040, ui_overlay.py:804 | overlay/src/marks.rs | done |
| Red glow at the screen edges with a 黑名单 hit | ui.py:4372, ui_alert.py:30 | src/notices/glow.rs exists, nothing calls it | missing |
| Marks fade in, follow the game window | ui_overlay.py:276 | wiring/marks.rs (tick, follow) | done |
| 嘉宾 scenes over the game (LoveBorder, 11 scenes) | ui.py:4383, ui_love.py:27 | wiring/scenes.rs; scenes/src | done |
| Scene music with its 场景 (lobby, 我), 静音 respected | ui.py:3892-3917 | wiring/flow.rs:414 | done |
| 场景 hotkey plays the chosen scene at once | ui.py:4208 | wiring/runner.rs:205 | done |
| 基础模式 corner notices (检查中 / N 名黑名单 / 未发现黑名单 / 嘉宾 / 没有找到大厅 / 检查失败), 8 s | ui_notice.py:365-516 | src/corner_port.rs:37; notices/corner.rs | done |

## Tray and startup

| Item | Python | Rust | Status |
|---|---|---|---|
| Tray menu 显示主窗口 / 退出; click shows window | ui.py:736, 4865 | win/src/tray/model.rs:55; wiring/life.rs:101; main.rs:299 | done |
| Close to tray (关闭窗口时) | ui.py:4874 | main.rs:242; life.rs:84 | done |
| Started with Windows stays in tray | ui.py:262 | life.rs:120; main.rs:216 | done |
| Single instance: second launch shows the window | ui.py:326-359 | main.rs:318 | done |
| First-run 使用声明 (同意并继续 / 不同意 closes) | ui.py:3289, ui_dialogs.py:582 | ui_app.rs:164; ui_wiring.rs:20-24 | done |
| First-run welcome guide 欢迎使用 (开始使用) | ui.py:3289, ui_dialogs.py:613 | info.slint:63 never opened | missing |
| Window size and position restored and saved | ui.py:443-455, 4592 | shell/mod.rs:158 window_size unused | missing |

## Updater

| Item | Python | Rust | Status |
|---|---|---|---|
| Update at start installs before use (UpdateDialog opens by itself) | ui.py:4777, ui_update.py:113 | runner.rs offer only; update_port.rs:30 opens only from the pill | missing |
| Half-hourly / on-return look offers 有更新 | ui.py:4646, 4655 | wiring/life.rs:46, 64 (look); pill never shown | differs: looks, offers nothing |
| UpdateDialog: 下载中 N%, 跳过, 重试, 前往下载, 更新完成，正在重启… | ui_update.py:113-249 | src/notices/update.rs; update_port.rs | done (unreachable, see above) |
| Toast 已更新到 X after restart | ui.py:4839 | — | missing |
| Toast 更新没装上 after repeated failure | ui.py:4822 | — | missing |

## Logs / export

| Item | Python | Rust | Status |
|---|---|---|---|
| Export log file on Desktop, Explorer select | ui.py:3321 | ui_wiring.rs:139 | done |
| Log carries the last 环境测试 report | ui.py:3325 | runner.rs flow_report; ui_wiring.rs:142 | done |
| Events never log names | logs.py | ui_events.rs:23 | done |

## Dialog frame (all dialogs)

| Item | Python | Rust | Status |
|---|---|---|---|
| Click outside closes; with changes the card shakes | ui_kit.py:934-972 | ui/kit/frames.slint:25 (shake exists); dialogs/frame.slint:26 Stage has no outside click | missing |
| Esc closes a dialog | ui_kit.py:750 (QDialog) | no Key.Escape in ui/dialogs or ui/guestedit | missing |
| × closes | ui_kit.py:819 | dialogs/frame.slint:152 | done |

## Summary

| Area | done | missing | differs |
|---|---|---|---|
| Header and 检查 panel | 12 | 7 | 4 |
| 黑名单 page | 22 | 4 | 2 |
| 嘉宾 page | 15 | 1 | 2 |
| 组合 | 2 | 0 | 2 |
| 场景管理 | 1 | 8 | 2 |
| 记录 page | 5 | 5 | 1 |
| 设置 | 5 | 3 | 6 |
| 直播模式 | 3 | 2 | 0 |
| On-game | 9 | 1 | 0 |
| Tray and startup | 5 | 2 | 0 |
| Updater | 1 | 3 | 1 |
| Logs / export | 3 | 0 | 0 |
| Dialog frame | 1 | 2 | 0 |
| **Total** | **84** | **38** | **20** |

Missing: 出了点问题 pill; 有更新 pill and offer card; 完整模式 consent; 已不能用 note; 直播模式 first-on guide; 直播姬 status;
Ctrl shortcuts; tag keys; column reorder/resize; 添加 toast + 撤销; 移到黑名单 question; 清空嘉宾 (yes does nothing);
场景管理 ✓ spot save, 场景快捷键, 配乐 list, 音量, 上传, 选择片段, ✕ 删掉这首, preview pause; 记录 × row, 清空记录 (yes
does nothing), seat ♥/🚫, seat menu, 记录 keys; FlowReport; 环境测试 on first open / after update; 清空数据 (yes does
nothing); red screen glow; welcome guide; window size/position; update at start; 已更新到; 更新没装上; dialog click outside
/ shake; dialog Esc. (直播模式's two rows repeat the header's and are counted in both areas.)

Differs: load warning log only; 基础模式 leaves 自动 on; hotkey-taken words; 直播模式说明, 添加/编辑嘉宾, 我的场景, 添加/编辑组合,
场景管理 dialogs (the 6 of the handoff); 黑名单 copy toast keeps an old 撤销; 黑名单 toast never cleared; 添加组合 greyed with
no tip; 场景管理 ▶ 播放 silent; 记录 empty hint fixed; 开机启动 always 关闭; 开机启动没设上 log only; 跟随系统; 环境测试 silent;
导出 words under the row; 检查更新 shows no answer; periodic update look offers nothing.

Not checked here: the 21 v1.0.1 screens with no Rust screenshot (handoff 5.3); pixel match of any screen.
