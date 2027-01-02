//! The dialogs MainUi opens, filled from the store and wired to the [`Bus`]: 添加 / 编辑, 批量导入 → 确认导入,
//! 添加嘉宾 / 编辑嘉宾 / 编辑我, 添加组合 / 编辑组合, 场景管理, 显示说明 and 直播模式说明. Each returns an
//! [`Opened`]: the dialog kept alive, what its answer is about, and how to close it.

#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use data::import::{suggest_tags_with, ImportRow, Record, TagSuggestion};
use data::store::Store;
use slint::{ComponentHandle, PlatformError};

use crate::dialogs::{models, DialogAction};
use crate::guestedit::dialogs::{self as edit, GuestFields, ManagerState, Person};
use crate::ui_events::{Bus, UiEvent};
use crate::{AddNameDialog, FlowReportDialog, GameWordsDialog, GuideDialog, PictureGuideDialog, TagSuggestDialog};

mod batch;
pub use batch::{batch, tick, Picked};

/// The width 添加's tag chips wrap in (as the dialogs' own pictures use).
const NAME_TAG_ROOM: f32 = 392.0;

/// What an open dialog's answer is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    /// 添加 (None) or 编辑 the entry at this index.
    Name(Option<usize>),
    /// 批量导入: the rows planned from the paste as it is now, and the paste.
    Batch(Rc<RefCell<Vec<ImportRow>>>, Rc<RefCell<String>>, Picked),
    /// 确认导入: the records and the suggested 标签.
    Suggest(Vec<Record>, Vec<TagSuggestion>),
    Guest(Option<usize>),
    Me,
    Combo(Option<usize>),
    Scenes,
    /// 黑名单 › 游戏词.
    GameWords,
    Info,
}

/// A dialog on screen.
pub struct Opened {
    pub about: About,
    pub close: Box<dyn Fn()>,
    /// The preview's picture, on the dialogs that have one (嘉宾, 组合, 场景管理).
    pub frame: Option<Rc<dyn Fn(slint::Image)>>,
    /// Who 编辑 / 编辑嘉宾 / 编辑组合 opened on, by name (a 组合's 嘉宾): 保存 and 删除 find them again by it.
    pub was: Vec<String>,
    _keep: Box<dyn std::any::Any>,
}

impl Opened {
    /// The dialog itself, when it is a `C` (场景管理, filled again as its sound changes).
    pub fn dialog<C: 'static>(&self) -> Option<&C> {
        self._keep.downcast_ref()
    }

    /// 深色 or 浅色, as the main window is.
    pub fn paint(&self, dark: bool) {
        crate::modal::paint(&*self._keep, dark);
    }
}

fn opened<C: ComponentHandle + 'static>(ui: C, bus: &Bus, about: About) -> Result<Opened, PlatformError> {
    opened_at(ui, bus, about, None)
}

/// A dialog whose card can be taller than the main window (添加嘉宾, 添加组合, 场景管理), opened at its own natural
/// size (logical width, height) when that is bigger than the main window's client area.
fn opened_natural<C: ComponentHandle + 'static>(ui: C, bus: &Bus, about: About, natural: (f32, f32)) -> Result<Opened, PlatformError> {
    opened_at(ui, bus, about, Some(natural))
}

/// What a dialog's × sends.
fn closing(about: &About) -> UiEvent {
    use crate::guestedit::{ComboAction, GuestAction, SceneAction};
    match about {
        About::Guest(_) | About::Me => UiEvent::GuestEdit(GuestAction::Close),
        About::Combo(_) => UiEvent::Combo(ComboAction::Close),
        About::Scenes => UiEvent::Scenes(SceneAction::Close),
        _ => UiEvent::Dialog(DialogAction::Closed),
    }
}

fn opened_at<C: ComponentHandle + 'static>(ui: C, bus: &Bus, about: About, natural: Option<(f32, f32)>) -> Result<Opened, PlatformError> {
    let (bus, shut) = (bus.clone(), closing(&about));
    shut_as_x(ui.window(), move || bus.send(shut.clone()));
    // After show: placing first made the native window before `no-frame` applied, so it kept its caption and border
    // (CI run 44490460111, style 0x16cf0000).
    // The dimmed main window is set before the first frame, and the dialog stays out of sight until it lies over the
    // main window and is drawn there (`out_of_sight`): Windows played its open animation on the unplaced first frame,
    // the gray growing from the middle, and the dialog then showed a second time as it jumped into place.
    crate::modal::dim(&ui, behind());
    out_of_sight(ui.window());
    show_or_reveal(&ui)?;
    place_at(ui.window(), natural);
    into_sight(&ui, natural);
    now_open(&ui);
    let weak = ui.as_weak();
    let close = Box::new(move || {
        if let Some(ui) = weak.upgrade() {
            close(&ui);
        }
    });
    Ok(Opened { about, close, frame: None, was: Vec::new(), _keep: Box::new(ui) })
}

/// Alt+F4 does what the dialog's × does. Left to itself Slint only hides the window, and the app went on as if it were
/// open: 使用声明 never answered, 场景管理's song playing on.
fn shut_as_x(window: &slint::Window, x: impl Fn() + 'static) {
    window.on_close_requested(move || {
        x();
        slint::CloseRequestResponse::KeepWindowShown
    });
}

/// A dialog shown: which one, and its window now (None once it is closed, 0 until Windows has made it).
type Shown = (*const slint::Window, Box<dyn Fn() -> Option<isize>>);

