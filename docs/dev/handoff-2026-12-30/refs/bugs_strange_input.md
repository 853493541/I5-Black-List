# Strange-input test, 2.0 (Rust)

Commit db7b2d3. HEAD moved to bd4f491 during the run; `data`, `lobby`, `sound`, `common`, `pipeline` did not change between the two.
Tool: `audit/fuzz` (`target/release/fuzz <paste|forms|export|cases|big|store|names|files|settings|sounds|cuts> <seconds>`), fixed seeds. Linux, opt-level 2, not the shipped Windows exe. Paths below are under `rust/`.
"Reproduced" = I ran the real function and saw it. "Read" = taken from the code only.

## Findings, most severe first

1. **An 8-bit WAV written to a pipe closes the app at once.** Reproduced.
   - Input: `ffmpeg -i organ.mp3 -ac 1 -c:a pcm_u8 -f wav pipe:1 > x.wav` (length field 0xFFFFFFFF). Also 16-bit stereo with length 0xFFFFFFFC.
   - What happens: asks for 17 GB (8.6 GB for the 16-bit one): "memory allocation of 17179869180 bytes failed", abort, exit 134. It is no panic, so nothing can catch it. The 16-bit file aborted only under a 6 GB limit; without one it read fine here. ffmpeg's plain 16-bit piped WAV is fine.
   - Player: 场景管理 > 上传. On Windows it depends on free memory (not run there).
   - Cause: `sound/src/wav.rs:43`, `Vec::with_capacity(take)` trusts the header. Fix: cap it by the file's size.
2. **A webm / mkv cut short panics the decoder.** Reproduced.
   - Input: c.webm (12,525 bytes) cut at 1,566 lengths: 1,092 panic. A half-finished download is such a file. Cut mp3, m4a, mov, flac, wav: 0 panics.
   - symphonia-format-mkv 0.5.5 `ebml.rs:343` ("EBML header must be read") and `:317`. Same kind: a WAV with 0 Hz, symphonia-core `units.rs:150`.
   - Expected: 这个视频里没有能放的声音. Read, not run: `upload_from` runs in the window's 50 ms timer (`app/src/ui_app_scene_music.rs:549`) with no catch, and winit resumes the panic out of the event loop, so the app would close.
   - Fix: catch_unwind round the body of `read_any` (`sound/src/decode.rs:20`), None on a panic.
3. **A stranger is marked as a bad person when the first four characters are the same.** Reproduced for the match; deliberate since v1.0.1 (its docstring says so).
   - Input: seat 心动小鹿甲 (read whole), listed 心动小鹿乙丙: Prefix match. Also 测试玩家1 / 测试玩家02, Lucky7 / Luckystar.
   - 20,000 strangers against 3,000 names: 4,051 flagged, 2,979 where neither name starts the other. My names share starts on purpose; outside those families only 1 was flagged, so the real rate is unknown.
   - Read: a 嘉宾 listed under exactly that name is still marked 黑名单, because the 黑名单 is matched first (`pipeline/src/check.rs:311`, `:336`).
   - Cause: `lobby/src/matching.rs:128-131`: different lengths count as "cut". Fix: when the seat was not cut, need one name to start the other; and let an exact 嘉宾 win over a prefix hit. Changes golden behaviour: the master decides.
4. **分享's own text pasted back changes the list, and doubles the 原因 each time.** Reproduced.
   - Input: 原因 "a,b": after one paste "a,b；a，b"; it grows to the 200-character limit within five. Same for "1,000 局", two spaces in a row, a line break.
   - Cause: `data/src/import/tags.rs:55-63` splits at "," and joins with "，" (same in `data/src/store/share.rs`); `share_text` flattens spaces; `merge_reason` then sees two texts. A friend gets "1，000 局" too.
   - Fix: keep the text after 原因： as written, and compare 原因 without spaces and with commas made alike.
5. **Two ticked people become one on import.** Reproduced (19 times in 61,507 store steps).
   - Input: list has 心动小鹿; paste 心动小鹿小王 and 心动小鹿大王. Both target that entry: it is renamed 心动小鹿小王, and 心动小鹿大王 is on no entry; its 原因 goes under the other name.
   - Cause: `data/src/import/read.rs:177` gives both the same target; `data/src/store/ops.rs:171-186` merges the second without checking. Fix: in import_rows, add the row as new when its name and the entry's (as now renamed) do not start each other.
