//! Every area's action, as one event the wiring consumes: the header and 检查 panel (ShellAction), 记录, 黑名单,
//! 嘉宾, 设置, 直播模式, the dialogs, 添加嘉宾 / 组合 / 场景管理 and the update notice. [`Bus`] queues them as the
//! callbacks fire (a callback must not reach back into the window it came from), and [`dialog_for`] says which
//! dialog an event opens.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::dialogs::DialogAction;
use crate::guestedit::{ComboAction, GuestAction as GuestEditAction, SceneAction};
use crate::guests::GuestAction;
use crate::history::HistoryAction;
use crate::list::ListAction;
use crate::notices::update::Effect;
use crate::settings::Action as SettingsAction;
use crate::shell::ShellAction;
use crate::stream::StreamAction;
use data::store::settings::Consent;

/// The log's line for an event the runner did not take: its shape, never its text (names, reasons, tags).
pub fn log_line(event: &UiEvent) -> String {
    format!("UI: {}", app::wiring::startup::without_text(&format!("{event:?}")))
}

/// One thing the player did, from whichever area.
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Shell(ShellAction),
    History(HistoryAction),
    List(ListAction),
    Guests(GuestAction),
    Settings(SettingsAction),
    Stream(StreamAction),
    Dialog(DialogAction),
    GuestEdit(GuestEditAction),
    Combo(ComboAction),
    Scenes(SceneAction),
    Update(Effect),
    /// 移到黑名单's yes: the 添加 / 编辑 that waited on it is saved, its 嘉宾 moved over.
    SaveMoved(NameSave),
    /// 撤销 on 设置's toast: the 黑名单's, after 添加 or 批量导入 by Ctrl+N / Ctrl+I there.
    UndoList,
}

/// A 添加 (edit None) or 编辑 (the entry's index) of a 黑名单 name, as its dialog saved it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameSave {
    pub name: String,
    pub tags: Vec<String>,
    pub detail: String,
    pub edit: Option<usize>,
}

/// A dialog an event opens. The ones that ask carry what the yes does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// 添加 (with the tag picked beside the list) or 编辑 (the entry at this index).
    AddName { tag: String },
    EditName(usize),
    /// 批量导入, then 确认导入.
    BatchAdd,
    /// A question: heading, body, the yes button, and the event a yes sends.
    Confirm { heading: String, body: String, confirm: String, yes: Yes },
    /// 添加嘉宾 / 编辑嘉宾 (index into the 嘉宾; None adds), 编辑我.
    Guest(Option<usize>),
    EditMe,
    /// 添加组合 / 编辑组合.
    Combo(Option<usize>),
    SceneManager,
    Disclaimer,
    /// 黑名单 › 游戏词 › 管理.
    GameWords,
    StreamGuide,
    DisplayGuide,
    Update,
}

/// What a yes to a [`Dialog::Confirm`] does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Yes {
    ClearList,
    RemoveTag(String),
    ClearRecords,
    ClearGuests,
    Reset,
    /// 开启完整模式 (CONSENT["full"]): its cancel button is 保持基础模式.
    FullMode,
    /// 移到黑名单: the name saved in 添加 / 编辑 is a 嘉宾 (ui._take_from_likes); a player is on one list only.
    MoveToList(NameSave),
}

/// CONSENT["full"]: the question before 完整模式 is first used (heading, body, confirm, cancel).
pub const FULL_CONSENT: (&str, &str, &str, &str) =
    ("开启完整模式", "提醒和场景直接显示在游戏窗口，可能被游戏当成异常。", "开启完整模式", "保持基础模式");

impl Yes {
    /// Whether the yes button is red: the questions that throw something away.
    pub fn danger(&self) -> bool {
        !matches!(self, Yes::MoveToList(_) | Yes::FullMode)
    }

    /// The event the yes sends.
    pub fn event(&self) -> Option<UiEvent> {
        match self {
            Yes::ClearList => Some(UiEvent::List(ListAction::Clear)),
            Yes::RemoveTag(tag) => Some(UiEvent::List(ListAction::RemoveTag(tag.clone()))),
            Yes::FullMode => Some(UiEvent::Shell(ShellAction::AgreeFullMode)),
            Yes::ClearRecords => Some(UiEvent::History(HistoryAction::Clear)),
            Yes::ClearGuests => Some(UiEvent::Guests(GuestAction::Clear)),
            Yes::Reset => Some(UiEvent::Settings(SettingsAction::Reset)),
            Yes::MoveToList(save) => Some(UiEvent::SaveMoved(save.clone())),
        }
    }
}