thread_local! {
    /// The dialogs open now, in the order they opened.
    static OPEN: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
    /// The main window takes no clicks or keys: a dialog lies over it.
    static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `ui` is on screen: the main window takes no clicks or keys until it closes (`close`).
fn now_open<C: ComponentHandle + 'static>(ui: &C) {
    let (own, weak) = (std::ptr::from_ref(ui.window()), ui.as_weak());
    let look = move || weak.upgrade().filter(|ui| ui.window().is_visible()).map(|ui| made(ui.window()));
    OPEN.with(|open| open.borrow_mut().push((own, Box::new(look))));
    hold_main();
}

/// The windows of the dialogs open now, as `Shown` has them.
fn open_now() -> Vec<isize> {
    OPEN.with(|open| {
        let mut windows = Vec::new();
        open.borrow_mut().retain(|(_, look)| look().inspect(|window| windows.push(*window)).is_some());
        windows
    })
}

/// Whether a dialog is open.
pub fn dialog_open() -> bool {
    !open_now().is_empty()
}

/// The main window off while a dialog is on screen and on when none is. Looked at every turn too, so it never stays off
/// after a dialog that went some other way. A dialog whose window is still to come does not count: with the main window
/// off and nothing else of the app to go to, Windows brings another program to the front.
pub fn hold_main() {
    set_held(open_now().iter().any(|&window| window != 0));
}

/// Closes a dialog. The main window is on again before it goes (or the dialog under it has the front), else Windows
/// brings another program to the front.
pub fn close<C: ComponentHandle + 'static>(ui: &C) {
    let own = std::ptr::from_ref(ui.window());
    OPEN.with(|open| open.borrow_mut().retain(|(window, _)| *window != own));
    let under = open_now().into_iter().rfind(|&window| window != 0);
    if let Some(under) = under {
        pass_front(made(ui.window()), under);
    }
    set_held(under.is_some());
    let _ = ui.hide();
}

#[cfg(all(windows, not(test)))]
fn made(window: &slint::Window) -> isize {
    hwnd_of(window).unwrap_or(0)
}

/// Windows made for tests have no handle: any number stands for one.
#[cfg(not(all(windows, not(test))))]
fn made(_window: &slint::Window) -> isize {
    1
}

fn set_held(on: bool) {
    HELD.with(|held| held.set(on));
    #[cfg(all(windows, not(test)))]
    if let Some(main) = MAIN.with(|kept| kept.borrow().as_ref().and_then(slint::Weak::upgrade)).and_then(|main| hwnd_of(main.window())) {
        win::float::enable(main, !on);
    }
}

/// Whether the main window is off now.
#[cfg(test)]
pub fn main_held() -> bool {
    HELD.with(std::cell::Cell::get)
}

#[cfg(all(windows, not(test)))]
fn pass_front(from: isize, to: isize) {
    win::float::pass_front(from, to);
}

#[cfg(not(all(windows, not(test))))]
fn pass_front(_from: isize, _to: isize) {}

/// The main window came back to the front (the tray's 显示, a second launch): the dialog open over it takes the keys.
pub fn raise_open() {
    #[cfg(windows)]
    if let Some(dialog) = open_now().into_iter().rfind(|&window| window != 0) {
        win::float::bring_back(dialog);
    }
}

thread_local! {
    /// The main window's client area on the desktop (x, y, width, height), where the dialogs lie.
    static HOST: std::cell::Cell<Option<(i32, i32, u32, u32)>> = const { std::cell::Cell::new(None) };
    /// The main window, whose look a dialog shows dimmed behind its card.
    static MAIN: RefCell<Option<slint::Weak<crate::MainWindow>>> = const { RefCell::new(None) };
}

/// The main window the dialogs lie over.
pub fn set_main(main: &crate::MainWindow) {
    MAIN.with(|kept| *kept.borrow_mut() = Some(main.as_weak()));
}

/// The main window as it looks now, for a dialog to show dimmed behind its card (the main window shows
/// through); none when it is hidden (opened from the tray) or cannot be drawn.
pub fn behind() -> Option<slint::Image> {
    let main = MAIN.with(|kept| kept.borrow().as_ref().and_then(slint::Weak::upgrade))?;
    if !main.window().is_visible() {
        return None;
    }
    main.window().take_snapshot().ok().map(slint::Image::from_rgba8)
}

/// Shows a dialog laid over the main window (`place`), with the window dimmed behind its card, kept out of sight until
/// it lies there drawn, as `opened` does. `x` is what its × does, for Alt+F4; `close` closes it.
pub fn show_laid<C: ComponentHandle + 'static>(ui: &C, x: impl Fn() + 'static) -> Result<(), PlatformError> {
    shut_as_x(ui.window(), x);
    crate::modal::dim(ui, behind());
    out_of_sight(ui.window());
    show_or_reveal(ui)?;
    place(ui.window());
    into_sight(ui, None);
    now_open(ui);
    Ok(())
}

/// Notes where the main window's client area is now, for the dialogs opened next.
pub fn set_host(main: &slint::Window) {
    HOST.with(|host| host.set(client_area(main)));
}

/// A dialog's geometry: the frameless dialog covers the main window's client area, its backdrop standing in for
/// the dimming; a card bigger than a small main window keeps its own size, centred on it, so its buttons stay in view
/// and the dimming grows round it. Without a known main window it keeps its own size and place.
pub fn place(dialog: &slint::Window) {
    place_at(dialog, None);
}