6. **CSV pastes make people out of headers and reasons, ticked.** Reproduced.
   - Input: "名字,原因 / 示例坏人,开局就走": ticked rows 名字, 原因, 示例坏人, 开局就走. Quoted cells the same. Tab-separated is right.
   - Cause: `table_row`, `data/src/import/paste.rs:101`, knows only tabs and |. Fix: when the first line is all HEADER_CELLS split by commas, read the lines as rows.
7. **Brackets inside brackets make a person.** Reproduced.
   - Input: 示例坏人（开局（两次）就走）: 原因 "开局（两次" plus a ticked person 就走.
   - Cause: `data/src/import/paste.rs:222` takes the first ）. Fix: count the depth.
8. **导出数据's file pasted into 批量导入 gives rubbish, ticked.** Reproduced.
   - Input: the JSON of 3 names and 3 guests: 16 rows, 14 ticked, named format, version, name, tags... No name is read. `FullExport::parse` is called only by tests, so I found no way to read an export back in.
   - Fix: say it is an export (or read it) when the text parses as one.
9. **A long WAV freezes the window and fills memory.** Reproduced in the decoder.
   - Input: 2 h stereo 48 kHz (1.38 GB): 17.5 s and 3.2 GB, to keep 10 minutes. A 10-minute one: 2.6 s, 787 MB. Runs on the window's thread.
   - Cause: `sound/src/import.rs:88` passes None as max_frames. Fix: stop reading at MAX_DECODE_S.
10. **Very big pastes freeze the window.** Reproduced; unlikely in use.
   - 50,000 names: read 1.6 s against 10,000 listed, import 6-7 s (`data/src/store/ops.rs:188`, a list searched per row; use a set).
   - One line of 350,000 of the same character: 23.5 s; 100,000: 1.7 s; mixed characters 0.013 s. `common/src/text.rs:67` counts the run before asking whether it is a dot. A 100,000-character player_name in settings.json costs about 1.6 s at open, the same way.
11. **A list file whose top key is misspelt opens empty with no word.** Reproduced; only by hand editing or a damaged byte.
   - Input: one bit flipped in "entries" or "likes". 45 of 5,708 damaged files lost rows silently (some only one row).
   - Cause: `data/src/store/saved.rs:39` reads a missing list as none. Fix: treat a non-empty file without its key as broken.

Small: "示例坏人 开局就走" with @ in front, or in a chat copy, gives 开局就走 as a person; "[12:30] 名字：原因" lines come unticked; an all-digit name (or 以下名单) in a shared list comes unticked.

## Covered

| Area | Inputs | Failed |
|---|---|---|
| Random pastes | 981,949 | 0 panics; 35 small oddities (22 odd 标签, 13 rare-script names) |
| 36 usual paste shapes | 791,676 pastes | 7 shapes always wrong, 2 of them contrived |
| 分享 pasted back | 10,852 lists | 9,975 changes, from 原因 picked to be nasty |
| Big pastes | 16 | 4 took over 1 s to read, 4 over 1 s to import (4-7 s); 1 took 15 s in the 标签 suggestions (synthetic; ordinary 原因 0.13 s for 2,000 rows) |
| Store steps, reloaded after each | 61,507 (3,115 sequences) | 19, all finding 5; memory and disk always equal |
| Damaged files | 5,708 | 45 silent losses, 0 panics; every file set aside was kept whole |
| Name matching | 20,000 strangers, 14,594 own names and cuts, 200,000 odd pairs | 2,979 wrong marks; 547 cuts gave another entry (Lucky... finds listed Lucky, not Lucky107); 0 panics, always symmetric |
| Settings | 4,839 | 0 |
| Sounds | 12,043, and 10,434 cut files | 664 panics (663 webm, 1 WAV at 0 Hz); 1,092 panics, all webm |

Speed of matching 12 seats: 36 ms at 3,000 names, 118 ms at 10,000.

## Not reached

- `pipeline` was not built or run (it needs opencv and onnxruntime); its part of finding 3 is read from the code.
- Nothing ran on Windows or through the window: what the player sees after findings 1 and 2 is inferred.
- Matching was tried with names, not with real misreads of the picture reader.
- wma and amr have no decoder and are refused. No real QQ / WeChat / Excel copies, only imitations.
- Whether v1.0.1 does the same was checked for finding 3 only (its docstring); finding 5's code looks the same there.
