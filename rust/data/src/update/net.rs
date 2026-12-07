//! The real `Http` (updater.py's requests session): ureq over rustls, the app's User-Agent and timeouts.

use std::io::Read as _;
use std::time::Duration;

use super::fetch::{Http, HttpError, Response};

/// updater.TIMEOUT: 5 s to connect, 15 s between bytes.
pub const CONNECT: Duration = Duration::from_secs(5);
pub const BETWEEN_BYTES: Duration = Duration::from_secs(15);
/// The body is read this much at a time.
pub const CHUNK: usize = 64 * 1024;

pub struct Net {
    agent: ureq::Agent,
    /// Straight to the server, for the hosts the proxy is not to be used for; None without a proxy.
    direct: Option<(ureq::Agent, Bypass)>,
}

/// Where the proxy is not used (requests' should_bypass_proxies): NO_PROXY, and with Windows' own proxy the list
/// Internet Settings keep beside it (ProxyOverride, urllib's proxy_bypass_registry).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bypass {
    pub no_proxy: Option<String>,
    pub system: Option<String>,
}

impl Net {
    /// A session saying it is `BlackListDetect/<version>`, straight to the server.
    pub fn new(version: &str) -> Net {
        Net::built(version, None, Bypass::default())
    }

    /// As requests does on Windows (urllib.getproxies): the proxy the environment names (HTTPS_PROXY, ALL_PROXY,
    /// HTTP_PROXY), else `system`, Windows' own proxy (Internet Settings: Clash, v2rayN or a company's), else none.
    /// Hosts NO_PROXY names go straight to the server, and with Windows' proxy those `system_bypass` names too.
    pub fn with_proxy(version: &str, system: Option<&str>, system_bypass: Option<&str>) -> Net {
        let get = |name: &str| std::env::var(name).ok();
        let from_env = env_proxy(&get);
        let bypass = Bypass {
            no_proxy: first_set(&get, &["NO_PROXY", "no_proxy"]),
            system: from_env.is_none().then(|| system_bypass.map(str::to_string)).flatten(),
        };
        Net::built(version, from_env.or_else(|| system.map(str::to_string)).as_deref(), bypass)
    }

    fn built(version: &str, proxy: Option<&str>, bypass: Bypass) -> Net {
        let builder = || {
            ureq::AgentBuilder::new()
                .timeout_connect(CONNECT)
                .timeout_read(BETWEEN_BYTES)
                .user_agent(&format!("BlackListDetect/{version}"))
        };
        match proxy.and_then(|address| ureq::Proxy::new(address).ok()) {
            Some(proxy) => Net { agent: builder().proxy(proxy).build(), direct: Some((builder().build(), bypass)) },
            None => Net { agent: builder().build(), direct: None },
        }
    }

    /// The agent for url: straight to the server when a bypass list names its host, else through the proxy if any.
    fn agent_for(&self, url: &str) -> &ureq::Agent {
        match &self.direct {
            Some((direct, bypass)) if bypass.skips(url) => direct,
            _ => &self.agent,
        }
    }

    /// The answer, a status of 400 or more included; Err only when no answer came.
    fn answer(&self, url: &str) -> Result<ureq::Response, HttpError> {
        match self.agent_for(url).get(url).call() {
            Ok(response) | Err(ureq::Error::Status(_, response)) => Ok(response),
            Err(error) => Err(HttpError(error.to_string())),
        }
    }
}

/// The variables requests reads a proxy for an https address from, in its order.
const PROXY_VARS: [&str; 6] = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"];

/// The first of names set to something other than blanks, trimmed.
fn first_set(get: &impl Fn(&str) -> Option<String>, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| get(name).map(|value| value.trim().to_string()).filter(|value| !value.is_empty()))
}

fn env_proxy(get: &impl Fn(&str) -> Option<String>) -> Option<String> {
    first_set(get, &PROXY_VARS)
}

/// The proxy for the update's https addresses: the environment's first, else Windows' own.
#[cfg(test)]
fn chosen_proxy(get: impl Fn(&str) -> Option<String>, system: Option<&str>) -> Option<String> {
    env_proxy(&get).or_else(|| system.map(str::to_string))
}

impl Bypass {
    /// Whether url goes straight to its server.
    pub fn skips(&self, url: &str) -> bool {
        let Some((host, port)) = host_of(url) else { return false };
        self.no_proxy.as_deref().is_some_and(|list| no_proxy_names(list, &host, port))
            || self.system.as_deref().is_some_and(|list| override_names(list, &host))
    }
}

/// url's host in lower case, without brackets, and its port if it names one.
fn host_of(url: &str) -> Option<(String, Option<u16>)> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let (host, port) = match authority.strip_prefix('[') {
        Some(inner) => {
            let (host, after) = inner.split_once(']')?;
            (host, after.strip_prefix(':'))
        }
        None => match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    (!host.is_empty()).then(|| (host.to_ascii_lowercase(), port.and_then(|port| port.parse().ok())))
}