/// `place`, with the card's natural size (logical) when the dialog knows it. Right after `show()` the dialog's own
/// size is not yet the one it was made at, so a card taller than the main window was given the main window's height
/// and cut at the bottom, its 添加 out of view (Windows 10 at 150 %, runs 47906832443 and 47917067946).
fn place_at(dialog: &slint::Window, natural: Option<(f32, f32)>) {
    belong_to_main(dialog);
    let Some(host) = HOST.with(std::cell::Cell::get) else { return };
    let main = MAIN.with(|kept| kept.borrow().as_ref().and_then(slint::Weak::upgrade));
    let scale = main.map_or(dialog.scale_factor(), |main| main.window().scale_factor());
    let own = dialog.size();
    let own = natural.map_or((own.width, own.height), |natural| {
        let (w, h) = natural_px(natural, scale);
        (own.width.max(w), own.height.max(h))
    });
    let (left, top, w, h) = cover(host, own, work_px(scale));
    // winit keeps its own flags and rebuilds the window style from them: a style changed behind its back came back
    // with the caption and border (CI run 44495238541). Telling winit itself makes the frameless style stay.
    {
        use slint::winit_030::WinitWindowAccessor;
        dialog.with_winit_window(|window| window.set_decorations(false));
    }
    if !frameless_at(dialog, left, top, w, h) {
        dialog.set_position(slint::PhysicalPosition::new(left, top));
        dialog.set_size(slint::PhysicalSize::new(w, h));
    }
}

thread_local! {
    /// The steps that bring the dialog being opened into sight; one dialog opens at a time.
    static REVEAL: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

/// Keeps the dialog about to be shown out of sight (cloaked, no open animation): its window when it is made already, or
/// the next one made.
#[cfg(windows)]
fn out_of_sight(dialog: &slint::Window) {
    win::float::reveal_all();
    match hwnd_of(dialog) {
        Some(hwnd) => win::float::hide(hwnd),
        None => win::float::hide_next_window(MAIN_TITLE),
    }
}

/// The start of the main window's title ("模仿者小工具 " and its version; 环境测试's card has no space), whose window is never hidden with a dialog (`win::float::hide_next_window`).
#[cfg(windows)]
const MAIN_TITLE: &str = "模仿者小工具 ";

#[cfg(not(windows))]
fn out_of_sight(_dialog: &slint::Window) {}

/// Shows a dialog kept out of sight; when it cannot be shown, every window kept out of sight for it is shown again and
/// the hook that hides new windows is taken off, so no later window of the app comes up hidden.
fn show_or_reveal<C: ComponentHandle + 'static>(ui: &C) -> Result<(), PlatformError> {
    ui.show().inspect_err(|_| reveal_everything())
}

#[cfg(windows)]
fn reveal_everything() {
    win::float::reveal_all();
}

#[cfg(not(windows))]
fn reveal_everything() {}

/// Brings the dialog into sight in one step once it lies over the main window and has been drawn there: a frame (16 ms)
/// after its window exists it is laid again, in case it was laid before its window was made, redrawn, and two frames
/// later shown. After a second without a window it is shown as it is, so a dialog is never left hidden.
#[cfg(windows)]
fn into_sight<C: ComponentHandle + 'static>(ui: &C, natural: Option<(f32, f32)>) {
    let timer = slint::Timer::default();
    let (ticks, made) = (std::cell::Cell::new(0u32), std::cell::Cell::new(None::<u32>));
    let weak = ui.as_weak();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(16), move || {
        let tick = ticks.get() + 1;
        ticks.set(tick);
        let Some(ui) = weak.upgrade() else {
            win::float::reveal_all();
            return stop();
        };
        let window = ui.window();
        let hwnd = hwnd_of(window);
        match (hwnd, made.get()) {
            (Some(_), None) => {
                made.set(Some(tick));
                place_at(window, natural);
                window.request_redraw();
            }
            (Some(hwnd), Some(at)) if tick >= at + 2 => {
                win::float::reveal(hwnd);
                stop();
            }
            (None, _) if tick > 60 => {
                win::float::reveal_all();
                stop();
            }
            _ => {}
        }
    });
    REVEAL.with(|kept| *kept.borrow_mut() = Some(timer));
}

#[cfg(not(windows))]
fn into_sight<C: ComponentHandle + 'static>(_ui: &C, _natural: Option<(f32, f32)>) {}

/// Ends the steps of `into_sight`.
fn stop() {
    REVEAL.with(|kept| {
        if let Some(timer) = kept.borrow().as_ref() {
            timer.stop();
        }
    });
}

#[cfg(windows)]
fn hwnd_of(window: &slint::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window_handle();
    let RawWindowHandle::Win32(raw) = handle.window_handle().ok()?.as_raw() else { return None };
    Some(raw.hwnd.get())
}

/// A natural size in logical pixels as physical ones at `scale`, rounded up so the card is never a pixel short.
fn natural_px((width, height): (f32, f32), scale: f32) -> (u32, u32) {
    ((width * scale).ceil() as u32, (height * scale).ceil() as u32)
}

