# Asks, 2026-12-29 to 2026-12-30 (cleaning up 2.0 and finding its bugs)

The user's words, shortened; a status each. Done means proven, with the evidence named. Older asks:
`docs/dev/handoff-2026-11-25/ASKS.md`.

| # | Ask (the user's words) | Status |
|---|---|---|
| B1 | "where are we at this project? ... Give me a brief report." | Done, in chat |
| B2 | "Take a look at the ZPS repo. It has a Rust gate in the latest branch ... does our code here actually pass the Rust gate" | Done, in chat |
| B3 | "is good enough Rust, right? It's a full Rust, right? ... Python bad habit in our code?" | Done, in chat |
| B4 | "Clean up first" | Done: 1e34df8; 818 Windows tests passed, checked on Chinese Windows 10 22H2 (run 52653071333) |
| B5 | "call some Opus ... medium helpers ... parallel working to work faster rather than doing everything by yourself" | Standing: Opus helpers at medium effort, several at once. This is newer than the "high" in CLAUDE.md |
| B6 | "Are you working by yourself? I still don't see you using any subagent" | Answered |
| B7 | "Don't release anything until I say so. Did you release anything?" | Standing. Nothing is released |
| B8 | "two extra features that I add, also test them, make sure they are correct, and add them in. ... the redesign needs to be in there as well." | In the code: 批量导入 c58d659 + db7b2d3, 数学公式 188289d, 竖琴清风 bd4f491, the marks' light 41a1a4a. Open: the full run on the merged code, the two posters, a try on a real PC |
| B9 | "do we have a full test? ... look for bugs ... Spin up more agents ... possibility breaks, text unbalanced or bad text ... Bad unhuman language looks like AI translation ... All of those" | Found and written down (`refs/bugs_*.md`). Fixes: see the packages in HANDOFF.md |
| B10 | "Comment wherever you have an right hand of notes." (read as: commit whatever you have, and write handoff notes), then "#ho" | Done: this folder |
