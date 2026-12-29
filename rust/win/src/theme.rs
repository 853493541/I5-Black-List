//! 主题 跟随系统: whether Windows apps are set to dark.

/// Whether Windows apps are set to dark (AppsUseLightTheme = 0). Light when it cannot be read.
#[cfg(windows)]
pub fn system_is_dark() -> bool {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    windows_registry::CURRENT_USER.open(KEY).and_then(|key| key.get_u32("AppsUseLightTheme")).is_ok_and(|light| light == 0)
}

/// Elsewhere, light.
#[cfg(not(windows))]
pub fn system_is_dark() -> bool {
    false
}
