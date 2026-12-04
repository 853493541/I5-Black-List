# Asks, 2026-11-18 to 2026-11-25 (the Rust rewrite)

The user's words, shortened; a status each. Done means proven, with the evidence named.

| # | Ask (the user's words) | Status |
|---|---|---|
| A1 | "this app is built on python ... the app should be much smaller ... OCR is how much of it?" Keep a precise Chinese OCR. | Done: Paddle ~370 MB of ~770 MB; same models on ONNX Runtime, 924/924 names identical (claude/ocr-engine-test) |
| A2 | "you will try the ONNX ... the engine test" | Done: ORT and OpenVINO both identical; ORT chosen (50 MB vs 370 MB) |
| A3 | "take a look at Bilibili ... gather a lot of those screenshots ... as a test base" | Done: 85 frames, data/lobby-corpus 5bede0c |
| A4 | "one big release, the full Rust rewrite"; "don't split into waves ... up to 30 agents ... go do it all now" | Done (feature/rust); about 95 % of features, see A15-A16 |
| A5 | "don't release it ... download it as another application ... I don't want to publish it" | Done: previews are Actions artifacts only, own data folder, updater off; nothing on main/1.x |
| A6 | "do more with no risk at all ... test half precision ... maybe two models is enough" | Done: Vorbis + exe trims kept; FP16 dropped (names change); two models dropped (+42-65 % CPU) |
| A7 | "the November version 1 ... you are working on November version 2" | Done: v1, v2, then v3.x |
| A8 | "call it v3.1, 3.2 ... I don't want v3 for different versions" | Done: every build numbered; current v3.3 |
| A9 | "I click on the shortcut key, nothing happens ... the buttons are not even clickable" | Fixed in v3.2/v3.3, real-input CI green; waiting on the user's try |
| A10 | "export ... opens my document folder ... nor I see a new document" | Fixed (Desktop file, Explorer select, message), CI green |
| A11 | "no record at all ... I press it, nothing happens" | Fixed (model lookup next to the exe; failures shown in the pill), CI from a Chinese-named folder reads 12 seats |
| A12 | "the scan works, but the scene doesn't play ... play preview scene ... not working" | Fixed (display adapter, glance no longer stops a scene, previews wired), scene CI green; hybrid GPU needs the user's PC |
| A13 | v3.2: "1 marks fail to disappear, 2 no scene, 3 nothing gets clicked, 4 a box around every window, 5 the terminal window ... fix that" | Fixed in v3.3 (second copy, scene, restore, frameless, GUI subsystem); waiting on the user's try |
| A14 | "I don't want you to use my actual PC ... use GitHub Windows machine ... screenshots ... measure the speed" | Done: preview-check on windows-2022/2025 |
| A15 | The dialogs look different from v1.0.1 | Open: session_011xQ3VHQXgGaWBh5sdRJh6G waits for the user's "go" |
| A16 | Everything v1.0.1 does must work (撤销 after a 嘉宾 delete, 场景管理 配乐, the 添加组合 tip, 21 unchecked screens) | Open |
| A17 | "commit the current version and mention it is a pause, and handoff notes completely to help catch up" | Done: this file, 2026-11-25 |