/// Where the dialog lies: over the host (the main window's client area: x, y, width, height), grown evenly round it to
/// its own size when that is bigger, then moved up or down as little as needed to stay inside the work area (x, y,
/// width, height), when known. All in physical pixels.
fn cover(host: (i32, i32, u32, u32), own: (u32, u32), work: Option<(i32, i32, i32, i32)>) -> (i32, i32, u32, u32) {
    let (x, y, width, height) = host;
    let (w, h) = (width.max(own.0), height.max(own.1));
    let (left, mut top) = (x - (w - width) as i32 / 2, y - (h - height) as i32 / 2);
    if let Some((_, work_top, _, work_height)) = work {
        let lowest = work_top + work_height - h as i32;
        top = top.min(lowest).max(work_top);
    }
    (left, top, w, h)
}

/// The primary screen's work area in physical pixels, at the main window's scale.
#[cfg(windows)]
fn work_px(scale: f32) -> Option<(i32, i32, i32, i32)> {
    let (x, y, w, h) = win::float::work_area()?;
    let px = |v: i32| (v as f32 * scale).round() as i32;
    Some((px(x), px(y), px(w), px(h)))
}

#[cfg(not(windows))]
fn work_px(_scale: f32) -> Option<(i32, i32, i32, i32)> {
    None
}

/// The dialog is the main window's, so it stays in front of it and has no taskbar button of its own.
#[cfg(windows)]
fn belong_to_main(dialog: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::{winit::platform::windows::WindowExtWindows, WinitWindowAccessor};
    let hwnd = |window: &slint::Window| -> Option<isize> {
        let handle = window.window_handle();
        let RawWindowHandle::Win32(raw) = handle.window_handle().ok()?.as_raw() else { return None };
        Some(raw.hwnd.get())
    };
    let Some(main) = MAIN.with(|kept| kept.borrow().as_ref().and_then(slint::Weak::upgrade)) else { return };
    if let (Some(own), Some(owner)) = (hwnd(dialog), hwnd(main.window())) {
        if own != owner {
            win::float::owned_by(own, owner);
        }
    }
    dialog.with_winit_window(|window| window.set_skip_taskbar(true));
}

#[cfg(not(windows))]
fn belong_to_main(_dialog: &slint::Window) {}

/// `no-frame` alone left the native caption and border on (CI run 44490460111, style 0x16cf0000): the style is taken
/// off the window itself, as win::float does for the cards.
#[cfg(windows)]
fn frameless_at(dialog: &slint::Window, x: i32, y: i32, width: u32, height: u32) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = dialog.window_handle();
    let Ok(raw) = handle.window_handle() else { return false };
    let RawWindowHandle::Win32(raw) = raw.as_raw() else { return false };
    win::float::frameless_at(raw.hwnd.get(), x, y, width as i32, height as i32)
}

#[cfg(not(windows))]
fn frameless_at(_dialog: &slint::Window, _x: i32, _y: i32, _width: u32, _height: u32) -> bool {
    false
}

#[cfg(windows)]
fn client_area(window: &slint::Window) -> Option<(i32, i32, u32, u32)> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window_handle();
    let RawWindowHandle::Win32(handle) = handle.window_handle().ok()?.as_raw() else { return None };
    let (left, top, right, bottom) = win::livehime::desktop::client_rect_of(handle.hwnd.get())?;
    Some((left as i32, top as i32, (right - left).max(1) as u32, (bottom - top).max(1) as u32))
}

#[cfg(not(windows))]
fn client_area(window: &slint::Window) -> Option<(i32, i32, u32, u32)> {
    let (position, size) = (window.position(), window.size());
    Some((position.x, position.y, size.width, size.height))
}

/// The dialog's preview picture, set by the scene playing in it.
fn with_frame(made: Result<Opened, PlatformError>, set: impl Fn(slint::Image) + 'static) -> Result<Opened, PlatformError> {
    made.map(|opened| Opened { frame: Some(Rc::new(set)), ..opened })
}

/// Esc and a click outside close the dialog as its × does: nothing typed or picked in it could be lost.
fn plain_ways<C>(ui: &C, bus: &Bus)
where
    C: ComponentHandle + 'static,
    for<'a> crate::Modal<'a>: slint::Global<'a, C>,
{
    crate::modal::ways_out(ui, send(bus, DialogAction::Closed), || false);
}

fn send(bus: &Bus, action: DialogAction) -> impl Fn() + 'static {
    let bus = bus.clone();
    move || bus.send(UiEvent::Dialog(action.clone()))
}

fn taken(store: &Store, except: Option<usize>) -> Vec<String> {
    let names = store.entries.iter().enumerate().filter(|(index, _)| Some(*index) != except);
    names.map(|(_, entry)| common::text::fold(&entry.name)).collect()
}

/// 编辑's name field: what it shows, and the real name kept behind a masked one (`masked` is 直播模式 or the eye).
pub fn name_field(name: Option<&str>, masked: bool) -> (String, Option<String>) {
    match name {
        Some(name) if masked && !name.is_empty() => (crate::stream::masked_name(name), Some(name.to_string())),
        Some(name) => (name.to_string(), None),
        None => (String::new(), None),
    }
}

