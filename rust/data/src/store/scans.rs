//! 记录: the lobbies checked, newest first, and how a lobby read twice is folded into one.

use super::saved::Fields;
use super::text::{clean_stored_name, fold, same_person, MAX_NAME};
use chrono::{DateTime, Datelike, FixedOffset, NaiveDateTime, Timelike};
use common::text::head;
use serde::Serialize;

pub const MAX_SCANS: usize = 40;
const SAME_MATCH_COUNT: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seat {
    pub seat: i64,
    pub name: String,
    pub unclear: bool,
}

/// One check: when, how many seconds it took, and the seats read.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scan {
    pub at: String,
    pub elapsed: Option<f64>,
    pub names: Vec<Seat>,
}

/// What became of a check in 记录.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    Added,
    /// The same lobby as an earlier one, which it takes the place of.
    Refreshed,
    /// Within a minute of the last check: the seats that one could not read are filled in.
    Filled,
    /// Within a minute of the last check, with nothing to add to it.
    Skipped,
    /// In the list, but the file could not be written.
    Unsaved,
}

impl std::fmt::Display for Recorded {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Recorded::Added => "added",
            Recorded::Refreshed => "refreshed",
            Recorded::Filled => "filled",
            Recorded::Skipped => "skipped",
            Recorded::Unsaved => "unsaved",
        })
    }
}

impl Seat {
    fn read(saved: &Fields) -> Seat {
        let name = saved.text("name").unwrap_or_default();
        Seat {
            seat: saved.get("seat").unwrap_or_default(),
            name: head(&name, MAX_NAME).into(),
            unclear: saved.get("unclear").unwrap_or_default(),
        }
    }

    fn clear(&self) -> bool {
        !self.unclear && !self.name.trim().is_empty()
    }
}

/// The records of history.json.
pub fn read(saved: &Fields) -> serde_json::Result<Vec<Scan>> {
    let scan = |row: Fields| {
        let names = row.rows("names")?.iter().map(Seat::read).collect();
        Ok(Scan { at: row.text("at").unwrap_or_default(), elapsed: row.get("elapsed"), names })
    };
    saved.main_rows("scans")?.into_iter().map(scan).collect()
}

fn readable(names: &[Seat]) -> Vec<String> {
    names.iter().filter(|s| !s.unclear).map(|s| fold(&clean_stored_name(&s.name))).filter(|n| !n.is_empty()).collect()
}

fn shared(left: &[String], right: &[String]) -> usize {
    let mut pool = right.to_vec();
    let mut count = 0;
    for name in left {
        let at = pool.iter().position(|o| o == name).or_else(|| pool.iter().position(|o| same_person(name, o)));
        if let Some(at) = at {
            pool.remove(at);
            count += 1;
        }
    }
    count
}

/// The same lobby at another time, even with a few seats read differently.
pub fn same_recording(left: &[Seat], right: &[Seat]) -> bool {
    let (mut seen, mut other) = (readable(left), readable(right));
    if seen.is_empty() || other.is_empty() {
        return false;
    }
    if shared(&seen, &other) >= SAME_MATCH_COUNT {
        return true;
    }
    seen.sort();
    other.sort();
    seen == other
}

/// A lobby saved twice is kept once, the newer.
pub fn collapse(scans: Vec<Scan>) -> Vec<Scan> {
    let mut kept: Vec<Scan> = Vec::new();
    for scan in scans {
        if !kept.iter().any(|k| same_recording(&scan.names, &k.names)) {
            kept.push(scan);
        }
    }
    kept
}

