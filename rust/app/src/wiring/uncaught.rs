//! A panic nobody catches, on a thread of the app's own, is said in the header's pill as 出了点问题
//! (the error and its trace are in the log; the player sees only that something failed). A panic that
//! code here catches and answers itself (a check's 检查失败, the models that would not load) is not one.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the pill says.
pub const SAID: &str = "出了点问题，重新打开试试";
/// Its tip: what to do when that does not help.
pub const TIP: &str = "出了点问题，重新打开试试；还不行就导出日志";

static SEEN: AtomicBool = AtomicBool::new(false);

thread_local! {
    static CATCHING: Cell<u32> = const { Cell::new(0) };
}

/// catch_unwind, with the panic under it known to be answered (the panic hook leaves it out of the pill).
pub fn catching<R>(run: impl FnOnce() -> R + std::panic::UnwindSafe) -> std::thread::Result<R> {
    CATCHING.with(|depth| depth.set(depth.get() + 1));
    let ran = std::panic::catch_unwind(run);
    CATCHING.with(|depth| depth.set(depth.get() - 1));
    ran
}

/// Drops what was made on the GPU: wgpu panics there when the chip was lost or hangs (its queue waits for the last frame).
pub fn let_go<T>(made: T) {
    let _ = catching(std::panic::AssertUnwindSafe(|| drop(made)));
}

/// From the panic hook: a panic on this thread, outside [`catching`].
pub fn note() {
    if CATCHING.with(Cell::get) == 0 {
        SEEN.store(true, Ordering::SeqCst);
    }
}

/// Whether one was noted since the last call (the window's timer puts it in the pill).
pub fn take() -> bool {
    SEEN.swap(false, Ordering::SeqCst)
}

/// The pill's problem for it.
pub fn problem() -> super::flow::Problem {
    super::flow::Problem { label: SAID.into(), tip: TIP.into(), raw: SAID.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_nobody_catches_is_said_and_one_caught_is_not() {
        // note() is what the app's panic hook calls (main.rs log_panics).
        take();
        assert!(catching(|| {
            note();
            panic!("answered");
        })
        .is_err());
        assert!(!take(), "caught and answered: not 出了点问题");
        note();
        assert!(take(), "uncaught: 出了点问题");
        assert!(!take(), "said once");
        assert_eq!(problem().label, "出了点问题，重新打开试试");
        assert_eq!(problem().tip, "出了点问题，重新打开试试；还不行就导出日志");
    }
}
