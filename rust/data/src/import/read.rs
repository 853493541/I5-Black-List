//! Reading a paste: every person in it, and what importing each one does.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Bound;

use super::csv;
use super::model::Entry;
use super::paste::{
    is_heading, list_mark, pieces, sections, split_names, width_halves, JOINED_NAMES, KEEP_SPACE, NAME_MAX, NAME_NOTE,
    OPEN, OTHER, REASON_LABEL, REASON_WORDS, TITLE,
};
use super::tags::{is_shared, merge_reason, order_tags, parse_shared, tags_and_reason, MAX_NAME, MAX_NOTE};
use super::text::{clean_stored_name, fold, head, is_digits, splitlines};

/// A name this long or longer that starts another is the same person, cut short by the game.
const SAME_PREFIX: usize = 4;

/// What importing a row does to the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    New,
    Merge,
    Same,
    Odd,
    /// On the other list (黑名单 when importing into 嘉宾, and the other way round).
    Elsewhere,
}

impl Status {
    /// Its name in words.
    pub fn key(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::Merge => "merge",
            Status::Same => "same",
            Status::Odd => "odd",
            Status::Elsewhere => "elsewhere",
        }
    }
}

/// One person from a paste, and what importing them would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub name: String,
    pub tags: Vec<String>,
    pub reason: String,
    pub status: Status,
    /// The entry a Merge or Same row matches; -1 for none.
    pub target: i64,
    pub checked: bool,
}

/// One person: name, 标签, 原因.
pub type Person = (String, Vec<String>, String);

fn clean(name: &str) -> String {
    head(&clean_stored_name(&name.replace(KEEP_SPACE, " ")), MAX_NAME).to_string()
}

fn contains_tag(word: &str, catalog: &[String]) -> bool {
    catalog.iter().any(|tag| word.contains(tag.as_str()))
}

/// A line without brackets: names, or one name with 标签 and 原因 after it.
fn read_plain(text: &str, catalog: &[String], pairs: bool) -> Vec<Person> {
    let spaced: Vec<&str> = text.split_whitespace().collect();
    if spaced.len() == 2 && !clean(spaced[0]).is_empty() && !contains_tag(spaced[1], catalog) && (pairs || REASON_WORDS.is_match(spaced[1])) {
        return vec![(clean(spaced[0]), Vec::new(), head(spaced[1], MAX_NOTE).to_string())];
    }
    if let Some(joined) = JOINED_NAMES.captures(text.trim()) {
        let (tags, reason) = tags_and_reason(&joined[2], catalog);
        return split_names(&joined[1])
            .iter()
            .map(|name| clean(name))
            .filter(|name| !name.is_empty())
            .map(|name| (name, tags.clone(), reason.clone()))
            .collect();
    }
    if let Some(matched) = NAME_NOTE.captures(text) {
        let name = clean(&matched[1]);
        if !name.is_empty() {
            let (tags, reason) = tags_and_reason(&matched[2], catalog);
            return vec![(name, tags, reason)];
        }
    }
    let mut names: Vec<String> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for word in split_names(text.trim_matches('）')) {
        let detail = !tags.is_empty() || !notes.is_empty();
        if catalog.contains(&word) {
            if !tags.contains(&word) {
                tags.push(word);
            }
        } else if !names.is_empty()
            && (detail || word.contains([':', '：']) || contains_tag(&word, catalog) || width_halves(&clean(&word)) > 2 * NAME_MAX)
        {
            let note = OTHER.replace(&word, "").trim_matches([':', '：', ' ']).to_string();
            if !note.is_empty() {
                notes.push(note);
            }
        } else {
            names.push(word);
        }
    }
    let reason = notes.join("，");
    let (found, _kept) = tags_and_reason(&reason, catalog);
    let mut all = tags;
    for tag in found {
        if !all.contains(&tag) {
            all.push(tag);
        }
    }
    let picked = order_tags(&all, catalog);
    names
        .iter()
        .map(|name| clean(name))
        .filter(|name| !name.is_empty())
        .map(|name| (name, picked.clone(), head(&reason, MAX_NOTE).to_string()))
        .collect()
}