fn confirm(heading: &str, body: String, confirm: &str, yes: Yes) -> Dialog {
    Dialog::Confirm { heading: heading.into(), body, confirm: confirm.into(), yes }
}

/// What a 检查 panel choice brings first, from 设置 as it is before the choice: 完整模式 not yet agreed to asks
/// (MainWindow._consent, and the choice waits for the yes: true), and 直播模式 turned on the first time opens
/// 直播模式说明 beside it (_on_stream_choice: false, the choice goes on).
pub fn first_ask(event: &UiEvent, settings: &data::store::settings::Settings) -> Option<(Dialog, bool)> {
    match event {
        UiEvent::Shell(ShellAction::SetSafeMode(false)) if !settings.consented.contains(&Consent::Full) => {
            let (heading, body, button, _) = FULL_CONSENT;
            Some((confirm(heading, body.into(), button, Yes::FullMode), true))
        }
        UiEvent::Shell(ShellAction::SetStreamMode(true)) | UiEvent::Stream(StreamAction::SetStreamMode(true))
            if !settings.stream_guided =>
        {
            Some((Dialog::StreamGuide, false))
        }
        _ => None,
    }
}

/// The dialog `event` opens, if any. `questions` gives the words of the questions that depend on the store.
pub fn dialog_for(event: &UiEvent, questions: &dyn Fn(&Yes) -> String) -> Option<Dialog> {
    let ask = |heading: &str, button: &str, yes: Yes| Some(confirm(heading, questions(&yes), button, yes));
    match event {
        UiEvent::Shell(ShellAction::OpenUpdate) => Some(Dialog::Update),
        UiEvent::Shell(ShellAction::ShowDisplayGuide) => Some(Dialog::DisplayGuide),
        UiEvent::Shell(ShellAction::ShowStreamGuide) | UiEvent::Stream(StreamAction::ShowGuide) => Some(Dialog::StreamGuide),
        UiEvent::History(HistoryAction::AskClear) => ask("清空记录", "清空", Yes::ClearRecords),
        UiEvent::List(ListAction::Add { tag }) => Some(Dialog::AddName { tag: tag.clone() }),
        UiEvent::List(ListAction::Edit(index)) => Some(Dialog::EditName(*index)),
        UiEvent::List(ListAction::AddMany) => Some(Dialog::BatchAdd),
        UiEvent::List(ListAction::ManageGameWords) => Some(Dialog::GameWords),
        UiEvent::List(ListAction::AskClear) => ask("清空黑名单", "清空", Yes::ClearList),
        UiEvent::List(ListAction::AskRemoveTag(tag)) => ask("删除标签", "删除", Yes::RemoveTag(tag.clone())),
        UiEvent::Guests(GuestAction::AddGuest) => Some(Dialog::Guest(None)),
        UiEvent::Guests(GuestAction::EditGuest(index)) => Some(Dialog::Guest(Some(*index))),
        UiEvent::Guests(GuestAction::EditMe) => Some(Dialog::EditMe),
        UiEvent::Guests(GuestAction::AddCombo) => Some(Dialog::Combo(None)),
        UiEvent::Guests(GuestAction::EditCombo(index)) => Some(Dialog::Combo(Some(*index))),
        UiEvent::Guests(GuestAction::ManageScenes) => Some(Dialog::SceneManager),
        UiEvent::Guests(GuestAction::ClearList) => ask("清空嘉宾", "清空", Yes::ClearGuests),
        UiEvent::Settings(SettingsAction::ShowDisclaimer) => Some(Dialog::Disclaimer),
        UiEvent::Settings(SettingsAction::AskReset) => ask("清空数据", "清空", Yes::Reset),
        _ => None,
    }
}

/// The queue the callbacks push into; the wiring drains it on the window's thread.
#[derive(Clone, Default)]
pub struct Bus(Rc<RefCell<VecDeque<UiEvent>>>);