/// 添加 (with `tag` ticked) or 编辑 entry `edit`.
pub fn add_name(store: &Store, bus: &Bus, tag: &str, edit: Option<usize>) -> Result<Opened, PlatformError> {
    let ui = AddNameDialog::new()?;
    let catalog = store.tag_catalog();
    let entry = edit.and_then(|index| store.entries.get(index));
    let ticked = Rc::new(RefCell::new(match entry {
        Some(entry) => entry.tags.clone(),
        None if !tag.is_empty() => vec![tag.to_string()],
        None => Vec::new(),
    }));
    if let Some(entry) = entry {
        ui.set_heading("编辑".into());
        ui.set_allow_delete(true);
        ui.set_detail(entry.reason.as_str().into());
    }
    // 直播模式 (or the eye): the name shows masked and read-only until the eye at its end shows it.
    let (shown, hidden) = name_field(entry.map(|entry| entry.name.as_str()), crate::list::ops::names_hidden(store));
    ui.set_name(shown.into());
    ui.set_masked(hidden.is_some());
    let hidden = Rc::new(RefCell::new(hidden));
    let (weak, held) = (ui.as_weak(), hidden.clone());
    ui.on_reveal(move || {
        if let (Some(ui), Some(name)) = (weak.upgrade(), held.borrow_mut().take()) {
            ui.set_name(name.into());
            ui.set_masked(false);
        }
    });
    // The pills keep the order they opened in: a click lights one up where it stands.
    let order: Vec<String> = models::name_chips(&catalog, &ticked.borrow()).into_iter().map(|(tag, _)| tag).collect();
    ui.set_tag_lines(models::tag_lines(&models::chips_in(&order, &ticked.borrow()), NAME_TAG_ROOM));
    let (weak, held) = (ui.as_weak(), ticked.clone());
    ui.on_toggled(move |tag| {
        let mut on = held.borrow_mut();
        match on.iter().position(|t| t.as_str() == tag.as_str()) {
            Some(at) => drop(on.remove(at)),
            None => on.push(tag.to_string()),
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_tag_lines(models::tag_lines(&models::chips_in(&order, &on), NAME_TAG_ROOM));
        }
    });
    // A problem with the name shows on 保存; typing clears it.
    let weak = ui.as_weak();
    ui.on_name_edited(move |_typed| {
        if let Some(ui) = weak.upgrade() {
            ui.set_name_error("".into());
        }
    });
    let before = (hidden.borrow().clone().unwrap_or_else(|| ui.get_name().to_string()), ticked.borrow().clone(), ui.get_detail().to_string());
    let (weak_ways, held_ways, ticked_ways) = (ui.as_weak(), hidden.clone(), ticked.clone());
    let (weak, names, bus_save) = (ui.as_weak(), taken(store, edit), bus.clone());
    ui.on_save(move || {
        let Some(ui) = weak.upgrade() else { return };
        // Still masked: the real name is kept.
        let name = hidden.borrow().clone().unwrap_or_else(|| ui.get_name().to_string());
        let problem = models::name_problem(&name, &names);
        ui.set_name_error(problem.into());
        if problem.is_empty() {
            let tags = data::store::text::order_tags(&ticked.borrow(), &catalog);
            let action = DialogAction::SaveName { name, tags, detail: ui.get_detail().to_string() };
            bus_save.send(UiEvent::Dialog(action));
        }
    });
    ui.on_delete(send(bus, DialogAction::DeleteName));
    ui.on_closed(send(bus, DialogAction::Closed));
    // The name, the 标签 ticked or the 原因 not as they opened.
    crate::modal::ways_out(&ui, send(bus, DialogAction::Closed), move || {
        let Some(ui) = weak_ways.upgrade() else { return false };
        let name = held_ways.borrow().clone().unwrap_or_else(|| ui.get_name().to_string());
        (name, ticked_ways.borrow().clone(), ui.get_detail().to_string()) != before
    });
    let was = entry.map(|entry| entry.name.clone()).into_iter().collect();
    opened(ui, bus, About::Name(edit)).map(|opened| Opened { was, ..opened })
}

/// The suggestions for `records`, or None when there are none (import at once).
pub fn suggestions(store: &Store, records: &[Record]) -> Option<Vec<TagSuggestion>> {
    Some(suggest_tags_with(records, &store.tag_catalog(), &store.settings.game_words)).filter(|found| !found.is_empty())
}

/// The records with each 标签 that is on added to the rows it was suggested for.
pub fn with_tags(records: &[Record], suggestions: &[TagSuggestion], on: &[String]) -> Vec<Record> {
    let mut out = records.to_vec();
    for found in suggestions.iter().filter(|found| on.contains(&found.tag)) {
        for &row in &found.rows {
            if let Some(record) = out.get_mut(row) {
                if !record.1.contains(&found.tag) {
                    record.1.push(found.tag.clone());
                }
            }
        }
    }
    out
}

/// 确认导入: the suggested 标签, all on at first.
pub fn suggest(bus: &Bus, records: Vec<Record>, found: Vec<TagSuggestion>) -> Result<Opened, PlatformError> {
    let ui = TagSuggestDialog::new()?;
    let on = Rc::new(RefCell::new(found.iter().map(|s| s.tag.clone()).collect::<Vec<_>>()));
    let fill = {
        let (weak, on, records, found) = (ui.as_weak(), on.clone(), records.clone(), found.clone());
        move || {
            if let Some(ui) = weak.upgrade() {
                let on = on.borrow();
                ui.set_new_tags(models::suggestion_lines(&found, &on, false));
                ui.set_old_tags(models::suggestion_lines(&found, &on, true));
                ui.set_people(models::people_rows(&records, &found, &on));
            }
        }
    };
    fill();
    let held = on.clone();
    ui.on_toggled(move |tag| {
        {
            let mut on = held.borrow_mut();
            match on.iter().position(|t| t.as_str() == tag.as_str()) {
                Some(at) => drop(on.remove(at)),
                None => on.push(tag.to_string()),
            }
        }
        fill();
    });
    let (bus_import, rows, tags) = (bus.clone(), records.clone(), found.clone());
    ui.on_import(move || bus_import.send(UiEvent::Dialog(DialogAction::ImportWithTags(with_tags(&rows, &tags, &on.borrow())))));
    ui.on_back(send(bus, DialogAction::BackToPaste));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::Suggest(records, found))
}

