//! 场景管理: each 场景's own 音量 and the player's songs for it, changed and saved.

use super::sounds::{scene_volume, SceneSound, Song, MAX_SONGS};
use super::Store;
use std::io;
use std::path::PathBuf;

impl Store {
    /// A 场景's sound: the song chosen (None for 默认, the scene's own) and its 音量.
    pub fn scene_sound(&self, key: &str) -> (Option<PathBuf>, i64) {
        let sound = self.sound_of(key);
        (sound.chosen.map(|file| self.sound_dir().join(file)), sound.volume)
    }

    pub fn scene_songs(&self, key: &str) -> Vec<Song> {
        self.sound_of(key).songs
    }

    fn sound_of(&self, key: &str) -> SceneSound {
        self.settings.scene_sounds.get(key).cloned().unwrap_or_default()
    }

    fn set_scene_sound(&mut self, key: &str, sound: SceneSound) {
        if sound.is_default() {
            self.settings.scene_sounds.shift_remove(key);
        } else {
            self.settings.scene_sounds.insert(key.to_string(), sound);
        }
    }

    /// A 场景's 音量, not saved yet: 场景管理's slider saves it as it is let go.
    pub fn set_scene_volume(&mut self, key: &str, volume: i64) {
        let sound = SceneSound { volume: scene_volume(volume), ..self.sound_of(key) };
        self.set_scene_sound(key, sound);
    }

    /// A song kept for a 场景 (its file already in custom_sounds), the one it plays from now on; past MAX_SONGS the
    /// oldest goes, its file too.
    pub fn add_scene_song(&mut self, key: &str, song: Song) -> io::Result<()> {
        let mut sound = self.sound_of(key);
        sound.songs.retain(|kept| kept.file != song.file);
        sound.chosen = Some(song.file.clone());
        sound.songs.push(song);
        let extra = sound.songs.len().saturating_sub(MAX_SONGS);
        for gone in sound.songs.drain(..extra) {
            let _ = std::fs::remove_file(self.sound_dir().join(gone.file));
        }
        self.set_scene_sound(key, sound);
        self.save_settings()
    }

    /// A 场景's song gone from its list (its file is the caller's); 默认 plays if it was the one chosen.
    pub fn remove_scene_song(&mut self, key: &str, file: &str) -> io::Result<()> {
        let mut sound = self.sound_of(key);
        sound.songs.retain(|song| song.file != file);
        sound.chosen = sound.chosen.filter(|chosen| chosen != file);
        self.set_scene_sound(key, sound);
        self.save_settings()
    }

    /// The sound a 场景 plays: one of its songs by its file, or "" (or one that is none) for 默认.
    pub fn choose_scene_song(&mut self, key: &str, file: &str) -> io::Result<()> {
        let mut sound = self.sound_of(key);
        if sound.songs.is_empty() {
            return Ok(());
        }
        sound.chosen = sound.has(file).then(|| file.to_string());
        self.set_scene_sound(key, sound);
        self.save_settings()
    }
}
