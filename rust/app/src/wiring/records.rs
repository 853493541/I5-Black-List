//! The flow's `Records` on the real lists (data::store::Store): 记录, the 嘉宾 in a lobby, and the scene that greets it.

use super::engine::{convert, Lists};
use super::flow::{Greeting, Records};
use super::marks::ltrb;
use super::stubs::CheckResult;
use data::import::guests::{lobby_scene, Choice};
use data::import::model as pick;
use data::store::scans::{Recorded, Seat};
use data::store::Store;
use stage::pick::Picker;
use std::cell::RefCell;
use std::rc::Rc;

/// The store, shared with the window that edits it, and the draw of a scene from a choice of several.
pub struct StoreRecords {
    pub store: Rc<RefCell<Store>>,
    picker: RefCell<Picker>,
}

impl StoreRecords {
    pub fn new(store: Rc<RefCell<Store>>, seed: u32) -> Self {
        StoreRecords { store, picker: RefCell::new(Picker::new(seed)) }
    }
}

fn scenes(from: &data::store::sounds::Scenes) -> pick::Scenes {
    pick::Scenes { keys: from.keys.clone(), random: from.random }
}

/// Every scene a lobby or the 场景 hotkey may play (_scenes_that_may_play): 我's, each 嘉宾's and 组合's choice and
/// the hotkey's; all of them when any is 随机. In the scenes' own order.
pub fn may_play(asks: &[&data::store::sounds::Scenes], quick: &str) -> Vec<String> {
    let random = asks.iter().any(|scenes| scenes.random);
    let chosen = |key: &str| {
        random || key == quick || asks.iter().any(|scenes| scenes.keys.iter().any(|choice| stage::pick::shown(choice) == key))
    };
    stage::pick::keys().filter(|key| chosen(key)).map(str::to_string).collect()
}

/// The scene a choice plays (love_scenes.choose): one of several is drawn, never the last one heard again when
/// another is there, and stays drawn for this lobby; "" for none.
pub fn scene_of(choice: &Choice, picker: &mut Picker) -> String {
    picker.choice = match choice {
        Choice::One(key) => stage::pick::Choice::One(key.clone()),
        Choice::Many(keys) => stage::pick::Choice::Some(keys.clone()),
    };
    let scene = picker.pick();
    if !scene.is_empty() {
        picker.heard(&scene);
    }
    scene
}

/// ui._apply_filled: the seats this check could not read take the names 记录 kept for them (`saved`), and the
/// 黑名单 and 嘉宾 marks are matched again, from the seats read clearly.
pub fn fill_from(result: &mut CheckResult, saved: &[Seat], lists: &Lists) {
    for slot in &mut result.names {
        let seat = lobby::seat_number(slot.index) as i64;
        let Some(kept) = saved.iter().find(|kept| kept.seat == seat && !kept.unclear && !kept.name.is_empty()) else { continue };
        slot.raw = kept.name.clone();
        slot.visible = kept.name.clone();
        slot.truncated = kept.name.ends_with("...");
        slot.unclear = false;
    }
    // The seats' places, kept as the check found them (one per name, in the same order).
    let placed = result.seats.len() == result.names.len();
    let names: Vec<pipeline::NameSlot> = result
        .names
        .iter()
        .enumerate()
        .map(|(at, slot)| pipeline::NameSlot {
            index: slot.index,
            bbox: if placed { ltrb(result.seats[at].rect).map(i64::from) } else { [0; 4] },
            raw: slot.raw.clone(),
            visible: slot.visible.clone(),
            truncated: slot.truncated,
            confidence: 1.0,
            unclear: slot.unclear,
        })
        .collect();
    let clear: Vec<pipeline::NameSlot> = names.iter().filter(|slot| !slot.unclear && !slot.visible.is_empty()).cloned().collect();
    let (hits, likes) = pipeline::check::mark_names(&clear, &lists.blacklist, &lists.likes);
    let marked = convert(&pipeline::CheckResult { header_found: true, names, hits, likes, ..Default::default() }, lists, (0, 0));
    result.names = marked.names;
    result.hits = marked.hits;
    result.likes = marked.likes;
    if placed {
        result.seats = marked.seats;
    }
}

impl Records for StoreRecords {
    fn add_scan(&mut self, result: &CheckResult, elapsed: Option<f64>) -> Recorded {
        let seats: Vec<Seat> = result
            .names
            .iter()
            .map(|slot| Seat {
                seat: lobby::seat_number(slot.index) as i64,
                name: if slot.unclear { String::new() } else { slot.visible.clone() },
                unclear: slot.unclear,
            })
            .collect();
        self.store.borrow_mut().add_scan(&seats, elapsed)
    }

    fn apply_filled(&self, result: &mut CheckResult) {
        let store = self.store.borrow();
        if let Some(latest) = store.scans.first() {
            fill_from(result, &latest.names, &Lists::of(&store));
        }
    }

    /// The check matched them already (pipeline.likes_in): they are not matched again here.
    fn likes_in(&self, result: &CheckResult) -> Vec<String> {
        result.likes.clone()
    }

    fn greeting(&self, likes: &[String], blacklisted: bool) -> Greeting {
        let store = self.store.borrow();
        let all: Vec<pick::Entry> = store
            .likes
            .iter()
            .map(|like| pick::Entry {
                name: like.name.clone(),
                nickname: like.nickname.clone(),
                scenes: scenes(&like.scenes),
                ..pick::Entry::default()
            })
            .collect();
        let present: Vec<pick::Entry> = all.iter().filter(|like| likes.contains(&like.name)).cloned().collect();
        let combos: Vec<pick::Combo> =
            store.combos.iter().map(|combo| pick::Combo { names: combo.names.clone(), scenes: scenes(&combo.scenes) }).collect();
        let (who, choice) = lobby_scene(&all, &combos, &present, &scenes(&store.me), blacklisted);
        if who.is_empty() {
            return Greeting::default();
        }
        let scene = scene_of(&choice, &mut self.picker.borrow_mut());
        if scene.is_empty() {
            return Greeting::default();
        }
        Greeting { who, scene }
    }

    fn new_lobby(&mut self) {
        self.picker.get_mut().draw_again();
    }

    fn may_play(&self) -> Vec<String> {
        let store = self.store.borrow();
        let asks: Vec<&data::store::sounds::Scenes> =
            std::iter::once(&store.me).chain(store.likes.iter().map(|like| &like.scenes)).chain(store.combos.iter().map(|combo| &combo.scenes)).collect();
        may_play(&asks, &store.settings.quick_scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::store::sounds::Scenes;

    #[test]
    fn the_scenes_that_may_play_are_the_chosen_ones_and_all_with_random_anywhere() {
        let me = Scenes { keys: vec!["stars".into()], random: false };
        let like = Scenes { keys: vec!["lyre".into(), "champagne".into()], random: false };
        // 竖琴清风 for a 嘉宾, champagne as it is now (angel), 我's stars and the hotkey's 演说家遇袭.
        assert_eq!(may_play(&[&me, &like], "claw"), ["stars", "angel", "claw", "lyre"]);
        assert_eq!(may_play(&[&me], ""), ["stars"]);
        let random = Scenes { keys: Vec::new(), random: true };
        assert_eq!(may_play(&[&me, &random], ""), stage::pick::keys().map(str::to_string).collect::<Vec<_>>());
    }
}