/// Whether this paste is 名字 原因, line by line: most of its two-word lines carry a 标签.
fn mostly_pairs(lines: &[&str], catalog: &[String]) -> bool {
    let words = lines.iter().filter(|line| !line.contains(OPEN)).map(|line| line.split_whitespace().collect());
    let two: Vec<Vec<&str>> = words.filter(|words: &Vec<&str>| words.len() == 2).collect();
    let tagged = two.iter().filter(|words| contains_tag(words[1], catalog)).count();
    two.len() >= 2 && tagged * 2 >= two.len()
}

/// Whether this is 导出数据's file pasted in: it holds both lists, and is not read here.
pub fn is_export(text: &str) -> bool {
    text.contains(crate::export::FORMAT)
}

/// The players of a .csv table, its heading row first: the 名字 column, and the others as 标签 and 原因.
fn read_table(rows: &[Vec<String>], catalog: &[String]) -> Vec<Person> {
    let headings: Vec<String> = rows[0].iter().map(|cell| cell.to_lowercase()).collect();
    let about_name = |heading: &String| !["原因", "理由", "备注", "说明", "标签", "时间", "序号", "编号"].contains(&heading.as_str());
    let name_at = headings.iter().position(about_name).unwrap_or(0);
    let is_number = |at: usize| headings.get(at).is_some_and(|heading| heading == "序号" || heading == "编号");
    let mut people = Vec::new();
    for row in &rows[1..] {
        if row.iter().all(|cell| is_heading(cell)) {
            continue;
        }
        // A row typed with the other kind of comma.
        let retyped: Vec<String>;
        let row = if row.len() == 1 {
            retyped = row[0].splitn(headings.len(), [',', '，']).map(|cell| cell.trim().to_string()).collect();
            &retyped
        } else {
            row
        };
        let about: Vec<&str> = (row.iter().enumerate())
            .filter(|&(at, cell)| at != name_at && !is_number(at) && !cell.is_empty())
            .map(|(_, cell)| cell.as_str())
            .collect();
        let (tags, reason) = tags_and_reason(&about.join("，"), catalog);
        for name in split_names(row.get(name_at).map_or("", |cell| list_mark(cell))) {
            let name = clean(&name);
            if !name.is_empty() {
                people.push((name, tags.clone(), reason.clone()));
            }
        }
    }
    people
}

/// (name, 标签, 原因, from a chat header line) for every person, in the paste's order.
fn read(text: &str, catalog: &[String]) -> Vec<(String, Vec<String>, String, bool)> {
    if is_export(text) {
        return Vec::new();
    }
    let listed = if is_shared(text) { Some(parse_shared(text)) } else { csv::rows(text).map(|rows| read_table(&rows, catalog)) };
    if let Some(listed) = listed {
        return listed.into_iter().map(|(name, tags, reason)| (name, tags, reason, false)).collect();
    }
    let mut people = Vec::new();
    let blocks = sections(text, catalog);
    let all_lines: Vec<&str> = blocks.iter().flat_map(|(block, _)| splitlines(block)).collect();
    let pairs = mostly_pairs(&all_lines, catalog);
    for (block, heading) in &blocks {
        let mut found: Vec<(String, Vec<String>, String, bool)> = Vec::new();
        for (names, note, header) in pieces(block) {
            let Some(note) = note else {
                found.extend(read_plain(&names, catalog, pairs).into_iter().map(|(n, t, r)| (n, t, r, header)));
                continue;
            };
            let unlabelled = REASON_LABEL.replace(&note, "");
            let (tags, reason) = tags_and_reason(unlabelled.trim_matches([' ', ':', '：', '，', ',']), catalog);
            for name in split_names(names.trim_matches([' ', ':', '：', '-', '—', '－', '~', '～', '\t', '）'])) {
                let name = clean(&name);
                if !name.is_empty() {
                    found.push((name, tags.clone(), reason.clone(), header));
                }
            }
        }
        for (name, tags, reason, header) in found {
            let merged = if heading.is_empty() {
                tags
            } else {
                let mut all = heading.clone();
                all.extend(tags.into_iter().filter(|t| !heading.contains(t)));
                order_tags(&all, catalog)
            };
            people.push((name, merged, reason, header));
        }
    }
    people
}