/// The data crate's scenes as the dialogs hold them, and back.
pub fn from_store(scenes: &data::store::sounds::Scenes) -> crate::guestedit::Scenes {
    crate::guestedit::Scenes { keys: scenes.keys.clone(), random: scenes.random }
}

pub fn to_store(scenes: &crate::guestedit::Scenes) -> data::store::sounds::Scenes {
    data::store::sounds::Scenes { keys: scenes.keys.clone(), random: scenes.random }
}

fn people(store: &Store) -> Vec<Person> {
    let shown = |like: &data::store::Like| if like.nickname.is_empty() { like.name.clone() } else { like.nickname.clone() };
    store.likes.iter().map(|like| Person { name: like.name.clone(), shown: shown(like) }).collect()
}

/// 添加嘉宾 (None), 编辑嘉宾 (Some) or, with `me`, 我的场景 (the player's own scenes).
pub fn guest(store: &Store, bus: &Bus, index: Option<usize>, me: bool) -> Result<Opened, PlatformError> {
    let like = index.and_then(|index| store.likes.get(index));
    let fields = match (me, like) {
        (true, _) => GuestFields {
            name: store.settings.player_name.clone(),
            nickname: String::new(),
            reason: String::new(),
            scenes: from_store(&store.me),
            editing: true,
            me: true,
            ..GuestFields::default()
        },
        (false, Some(like)) => GuestFields {
            name: like.name.clone(),
            nickname: like.nickname.clone(),
            reason: like.reason.clone(),
            scenes: from_store(&like.scenes),
            editing: true,
            me: false,
            ..GuestFields::default()
        },
        _ => GuestFields::default(),
    };
    let folded = |name: &String| common::text::fold(name);
    let others = store.likes.iter().enumerate().filter(|(at, _)| Some(*at) != index);
    let fields = GuestFields {
        taken: others.map(|(_, like)| folded(&like.name)).collect(),
        blacklisted: store.entries.iter().map(|entry| folded(&entry.name)).collect(),
        ..fields
    };
    let ui = edit::guest(fields, bus.sender(UiEvent::GuestEdit))?;
    let weak = ui.as_weak();
    let natural = (ui.get_natural_width(), ui.get_natural_height());
    with_frame(opened_natural(ui, bus, if me { About::Me } else { About::Guest(index) }, natural), move |image| {
        if let Some(ui) = weak.upgrade() {
            ui.set_frame(image);
        }
    })
    .map(|opened| Opened { was: like.map(|like| like.name.clone()).into_iter().collect(), ..opened })
}

/// 添加组合 (None) or 编辑组合 (Some).
pub fn combo(store: &Store, bus: &Bus, index: Option<usize>) -> Result<Opened, PlatformError> {
    let held = index.and_then(|index| store.combos.get(index));
    // The other 组合 saved: the same 嘉宾 as one of them is refused.
    let others: Vec<Vec<String>> =
        store.combos.iter().enumerate().filter(|(at, _)| Some(*at) != index).map(|(_, c)| c.names.clone()).collect();
    let held = held.map(|c| (c.names.as_slice(), from_store(&c.scenes)));
    let ui = edit::combo_among(&people(store), held, &others, bus.sender(UiEvent::Combo))?;
    let weak = ui.as_weak();
    let natural = (ui.get_natural_width(), ui.get_natural_height());
    with_frame(opened_natural(ui, bus, About::Combo(index), natural), move |image| {
        if let Some(ui) = weak.upgrade() {
            ui.set_frame(image);
        }
    })
    .map(|opened| Opened { was: index.and_then(|index| store.combos.get(index)).map(|c| c.names.clone()).unwrap_or_default(), ..opened })
}

/// 场景管理 as the store has it for the 场景 `shown`: ♪ on every scene playing a
/// song of the player's that is still there, 默认 with its own tune's length (`assets`), the songs, the one chosen, the
/// 音量. The sound's part (what a ▶ started, 静音, a note) is the caller's.
pub fn manager_state(store: &Store, shown: &str, assets: &std::path::Path) -> ManagerState {
    let own_song = |key: &str| store.scene_sound(key).0.filter(|path| path.is_file());
    let has_default = sound::tunes::tune_file(shown).is_some();
    let default = if has_default {
        format!("默认 · {:.1} 秒", sound::tunes::tune_seconds(sound::tunes::tune_path(assets, shown).as_deref()))
    } else {
        "默认（无声）".to_string()
    };
    let songs = store.scene_songs(shown);
    let chosen = own_song(shown).and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()));
    ManagerState {
        shown: shown.to_string(),
        hotkey_scene: store.settings.quick_scene.clone(),
        hotkey: store.settings.effect_hotkey.clone(),
        own: crate::guestedit::SCENES.iter().map(|(key, _, _)| *key).filter(|key| own_song(key).is_some()).map(str::to_string).collect(),
        default,
        has_default,
        songs: songs.iter().map(song_label).collect(),
        chosen_song: chosen.and_then(|file| songs.iter().position(|song| song.file == file)).map_or(0, |at| at + 1),
        volume: store.scene_sound(shown).1 as i32,
        muted: store.settings.sound_muted,
        ..ManagerState::default()
    }
}

