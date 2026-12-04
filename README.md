### Screens: Rust beside v1.0.1 (150 %, light, ui_shots.py's made-up data)

16 compared, 9 flagged (over 10 % of pixels differ; text alone makes a few %). Pictures: the input-report artifact, screens/pairs.

| screen | differs | | v1.0.1 size | Rust size |
|---|---|---|---|---|
| dlg_使用声明 | 68.1 % | **flagged** | 780x380 | 1350x609 |
| dlg_编辑黑名单 | 62.1 % | **flagged** | 660x578 | 1350x705 |
| dlg_显示说明 | 56.4 % | **flagged** | 1076x640 | 1350x737 |
| dlg_批量导入 | 51.0 % | **flagged** | 1020x404 | 1350x618 |
| dlg_直播模式说明 | 49.4 % | **flagged** | 1076x670 | 1350x752 |
| dlg_场景管理 | 32.9 % | **flagged** | 1098x870 | 1350x923 |
| dlg_添加组合 | 27.6 % | **flagged** | 1062x871 | 1128x904 |
| dlg_编辑嘉宾 | 26.0 % | **flagged** | 1098x871 | 1164x904 |
| dlg_添加嘉宾 | 26.0 % | **flagged** | 1098x871 | 1164x904 |
| page_黑名单 | 4.4 % | close | 1350x840 | 1350x840 |
| header_检查 | 4.0 % | close | 1350x840 | 1350x840 |
| page_嘉宾 | 4.0 % | close | 1350x840 | 1350x840 |
| page_记录 | 2.9 % | close | 1350x840 | 1350x840 |
| page_设置_关于 | 2.8 % | close | 1350x840 | 1350x840 |
| page_设置_常规 | 2.7 % | close | 1350x840 | 1350x840 |
| page_设置_帮助 | 2.0 % | close | 1350x840 | 1350x840 |

Not taken in Rust (21): dlg_场景管理_同一个键, dlg_场景管理_自定义声音, header_检查_直播模式, header_发现新版本, header_有更新, page_设置_有更新, dlg_添加黑名单, dlg_清空黑名单, dlg_编辑组合, dlg_我的场景, dlg_选择片段, menu_更多, toast, dlg_环境测试, card_黑名单, card_嘉宾, card_嘉宾徽章, game_黑名单和嘉宾, game_我的场景, notice_0, notice_1
Rust only (0): none
Rust screens that could not be opened: dlg_添加黑名单: its button is not there
From 9f06d0f65198db305782ed6b52087788bcfdb6e3 (claude/project-thread-ljju2k), run 47323031421.