/// Every person in a paste, as (name, 标签, 原因), in the paste's order.
pub fn read_paste(text: &str, catalog: &[String]) -> Vec<Person> {
    read(text, catalog).into_iter().map(|(name, tags, reason, _)| (name, tags, reason)).collect()
}

/// The entry this name is: the same comparison form, else one of 4 or more that starts the other (the game cut it); the
/// first on the list when several are. `keys` are the entries' comparison forms in order, each with its place on the
/// list, worked out once for the whole paste: a search of a list of thousands for every row took seconds.
fn find(key: &str, keys: &BTreeMap<String, usize>) -> i64 {
    if let Some(&index) = keys.get(key) {
        return index as i64;
    }
    let cuts = key.char_indices().skip(SAME_PREFIX).filter_map(|(end, _)| keys.get(&key[..end]));
    let fuller = keys.range::<str, _>((Bound::Included(key), Bound::Unbounded)).take_while(|(other, _)| other.starts_with(key)).map(|(_, index)| index);
    let long_enough = key.chars().count() >= SAME_PREFIX;
    cuts.chain(fuller.filter(|_| long_enough)).min().map_or(-1, |&index| index as i64)
}

fn adds_to(row: &ImportRow, entry: &Entry) -> bool {
    let longer = fold(&row.name).chars().count() > fold(&entry.name).chars().count();
    row.tags.iter().any(|tag| !entry.tags.contains(tag)) || merge_reason(&entry.reason, &row.reason) != entry.reason || longer
}

fn looks_odd(name: &str) -> bool {
    width_halves(name) > 2 * NAME_MAX || is_digits(name) || TITLE.is_match(name)
}

/// What 导入 would do with this paste: one row per person, checked if it changes the list.
///
/// A name on the other list (elsewhere) is shown but unchecked: a player is on one list.
pub fn plan_import(text: &str, entries: &[Entry], catalog: &[String], elsewhere: &[Entry]) -> Vec<ImportRow> {
    let mut rows: Vec<ImportRow> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut headers: HashSet<String> = HashSet::new();
    for (name, tags, reason, header) in read(text, catalog) {
        let key = fold(&name);
        if key.is_empty() {
            continue;
        }
        if let Some(&twin) = by_key.get(&key) {
            // The same person twice in one paste: one row with both 原因.
            let twin = &mut rows[twin];
            let mut all = twin.tags.clone();
            all.extend(tags.into_iter().filter(|t| !twin.tags.contains(t)));
            twin.tags = order_tags(&all, catalog);
            twin.reason = merge_reason(&twin.reason, &reason);
            continue;
        }
        let reason = head(&reason, MAX_NOTE).to_string();
        by_key.insert(key.clone(), rows.len());
        rows.push(ImportRow { name, tags, reason, status: Status::New, target: -1, checked: true });
        if header {
            headers.insert(key);
        }
    }
    let mut keys: BTreeMap<String, usize> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        keys.entry(fold(&entry.name)).or_insert(index);
    }
    let others: HashSet<String> = elsewhere.iter().map(|other| fold(&other.name)).collect();
    for row in &mut rows {
        let key = fold(&row.name);
        if looks_odd(&row.name) || headers.contains(&key) {
            (row.status, row.checked) = (Status::Odd, false);
            continue;
        }
        if others.contains(&key) {
            (row.status, row.checked) = (Status::Elsewhere, false);
            continue;
        }
        row.target = find(&key, &keys);
        if row.target >= 0 {
            let changes = adds_to(row, &entries[row.target as usize]);
            (row.status, row.checked) = if changes { (Status::Merge, true) } else { (Status::Same, false) };
        }
    }
    rows
}