/// A song's row in 配乐: its name (its file's for one with none) and how long it plays.
fn song_label(song: &data::store::sounds::Song) -> String {
    let name = if song.name.is_empty() {
        std::path::Path::new(&song.file).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
    } else {
        song.name.clone()
    };
    format!("{name} · {:.1} 秒", song.length.unwrap_or(sound::level::CLIP_S))
}

/// 场景管理, on the 场景 the hotkey plays.
pub fn scenes(store: &Store, bus: &Bus, assets: &std::path::Path) -> Result<Opened, PlatformError> {
    let state = manager_state(store, crate::guestedit::shown(&store.settings.quick_scene), assets);
    let ui = edit::scene_manager(&state, bus.sender(UiEvent::Scenes))?;
    let weak = ui.as_weak();
    let natural = (ui.get_natural_width(), ui.get_natural_height());
    with_frame(opened_natural(ui, bus, About::Scenes, natural), move |image| {
        if let Some(ui) = weak.upgrade() {
            ui.set_frame(image);
        }
    })
}

/// The room for the words' pills in 游戏词 (480 px card less its 24 px sides, and 12 px for the scroll mark).
pub const GAME_WORD_ROOM: f32 = 420.0;

/// 游戏词 (黑名单 › 游戏词 › 管理, under the 标签 list): the player's own game words as pills, a box to add one; a click on a pill takes it
/// out. Each change goes to the store at once as SetGameWords; the dialog keeps its own copy to show.
pub fn game_words(store: &Store, bus: &Bus) -> Result<Opened, PlatformError> {
    let ui = GameWordsDialog::new()?;
    let words = Rc::new(RefCell::new(store.settings.game_words.clone()));
    let show = {
        let (weak, words) = (ui.as_weak(), words.clone());
        Rc::new(move || {
            if let Some(ui) = weak.upgrade() {
                let chips: Vec<(String, bool)> = words.borrow().iter().map(|w| (w.clone(), true)).collect();
                ui.set_word_lines(models::tag_lines(&chips, GAME_WORD_ROOM));
                ui.set_count(words.borrow().len() as i32);
            }
        })
    };
    show();
    let (weak, held, again, bus_add) = (ui.as_weak(), words.clone(), show.clone(), bus.clone());
    ui.on_add(move |typed| {
        let added = data::import::add_game_word(&mut held.borrow_mut(), &typed);
        if let Some(ui) = weak.upgrade() {
            ui.set_error(added.as_ref().err().copied().unwrap_or_default().into());
            if added.is_ok() {
                ui.set_text("".into());
            }
        }
        if added.is_ok() {
            again();
            bus_add.send(UiEvent::Dialog(DialogAction::SetGameWords(held.borrow().clone())));
        }
    });
    let (weak, held, again, bus_remove) = (ui.as_weak(), words, show, bus.clone());
    ui.on_remove(move |word| {
        let removed = data::import::remove_game_word(&mut held.borrow_mut(), &word);
        if removed {
            if let Some(ui) = weak.upgrade() {
                ui.set_error("".into());
            }
            again();
            bus_remove.send(UiEvent::Dialog(DialogAction::SetGameWords(held.borrow().clone())));
        }
    });
    ui.on_done(send(bus, DialogAction::Closed));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::GameWords)
}

/// 显示 › ⓘ: the two modes in pictures.
pub fn display_guide(bus: &Bus, dark: bool) -> Result<Opened, PlatformError> {
    let ui = PictureGuideDialog::new()?;
    ui.set_which("display".into());
    ui.set_dark_theme(dark);
    ui.on_done(send(bus, DialogAction::Closed));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::Info)
}

/// 直播模式 › ⓘ: a picture guide of one page, the same card as 显示's, laid over
/// the main window as every dialog is.
pub fn stream_guide(bus: &Bus, dark: bool) -> Result<Opened, PlatformError> {
    let ui = PictureGuideDialog::new()?;
    ui.set_which("stream".into());
    ui.set_dark_theme(dark);
    ui.on_done(send(bus, DialogAction::Closed));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::Info)
}

/// 欢迎使用: shown once on a new PC, after 使用声明 and 环境测试; `how` is how a check starts
/// in the mode the app is in.
pub fn guide(bus: &Bus, how: &str) -> Result<Opened, PlatformError> {
    let ui = GuideDialog::new()?;
    ui.set_how(how.into());
    ui.on_start(send(bus, DialogAction::Closed));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::Info)
}

thread_local! {
    static NOTES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A line for the app's log from a dialog (批量导入's timings), taken by [`take_notes`].
fn note(line: String) {
    NOTES.with(|notes| notes.borrow_mut().push(line));
}

/// What dialogs noted for the log since the last turn.
pub fn take_notes() -> Vec<String> {
    NOTES.with(|notes| std::mem::take(&mut *notes.borrow_mut()))
}

