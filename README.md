### Screens: Rust beside v1.0.1 (150 %, light, ui_shots.py's made-up data)

17 compared, 10 flagged (over 10 % of pixels differ; text alone makes a few %). Pictures: the input-report artifact, screens/pairs.

| screen | differs | | v1.0.1 size | Rust size |
|---|---|---|---|---|
| dlg_使用声明 | 62.6 % | **flagged** | 780x380 | 1260x560 |
| dlg_编辑黑名单 | 56.5 % | **flagged** | 660x578 | 1244x742 |
| dlg_批量导入 | 56.5 % | **flagged** | 1020x404 | 1244x742 |
| dlg_添加黑名单 | 55.7 % | **flagged** | 660x578 | 1244x742 |
| dlg_显示说明 | 45.3 % | **flagged** | 1076x640 | 1260x688 |
| dlg_直播模式说明 | 37.6 % | **flagged** | 1076x670 | 1260x703 |
| dlg_添加组合 | 30.9 % | **flagged** | 1062x871 | 1350x872 |
| dlg_场景管理 | 29.3 % | **flagged** | 1098x870 | 1350x879 |
| dlg_编辑嘉宾 | 28.9 % | **flagged** | 1098x871 | 1350x872 |
| dlg_添加嘉宾 | 28.9 % | **flagged** | 1098x871 | 1350x872 |
| page_黑名单 | 3.3 % | close | 1350x840 | 1350x840 |
| header_检查 | 2.7 % | close | 1350x840 | 1350x840 |
| page_嘉宾 | 2.6 % | close | 1350x840 | 1350x840 |
| page_记录 | 1.6 % | close | 1350x840 | 1350x840 |
| page_设置_关于 | 1.5 % | close | 1350x840 | 1350x840 |
| page_设置_常规 | 1.4 % | close | 1350x840 | 1350x840 |
| page_设置_帮助 | 1.0 % | close | 1350x840 | 1350x840 |

Not taken in Rust (20): dlg_场景管理_同一个键, dlg_场景管理_自定义声音, header_检查_直播模式, header_发现新版本, header_有更新, page_设置_有更新, dlg_清空黑名单, dlg_编辑组合, dlg_我的场景, dlg_选择片段, menu_更多, toast, dlg_环境测试, card_黑名单, card_嘉宾, card_嘉宾徽章, game_黑名单和嘉宾, game_我的场景, notice_0, notice_1
Rust only (0): none
From d8e7b4c9490d509710dde90b47ee8326ab280014 (claude/i5-add-guest-dialog-fix-47tn9j), run 48383243353.
