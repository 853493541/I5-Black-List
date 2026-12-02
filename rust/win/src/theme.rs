//! 主题 跟随系统: whether Windows apps are set to dark (ui_theme.system_is_dark, wants_dark).

/// 主题 as 设置 has it ("light", "dark" or "system"), with `system_dark` asked only for "system".
pub fn wants_dark(appearance: &str, system_dark: impl FnOnce() -> bool) -> bool {
    appearance == "dark" || (appearance == "system" && system_dark())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_windows_and_the_others_are_fixed() {
        assert!(wants_dark("system", || true));
        assert!(!wants_dark("system", || false));
        assert!(wants_dark("dark", || false));
        assert!(!wants_dark("light", || true));
    }
}