/// NO_PROXY as requests reads it: names split by commas; `*` is every host; `example.com` (or `.example.com`,
/// `*.example.com`) is that host and every host under it; `host:port` only on that port; an IPv4 range like
/// `10.0.0.0/8` the addresses in it.
fn no_proxy_names(list: &str, host: &str, port: Option<u16>) -> bool {
    list.split(',').map(|name| name.trim().to_ascii_lowercase()).filter(|name| !name.is_empty()).any(|name| {
        if name == "*" {
            return true;
        }
        if let (Some((net, bits)), Ok(address)) = (name.split_once('/'), host.parse::<std::net::Ipv4Addr>()) {
            return match (net.parse::<std::net::Ipv4Addr>(), bits.parse::<u32>()) {
                (Ok(net), Ok(bits)) if bits <= 32 => {
                    let mask = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
                    u32::from(address) & mask == u32::from(net) & mask
                }
                _ => false,
            };
        }
        let (name, want_port) = match name.rsplit_once(':') {
            Some((name, wanted)) if !name.contains(':') => match wanted.parse::<u16>() {
                Ok(wanted) => (name.to_string(), Some(wanted)),
                Err(_) => return false,
            },
            _ => (name.clone(), None),
        };
        let name = name.trim_start_matches('*').trim_start_matches('.');
        !name.is_empty()
            && (host == name || host.ends_with(&format!(".{name}")))
            && want_port.is_none_or(|wanted| port == Some(wanted))
    })
}

/// Internet Settings' ProxyOverride as urllib reads it: names split by semicolons, `*` and `?` as wildcards, case
/// ignored, and `<local>` for every host without a dot.
fn override_names(list: &str, host: &str) -> bool {
    list.split(';').map(|name| name.trim().to_ascii_lowercase()).filter(|name| !name.is_empty()).any(|name| {
        if name == "<local>" {
            return !host.contains('.');
        }
        wildcard(name.as_bytes(), host.as_bytes())
    })
}

fn wildcard(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|skip| wildcard(rest, &text[skip..])),
        Some((&want, rest)) => text.split_first().is_some_and(|(&got, after)| (want == b'?' || want == got) && wildcard(rest, after)),
    }
}

/// Windows' proxy from Internet Settings (`ProxyEnable`, `ProxyServer`) as an address ureq takes, as urllib's
/// getproxies_registry reads it: "host:port" for every protocol, or "http=host:port;https=host:port", where the
/// https one is used for the update's https addresses. None when it is off, empty, or only SOCKS.
pub fn system_proxy(enabled: bool, server: &str) -> Option<String> {
    if !enabled {
        return None;
    }
    let server = server.trim();
    let address = if server.contains('=') {
        let named = |want: &str| {
            server.split(';').find_map(|part| {
                let (protocol, address) = part.split_once('=')?;
                (protocol.trim().eq_ignore_ascii_case(want) && !address.trim().is_empty()).then(|| address.trim())
            })
        };
        named("https").or_else(|| named("http"))?
    } else {
        server.split(';').next().unwrap_or_default().trim()
    };
    if address.is_empty() {
        return None;
    }
    Some(if address.contains("://") { address.to_string() } else { format!("http://{address}") })
}

impl Http for Net {
    fn get(&mut self, url: &str) -> Result<Response, HttpError> {
        let response = self.answer(url)?;
        let status = response.status();
        let mut body = Vec::new();
        response.into_reader().read_to_end(&mut body).map_err(|error| HttpError(error.to_string()))?;
        Ok(Response { status, body })
    }