/// Blank seats filled from a later read of the same lobby; None when nothing changes.
pub fn fill_unclear(existing: &[Seat], incoming: &[Seat]) -> Option<Vec<Seat>> {
    if existing.iter().all(Seat::clear) {
        return None;
    }
    let by_seat = |list: &[Seat]| {
        let mut map: Vec<(i64, Seat)> = Vec::new();
        for s in list {
            match map.iter_mut().find(|(k, _)| *k == s.seat) {
                Some(slot) => slot.1 = s.clone(),
                None => map.push((s.seat, s.clone())),
            }
        }
        map
    };
    let (old, new) = (by_seat(existing), by_seat(incoming));
    let find = |map: &[(i64, Seat)], k: i64| map.iter().find(|(s, _)| *s == k).map(|(_, v)| v.clone());
    for (seat, prev) in &old {
        let Some(next) = find(&new, *seat) else { continue };
        if !prev.clear() || !next.clear() {
            continue;
        }
        let (l, r) = (fold(&clean_stored_name(&prev.name)), fold(&clean_stored_name(&next.name)));
        if !l.is_empty() && !r.is_empty() && !same_person(&l, &r) {
            return None;
        }
    }
    let mut seats: Vec<i64> = old.iter().chain(new.iter()).map(|(k, _)| *k).collect();
    seats.sort_unstable();
    seats.dedup();
    let mut merged = Vec::new();
    let mut changed = false;
    for seat in seats {
        let (prev, next) = (find(&old, seat), find(&new, seat));
        match (prev, next) {
            (Some(p), _) if p.clear() => merged.push(p),
            (_, Some(n)) if n.clear() => {
                merged.push(n);
                changed = true;
            }
            (Some(p), _) => merged.push(p),
            (None, Some(n)) => merged.push(n),
            (None, None) => {}
        }
    }
    changed.then_some(merged)
}

/// A saved time: as the app writes it, or with a space, without seconds, a zone or a time of day (then in `zone`).
pub fn parse_at(stamp: &str, zone: FixedOffset) -> Option<DateTime<FixedOffset>> {
    if let Ok(t) = DateTime::parse_from_rfc3339(stamp) {
        return Some(t);
    }
    for form in ["%Y-%m-%dT%H:%M:%S%.f%:z", "%Y-%m-%d %H:%M:%S%.f%:z", "%Y-%m-%dT%H:%M%:z"] {
        if let Ok(t) = DateTime::parse_from_str(stamp, form) {
            return Some(t);
        }
    }
    for form in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(stamp, form) {
            return t.and_local_timezone(zone).single();
        }
    }
    chrono::NaiveDate::parse_from_str(stamp, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0)?.and_local_timezone(zone).single()
}

/// Whether a saved time is in the minute it is now.
pub fn same_clock_minute(stamp: &str, now: DateTime<FixedOffset>) -> bool {
    let Some(then) = parse_at(stamp, *now.offset()) else { return false };
    let then = then.with_timezone(now.offset());
    (then.year(), then.month(), then.day(), then.hour(), then.minute()) == (now.year(), now.month(), now.day(), now.hour(), now.minute())
}

/// A check just made, into the list.
pub fn add(scans: &mut Vec<Scan>, names: &[Seat], elapsed: Option<f64>, now: DateTime<FixedOffset>) -> Recorded {
    let record = Scan { at: now.format("%Y-%m-%dT%H:%M:%S%:z").to_string(), elapsed: elapsed.map(hundredths), names: names.to_vec() };
    if let Some(last) = scans.first_mut().filter(|last| same_clock_minute(&last.at, now)) {
        let Some(merged) = fill_unclear(&last.names, &record.names) else { return Recorded::Skipped };
        last.names = merged;
        return Recorded::Filled;
    }
    if !readable(&record.names).is_empty() {
        if let Some(at) = scans.iter().position(|scan| same_recording(&record.names, &scan.names)) {
            scans.remove(at);
            scans.insert(0, record);
            *scans = collapse(std::mem::take(scans));
            return Recorded::Refreshed;
        }
    }
    scans.insert(0, record);
    scans.truncate(MAX_SCANS);
    Recorded::Added
}

/// Seconds to two decimals, from the number's exact digits: 1.005 is a little under, so 1.0.
fn hundredths(seconds: f64) -> f64 {
    format!("{seconds:.2}").parse().unwrap_or(seconds)
}
