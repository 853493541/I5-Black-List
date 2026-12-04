//! Windows' own proxy, as Internet Settings keep it (what Clash, v2rayN or a company set as the system proxy).

/// `ProxyEnable` and `ProxyServer` of HKCU\\…\\Internet Settings, for data::update::net::system_proxy.
pub fn internet_settings() -> (bool, String) {
    let Ok(key) = windows_registry::CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings") else {
        return (false, String::new());
    };
    let enabled = key.get_u32("ProxyEnable").is_ok_and(|on| on != 0);
    (enabled, key.get_string("ProxyServer").unwrap_or_default())
}