impl Bus {
    pub fn send(&self, event: UiEvent) {
        self.0.borrow_mut().push_back(event);
    }

    /// A sender that wraps an area's action into its event.
    pub fn sender<A: 'static>(&self, wrap: fn(A) -> UiEvent) -> impl Fn(A) + 'static {
        let bus = self.clone();
        move |action| bus.send(wrap(action))
    }

    /// Everything queued, oldest first.
    pub fn drain(&self) -> Vec<UiEvent> {
        self.0.borrow_mut().drain(..).collect()
    }
}

/// A seat clicked in 记录 (ui._on_history_cell): a 黑名单 player's opens its 编辑, a 嘉宾's the 嘉宾 dialog, found
/// through the store by the seat's place (the name shown can be masked in 直播模式, or a 嘉宾's 昵称); a seat on
/// neither list (or the player's own, or one too unclear to read) does nothing.
pub fn seat_dialog(action: &HistoryAction, store: &data::store::Store) -> Option<Dialog> {
    use crate::history::Tone;
    let HistoryAction::Seat { scan, seat, .. } = action else { return None };
    match crate::history::seat_at(store, *scan, *seat)? {
        (Tone::Hit, Some(index)) => Some(Dialog::EditName(index)),
        (Tone::Like, Some(index)) => Some(Dialog::Guest(Some(index))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_seat_in_the_records_opens_its_entry_or_guest() {
        use super::{seat_dialog, Dialog};
        use crate::history::{HistoryAction, Tone};
        let mut store = crate::list::render::seeded("normal");
        store.likes = crate::history::tests_seed_likes();
        // Seats 6 心动小鹿 (shown by its 昵称 小鹿), 9 示例坏人, 10 心动星星; 1 小林同学 is on neither list.
        let seat = |seat: usize, name: &str, tone| HistoryAction::Seat { scan: 0, seat, name: name.into(), tone };
        let bad = store.entries.iter().position(|e| e.name == "示例坏人");
        assert_eq!(seat_dialog(&seat(8, "示例坏人", Tone::Hit), &store), bad.map(Dialog::EditName));
        assert_eq!(seat_dialog(&seat(5, "小鹿", Tone::Like), &store), Some(Dialog::Guest(Some(0))), "a 昵称 opens its 嘉宾");
        assert_eq!(seat_dialog(&seat(9, "心动星星", Tone::Like), &store), Some(Dialog::Guest(Some(1))));
        assert_eq!(seat_dialog(&seat(0, "小林同学", Tone::Plain), &store), None);
        // 直播模式 masks the 黑名单 name the seat shows: the click still opens its 编辑.
        store.settings.stream_mode = true;
        let shown = crate::history::seats(&store, 0)[8].0.clone();
        assert_ne!(shown, "示例坏人");
        assert_eq!(seat_dialog(&seat(8, &shown, Tone::Hit), &store), bad.map(Dialog::EditName));
        let _ = std::fs::remove_dir_all(&store.root);
    }

    use super::*;

    fn words(yes: &Yes) -> String {
        format!("{yes:?}?")
    }

    #[test]
    fn full_mode_is_asked_until_agreed_and_the_yes_agrees() {
        // 完整模式 went back to 基础模式 on every restart: nothing ever asked, so it never reached `consented`.
        let mut settings = data::store::settings::Settings::default();
        let full = UiEvent::Shell(ShellAction::SetSafeMode(false));
        let Some((Dialog::Confirm { heading, yes, .. }, true)) = first_ask(&full, &settings) else { panic!("asked first") };
        assert_eq!((heading.as_str(), yes.event()), ("开启完整模式", Some(UiEvent::Shell(ShellAction::AgreeFullMode))));
        assert!(crate::ui_wiring::choose(&mut settings, &UiEvent::Shell(ShellAction::AgreeFullMode)));
        assert_eq!((settings.consented.clone(), settings.safe_mode), (vec![Consent::Full], false));
        assert_eq!(first_ask(&full, &settings), None, "asked once");
        assert_eq!(first_ask(&UiEvent::Shell(ShellAction::SetSafeMode(true)), &Default::default()), None);
    }

    #[test]
    fn stream_mode_brings_its_guide_the_first_time_only() {
        let mut settings = data::store::settings::Settings::default();
        let on = UiEvent::Shell(ShellAction::SetStreamMode(true));
        assert_eq!(first_ask(&on, &settings), Some((Dialog::StreamGuide, false)));
        assert_eq!(first_ask(&UiEvent::Shell(ShellAction::SetStreamMode(false)), &settings), None);
        assert!(crate::ui_wiring::choose(&mut settings, &on));
        assert!(settings.stream_guided, "kept, so it is not shown again");
        assert_eq!(first_ask(&on, &settings), None);
    }

    #[test]
    fn each_dialog_comes_from_its_action() {
        let cases = [
            (UiEvent::List(ListAction::Add { tag: "炸房".into() }), Some(Dialog::AddName { tag: "炸房".into() })),
            (UiEvent::List(ListAction::Edit(3)), Some(Dialog::EditName(3))),
            (UiEvent::List(ListAction::AddMany), Some(Dialog::BatchAdd)),
            (UiEvent::List(ListAction::ManageGameWords), Some(Dialog::GameWords)),
            (UiEvent::Guests(GuestAction::AddGuest), Some(Dialog::Guest(None))),
            (UiEvent::Guests(GuestAction::EditCombo(1)), Some(Dialog::Combo(Some(1)))),
            (UiEvent::Guests(GuestAction::ManageScenes), Some(Dialog::SceneManager)),
            (UiEvent::Shell(ShellAction::OpenUpdate), Some(Dialog::Update)),
            (UiEvent::Settings(SettingsAction::ShowDisclaimer), Some(Dialog::Disclaimer)),
            (UiEvent::Stream(StreamAction::ShowGuide), Some(Dialog::StreamGuide)),
            (UiEvent::List(ListAction::Delete(0)), None),
            (UiEvent::Shell(ShellAction::SetSafeMode(true)), None),
        ];
        for (event, dialog) in cases {
            assert_eq!(dialog_for(&event, &words), dialog, "{event:?}");
        }
    }

    #[test]
    fn a_question_carries_its_words_and_what_the_yes_does() {
        let asked = dialog_for(&UiEvent::List(ListAction::AskRemoveTag("挂机".into())), &words).unwrap();
        let Dialog::Confirm { heading, body, yes, .. } = asked else { panic!("a question") };
        assert_eq!((heading.as_str(), body.as_str()), ("删除标签", "RemoveTag(\"挂机\")?"));
        assert_eq!(yes.event(), Some(UiEvent::List(ListAction::RemoveTag("挂机".into()))));
        assert_eq!(Yes::ClearList.event(), Some(UiEvent::List(ListAction::Clear)));
        // 清空记录, 清空嘉宾 and 清空数据 did nothing after 确定: each yes must reach an action.
        assert_eq!(Yes::ClearRecords.event(), Some(UiEvent::History(HistoryAction::Clear)));
        assert_eq!(Yes::ClearGuests.event(), Some(UiEvent::Guests(GuestAction::Clear)));
        assert_eq!(Yes::Reset.event(), Some(UiEvent::Settings(SettingsAction::Reset)));
    }

    #[test]
    fn the_bus_keeps_the_order_and_empties() {
        let bus = Bus::default();
        let list = bus.sender(UiEvent::List);
        let shell = bus.sender(UiEvent::Shell);
        list(ListAction::Undo);
        shell(ShellAction::BeginHotkey);
        assert_eq!(bus.drain(), vec![UiEvent::List(ListAction::Undo), UiEvent::Shell(ShellAction::BeginHotkey)]);
        assert!(bus.drain().is_empty());
    }
}

#[test]
fn a_logged_event_never_carries_a_name() {
    use crate::history::Tone;
    let event = UiEvent::History(HistoryAction::Seat { scan: 0, seat: 3, name: "示例坏人 \"x\"".into(), tone: Tone::Hit });
    let line = log_line(&event);
    assert!(!line.contains("示例坏人"), "{line}");
    assert!(line.starts_with("UI: History(Seat { scan: 0, seat: 3, name: \"…\""), "{line}");
}
