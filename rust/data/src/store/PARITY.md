# The store and v1.0.1's files: what is proven and what is not

2.0 opens v1.0.1's own data folder, and a player may go back, so both must read each other's files.

Proven by tests (rust/data/tests/store_*.rs) on golden data that v1.0.1's own code wrote (tools/rust_golden_store.py):
- The same steps from the same files with a frozen clock leave the same bytes, from an old (v0.9.13 to v0.9.15) data
  folder and from none: the four JSON files and the dated backups.
- Every file v1.0.1 wrote opens to the same values and saves back to the same bytes.
- Backups: one a day, the first change's, seven kept; a backup opens as the list it was.
- A broken file is set aside under the same name, with the same warning.

A file edited by hand (no version writes these; store_odd_values.rs) is read more kindly than v1.0.1 did:
- A field of the wrong kind counts as missing and gets its default. v1.0.1 set the whole file aside for some of them (a
  seat number or a tag list that is none) and kept others as odd text (a null name as "None").
- A number where a name, a tag or a reason belongs is still read as text; text where a number or a switch belongs is not.
- A list that is no list, or has something else than rows in it, still sets the file aside, whole.
- `NaN`, `Infinity` and numbers past 1e308 or 2^64 are no JSON here: the file is set aside.

Smaller differences:
- A song's start or length under 0.0001 s is spelled another way (v1.0.1 writes `1e-05`); both apps read both.
- Reasons and shared text split into lines at `\n` only, not at `\x0b`, `\x1c` or U+2028.
- The Unicode tables may be newer than v1.0.1's (15.1) for a few new characters.
- Songs found in custom_sounds join 场景管理 by name; v1.0.1 took them as the folder listed them (NTFS: by name too).
