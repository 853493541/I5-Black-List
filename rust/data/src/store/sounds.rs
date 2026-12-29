//! 嘉宾 scenes, as likes.json keeps them, and 场景管理's sounds, as settings.json keeps them, with every older form that is
//! still read.

use super::saved::Fields;
use super::text::{shown, MAX_NAME, SCENE_KEYS};
use common::text::head;
use indexmap::IndexMap;
use serde::ser::{Serialize, SerializeStruct, Serializer};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_SCENES: usize = 64;
const MAX_KEY: usize = 40;
pub const MAX_SONGS: usize = 3;

/// The 场景 a 嘉宾 or a 组合 is greeted with: the keys ticked and whether 随机. Neither is 不放.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scenes {
    pub keys: Vec<String>,
    pub random: bool,
}

impl Scenes {
    pub fn any() -> Self {
        Scenes { keys: Vec::new(), random: true }
    }

    pub fn off(&self) -> bool {
        !self.random && self.keys.is_empty()
    }

    /// Each key once (a replaced scene as its replacement), at most MAX_SCENES.
    pub fn of(keys: &[String], random: bool) -> Self {
        let mut kept: Vec<String> = Vec::new();
        for key in keys.iter().map(|key| scene_key(key)).filter(|key| !key.is_empty()) {
            if !kept.contains(&key) {
                kept.push(key);
            }
        }
        kept.truncate(MAX_SCENES);
        Scenes { keys: kept, random }
    }

    /// The scenes of a row in likes.json. v0.9.14 had no "random" but "no_scene", and no key ticked was 随机; before it
    /// there was one "theme", "" for 随机.
    pub fn read(saved: &Fields) -> Self {
        let keys = saved.texts("scenes");
        if let Some(random) = saved.get("random") {
            return Self::of(&keys.unwrap_or_default(), random);
        }
        let keys = match keys {
            Some(_) if saved.get("no_scene") == Some(true) => return Scenes::default(),
            Some(keys) => keys,
            None => saved.get("theme").into_iter().collect(),
        };
        let scenes = Self::of(&keys, false);
        if scenes.keys.is_empty() { Scenes::any() } else { scenes }
    }
}

/// "no_scene" is still written, so v0.9.14 reads the file back the same.
impl Serialize for Scenes {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let mut saved = out.serialize_struct("Scenes", 3)?;
        saved.serialize_field("scenes", &self.keys)?;
        saved.serialize_field("random", &self.random)?;
        saved.serialize_field("no_scene", &self.off())?;
        saved.end()
    }
}

fn scene_key(saved: &str) -> String {
    shown(head(saved.trim(), MAX_KEY))
}

/// One of a 场景's songs: its file in custom_sounds, the file it came from, the part kept (in seconds).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Song {
    pub file: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
}

impl Song {
    /// None unless its file is in the folder.
    fn read(saved: &Fields, folder: &Path) -> Option<Song> {
        let file: String = saved.get("file").filter(|file: &String| !file.contains(['/', '\\', ':']))?;
        if !folder.join(&file).is_file() {
            return None;
        }
        let name: String = saved.get("name").unwrap_or_default();
        let seconds = |key: &str| saved.get(key).filter(within_a_day);
        Some(Song { file, name: head(name.trim(), MAX_NAME * 4).into(), start: seconds("start"), length: seconds("length") })
    }
}

fn within_a_day(seconds: &f64) -> bool {
    (0.0..86400.0).contains(seconds)
}

/// A 场景's own 音量 and the player's songs for it, with the file of the one it plays (None for 默认, the scene's own).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSound {
    pub volume: i64,
    pub songs: Vec<Song>,
    pub chosen: Option<String>,
}

impl Default for SceneSound {
    fn default() -> Self {
        SceneSound { volume: 100, songs: Vec::new(), chosen: None }
    }
}

impl SceneSound {
    pub fn is_default(&self) -> bool {
        self.songs.is_empty() && self.volume == 100
    }

    pub fn has(&self, file: &str) -> bool {
        self.songs.iter().any(|song| song.file == file)
    }

    /// Up to v0.9.15 a 场景 had one song, its own "file", and played it.
    fn read(saved: &Fields, folder: &Path) -> SceneSound {
        let (rows, chosen) = match saved.get("songs") {
            Some(rows) => (rows, saved.get("chosen")),
            None => (vec![saved.clone()], saved.get("file")),
        };
        let mut sound = SceneSound { volume: saved.get("volume").map_or(100, scene_volume), ..Default::default() };
        for song in rows.iter().filter_map(|row| Song::read(row, folder)) {
            if !sound.has(&song.file) {
                sound.songs.push(song);
            }
        }
        sound.songs.truncate(MAX_SONGS);
        sound.chosen = chosen.filter(|file: &String| sound.has(file));
        sound
    }
}

/// The song it plays is written beside the list too, as v0.9.15 kept its one song.
impl Serialize for SceneSound {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Listed<'a> {
            #[serde(flatten)]
            playing: Option<&'a Song>,
            songs: &'a [Song],
            chosen: &'a str,
        }
        #[derive(serde::Serialize)]
        struct Saved<'a> {
            volume: i64,
            #[serde(flatten)]
            listed: Option<Listed<'a>>,
        }
        let chosen = self.chosen.as_deref().unwrap_or_default();
        let playing = self.songs.iter().find(|song| song.file == chosen);
        let listed = (!self.songs.is_empty()).then_some(Listed { playing, songs: &self.songs, chosen });
        Saved { volume: self.volume, listed }.serialize(out)
    }
}