    fn stream(&mut self, url: &str, chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), HttpError> {
        let response = self.answer(url)?;
        if response.status() >= 400 {
            return Err(HttpError(response.status().to_string()));
        }
        let mut reader = response.into_reader();
        let mut buffer = vec![0u8; CHUNK];
        loop {
            let got = reader.read(&mut buffer).map_err(|error| HttpError(error.to_string()))?;
            if got == 0 || !chunk(&buffer[..got]) {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_server_is_an_error_not_an_answer() {
        // Port 9 on this machine: refused at once, offline.
        let mut net = Net::new("1.0.0");
        assert!(net.get("http://127.0.0.1:9/version.json").is_err());
        assert!(net.stream("http://127.0.0.1:9/a.zip", &mut |_| true).is_err());
    }

    #[test]
    fn windows_proxy_setting_reads_as_requests_reads_it() {
        assert_eq!(system_proxy(true, "127.0.0.1:7890").as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(system_proxy(true, "http=10.0.0.1:8080;https=10.0.0.1:8443").as_deref(), Some("http://10.0.0.1:8443"));
        assert_eq!(system_proxy(true, "http=10.0.0.1:8080").as_deref(), Some("http://10.0.0.1:8080"));
        assert_eq!(system_proxy(true, "socks=127.0.0.1:1080"), None);
        assert_eq!(system_proxy(false, "127.0.0.1:7890"), None);
        assert_eq!(system_proxy(true, " "), None);
    }

    #[test]
    fn no_proxy_names_hosts_as_requests_reads_them() {
        let skips = |list: &str, url: &str| Bypass { no_proxy: Some(list.into()), system: None }.skips(url);
        assert!(skips("github.com", "https://github.com/a/b"));
        assert!(skips("github.com", "https://objects.GitHub.com/x"));
        assert!(skips(" .github.com", "https://api.github.com"));
        assert!(skips("*.github.com", "https://api.github.com"));
        assert!(!skips("github.com", "https://notgithub.com/x"));
        assert!(skips("localhost, *", "https://example.com"));
        assert!(skips("10.0.0.0/8", "http://10.2.3.4:8765/v.json"));
        assert!(!skips("10.0.0.0/8", "http://11.2.3.4/v.json"));
        assert!(skips("example.com:8443", "https://example.com:8443/"));
        assert!(!skips("example.com:8443", "https://example.com/"));
        assert!(skips("::1", "http://[::1]:80/"));
        assert!(!skips("", "https://github.com"));
    }

    #[test]
    fn windows_bypass_list_names_hosts_as_urllib_reads_it() {
        let skips = |list: &str, url: &str| Bypass { no_proxy: None, system: Some(list.into()) }.skips(url);
        let list = "localhost;127.*;*.corp.example;<local>";
        assert!(skips(list, "http://127.0.0.1:8765/v.json"));
        assert!(skips(list, "https://files.CORP.example/a.zip"));
        assert!(skips(list, "http://intranet/v.json"));
        assert!(!skips(list, "https://github.com/a"));
        assert!(skips("gh?proxy.com", "https://ghxproxy.com/"));
    }

    /// A proxy that is not there (port 9 refuses at once) and a server on this PC: a host the bypass lists name
    /// goes straight to it, every other host still through the proxy (requests' should_bypass_proxies).
    #[test]
    fn a_host_the_bypass_list_names_goes_straight_to_its_server() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/version.json", server.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for stream in server.incoming().take(2).flatten() {
                let mut stream = stream;
                let mut request = [0u8; 2048];
                let _ = std::io::Read::read(&mut stream, &mut request);
                let _ = std::io::Write::write_all(&mut stream, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        let proxy = Some("http://127.0.0.1:9");
        let mut through = Net::built("2.0.0", proxy, Bypass::default());
        assert!(through.get(&url).is_err(), "without a bypass it goes to the proxy, which is not there");
        let mut env = Net::built("2.0.0", proxy, Bypass { no_proxy: Some("127.0.0.1".into()), system: None });
        assert_eq!(env.get(&url).unwrap().body, b"ok");
        let mut windows = Net::built("2.0.0", proxy, Bypass { no_proxy: None, system: Some("127.*;<local>".into()) });
        assert_eq!(windows.get(&url).unwrap().body, b"ok");
    }

    #[test]
    fn the_environment_names_the_proxy_before_windows_does() {
        let env = |name: &str| (name == "HTTPS_PROXY").then(|| "http://10.1.1.1:3128".to_string());
        assert_eq!(chosen_proxy(env, Some("http://127.0.0.1:7890")).as_deref(), Some("http://10.1.1.1:3128"));
        assert_eq!(chosen_proxy(|_| None, Some("http://127.0.0.1:7890")).as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(chosen_proxy(|_| Some(" ".into()), None), None);
    }

    #[test]
    fn the_update_check_goes_through_windows_proxy() {
        use std::io::{Read as _, Write as _};
        // A proxy on this machine that answers every request with a version file and keeps what it was asked.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![0u8; 4096];
            let got = stream.read(&mut request).unwrap();
            let body = b"{\"version\": \"v2.0.1\"}";
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
            String::from_utf8_lossy(&request[..got]).to_string()
        });
        let proxy = system_proxy(true, &format!("127.0.0.1:{port}")).unwrap();
        let mut net = Net::built("2.0.0", Some(&proxy), Bypass::default());
        let answer = net.get("http://updates.invalid/version.json").expect("answered through the proxy");
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, b"{\"version\": \"v2.0.1\"}");
        let request = asked.join().unwrap();
        assert!(request.starts_with("GET http://updates.invalid/version.json"), "{request}");
        assert!(request.contains("BlackListDetect/2.0.0"), "{request}");
    }
}