/// 环境测试's report, as FlowReportDialog fills it: how long a check takes here, two bars split by step, then why.
pub fn flow_report(bus: &Bus, test: &data::diag::FlowTest) -> Result<Opened, PlatformError> {
    let ui = FlowReportDialog::new()?;
    let (headline, bars, facts, causes) = flow_words(test);
    ui.set_headline(headline.into());
    ui.set_bars(slint::ModelRc::new(slint::VecModel::from(bars)));
    ui.set_facts(facts.into());
    ui.set_causes(causes.into());
    ui.on_export_log(send(bus, DialogAction::ExportLog));
    ui.on_done(send(bus, DialogAction::Closed));
    ui.on_closed(send(bus, DialogAction::Closed));
    plain_ways(&ui, bus);
    opened(ui, bus, About::Info)
}

/// FlowReportDialog's headline, bars, facts (only with a cause or a name misread) and causes.
pub fn flow_words(test: &data::diag::FlowTest) -> (String, Vec<crate::FlowBarData>, String, String) {
    let words = |key: &str| data::diag::STEPS.iter().find(|(k, _)| *k == key).map_or(key, |(_, w)| w).to_string();
    let step = |(key, seconds): &(String, f64)| (key.clone(), words(key), *seconds);
    let hotkey: Vec<models::Step> = test.hotkey().iter().map(step).collect();
    let mut auto = vec![("glance".to_string(), words("glance"), test.glance)];
    auto.extend(test.auto.iter().map(step));
    let scale = test.hotkey_total().max(test.auto_total());
    let bars = vec![models::flow_bar("手动检查（快捷键）", &hotkey, scale), models::flow_bar("自动检查", &auto, scale)];
    let causes = test.causes();
    let mut facts = vec![format!("识别用 {}", if test.device.starts_with("gpu") { "显卡" } else { "CPU" }), format!("屏幕 {}×{}", test.size.0, test.size.1)];
    if let Some(busy) = test.cpu_busy {
        facts.push(format!("CPU {busy:.0}%（本工具 {:.0}%）", test.cpu_own.unwrap_or(0.0)));
    }
    facts.push(format!("示例名字读对 {}/12", test.right));
    let facts = if !causes.is_empty() || test.right < 12 { facts.join(" · ") } else { String::new() };
    let causes = causes.iter().map(|cause| format!("· {cause}")).collect::<Vec<_>>().join("\n");
    (format!("检查一次约 {:.1} 秒，{}", test.hotkey_total(), test.verdict()), bars, facts, causes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_report_says_what_v101_says() {
        let run = |capture: f64| vec![("capture".to_string(), capture), ("find".to_string(), 0.05), ("read".to_string(), 0.07)];
        let test = data::diag::FlowTest {
            size: (1920, 1080),
            glance: 0.12,
            auto: vec![("find".into(), 0.05), ("read".into(), 0.07)],
            runs: vec![run(0.5), run(0.08), run(0.08)],
            right: 12,
            ..Default::default()
        };
        let (headline, bars, facts, causes) = flow_words(&test);
        assert_eq!(headline, "检查一次约 0.2 秒，正常");
        assert_eq!((bars[0].title.as_str(), bars[1].title.as_str()), ("手动检查（快捷键）", "自动检查"));
        assert_eq!((facts.as_str(), causes.as_str()), ("", ""), "nothing to explain: no facts, no causes");
        let misread = data::diag::FlowTest { right: 11, ..test };
        assert_eq!(flow_words(&misread).2, "识别用 CPU · 屏幕 1920×1080 · 示例名字读对 11/12");
    }

    #[test]
    fn edit_masks_the_name_on_stream_and_keeps_the_real_one() {
        // 编辑 in 直播模式 showed the 黑名单 name in full, on stream.
        assert_eq!(name_field(Some("示例坏人"), true), ("示***".to_string(), Some("示例坏人".to_string())));
        assert_eq!(name_field(Some("示例坏人"), false), ("示例坏人".to_string(), None));
        assert_eq!(name_field(None, true), (String::new(), None), "添加 starts empty");
    }

    /// 添加嘉宾 at 150 % over a 900 x 560 main window at (49, 83): a 612-tall card is 918 pixels, so the dialog grows
    /// evenly past the main window's 840 and keeps its 添加 in view; at 100 % or over a big main window it covers it.
    #[test]
    fn a_tall_card_grows_the_dialog_past_the_main_window() {
        let host = (49, 83, 1350, 840);
        assert_eq!(natural_px((820.0, 612.0), 1.5), (1230, 918));
        assert_eq!(cover(host, natural_px((820.0, 612.0), 1.5), Some((0, 0, 1920, 1020))), (49, 44, 1350, 918));
        assert_eq!(cover((10, 20, 900, 560), natural_px((820.0, 612.0), 1.0), None), (10, -6, 900, 612));
        assert_eq!(cover((10, 20, 1600, 900), natural_px((820.0, 612.0), 1.0), None), (10, 20, 1600, 900), "covers a big one");
        // The tallest card USABLE allows (672 with its margins) stays inside the 1020-tall work area, not above it.
        assert_eq!(cover(host, natural_px((820.0, 672.0), 1.5), Some((0, 0, 1920, 1020))), (49, 0, 1350, 1008));
        assert_eq!(cover((49, 300, 1350, 840), (1350, 1008), Some((0, 0, 1920, 1020))), (49, 12, 1350, 1008), "moved up");
    }
}