/// 0 to 100 in steps of 5, as the slider sets it; anything else is 100.
pub fn volume(saved: i64) -> i64 {
    if (0..=100).contains(&saved) { (saved + 2) / 5 * 5 } else { 100 }
}

/// A 场景's 音量: 1 to 4 are kept, which only folding in v0.9.14's 声音 leaves.
pub fn scene_volume(saved: i64) -> i64 {
    if (1..5).contains(&saved) { saved } else { volume(saved) }
}

/// A 场景's 音量 with v0.9.14's 声音 taken in: never louder, and never 0 from two above 0.
pub fn folded(own: i64, sound: i64) -> i64 {
    let level = (own * sound).div_euclid(500) * 5;
    if level == 0 && own > 0 && sound > 0 {
        return ((own * sound) as f64 / 100.0).round_ties_even().max(1.0) as i64;
    }
    level
}

/// Each 场景's sound by its key, in the order they were set.
pub type Sounds = IndexMap<String, SceneSound>;

/// settings.json's "scene_sounds", the default ones left out, and "scene_songs": true, which says that every song in the
/// folder is on its 场景's list.
pub fn save<S: Serializer>(sounds: &Sounds, out: S) -> Result<S::Ok, S::Error> {
    #[derive(serde::Serialize)]
    struct Saved<'a> {
        scene_sounds: IndexMap<&'a String, &'a SceneSound>,
        scene_songs: bool,
    }
    Saved { scene_sounds: sounds.iter().filter(|(_, sound)| !sound.is_default()).collect(), scene_songs: true }.serialize(out)
}

/// The sounds settings.json lists. A replaced scene's go to its replacement, unless that has its own.
pub fn read(saved: &Fields, folder: &Path) -> Sounds {
    let mut sounds = Sounds::new();
    let listed: Fields = saved.get("scene_sounds").unwrap_or_default();
    for saved_key in listed.keys() {
        let key = scene_key(saved_key);
        let Some(row) = listed.get(saved_key) else { continue };
        let sound = SceneSound::read(&row, folder);
        let taken = key != *saved_key && listed.keys().any(|other| *other == key);
        if !key.is_empty() && !taken && !sound.is_default() {
            sounds.insert(key, sound);
        }
    }
    if saved.get("scene_songs") != Some(true) {
        list_songs(&mut sounds, folder);
    }
    sounds
}

/// How long a PCM WAV plays: its frames over their rate. None for a file that is no such WAV, or a day and longer.
pub fn wav_seconds(path: &Path) -> Option<f64> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let (mut at, mut format) = (12usize, None);
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            let tag = u16::from_le_bytes([body[0], body[1]]);
            let channels = u16::from_le_bytes([body[2], body[3]]) as usize;
            let rate = u32::from_le_bytes(body[4..8].try_into().ok()?) as f64;
            let width = (u16::from_le_bytes([body[14], body[15]]) as usize).div_ceil(8);
            let pcm = tag == 1 || (tag == 0xFFFE && body.len() >= 26 && body[24..26] == [1, 0]);
            if !pcm || channels == 0 || width == 0 || rate == 0.0 {
                return None;
            }
            format = Some((channels * width, rate));
        } else if id == b"data" {
            let (frame, rate) = format?;
            return Some((size / frame) as f64 / rate).filter(within_a_day);
        }
        at += 8 + size + (size & 1);
    }
    None
}

/// The 场景 and the number in the name of a song the app kept: <key>-<n>.wav.
fn song_file(name: &str) -> Option<(&str, u64)> {
    let (key, number) = name.strip_suffix(".wav")?.split_once('-')?;
    let numbered = number.bytes().all(|digit| digit.is_ascii_digit());
    (numbered && SCENE_KEYS.contains(&key)).then_some((key, number.parse().ok()?))
}

/// Songs in the folder that no list has, back on their 场景's: v0.9.15 dropped them from the settings, never from the
/// folder, and a broken settings file loses every list.
pub fn list_songs(sounds: &mut Sounds, folder: &Path) {
    let mut found: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
    let names = std::fs::read_dir(folder).into_iter().flatten().filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    for name in names {
        if let Some((key, number)) = song_file(&name) {
            found.entry(key.to_string()).or_default().push((number, name));
        }
    }
    for (key, mut files) in found {
        files.sort();
        let mut sound = sounds.get(&key).cloned().unwrap_or_default();
        for (_, file) in &files {
            let path = folder.join(file);
            if !sound.has(file) && path.is_file() {
                sound.songs.push(Song { file: file.clone(), name: String::new(), start: None, length: wav_seconds(&path) });
            }
        }
        sound.songs.sort_by_key(|song| files.iter().find(|(_, file)| *file == song.file).map(|(number, _)| *number));
        while sound.songs.len() > MAX_SONGS {
            let Some(last) = sound.songs.iter().rposition(|song| Some(&song.file) != sound.chosen.as_ref()) else { break };
            sound.songs.remove(last);
        }
        if !sound.songs.is_empty() {
            sounds.insert(key, sound);
        }
    }
}
