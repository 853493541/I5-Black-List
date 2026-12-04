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
}

impl Net {
    /// A session saying it is `BlackListDetect/<version>`, straight to the server.
    pub fn new(version: &str) -> Net {
        Net::built(version, None)
    }

    /// As requests does on Windows (urllib.getproxies): the proxy the environment names (HTTPS_PROXY, ALL_PROXY,
    /// HTTP_PROXY), else `system`, Windows' own proxy (Internet Settings: Clash, v2rayN or a company's), else none.
    pub fn with_proxy(version: &str, system: Option<&str>) -> Net {
        Net::built(version, chosen_proxy(|name| std::env::var(name).ok(), system).as_deref())
    }

    fn built(version: &str, proxy: Option<&str>) -> Net {
        let mut builder = ureq::AgentBuilder::new()
            .timeout_connect(CONNECT)
            .timeout_read(BETWEEN_BYTES)
            .user_agent(&format!("BlackListDetect/{version}"));
        if let Some(proxy) = proxy.and_then(|address| ureq::Proxy::new(address).ok()) {
            builder = builder.proxy(proxy);
        }
        Net { agent: builder.build() }
    }

    /// The answer, a status of 400 or more included; Err only when no answer came.
    fn answer(&self, url: &str) -> Result<ureq::Response, HttpError> {
        match self.agent.get(url).call() {
            Ok(response) | Err(ureq::Error::Status(_, response)) => Ok(response),
            Err(error) => Err(HttpError(error.to_string())),
        }
    }
}

/// The variables requests reads a proxy for an https address from, in its order.
const PROXY_VARS: [&str; 6] = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"];

/// The proxy for the update's https addresses: the environment's first, else Windows' own.
fn chosen_proxy(get: impl Fn(&str) -> Option<String>, system: Option<&str>) -> Option<String> {
    PROXY_VARS
        .iter()
        .find_map(|name| get(name).map(|value| value.trim().to_string()).filter(|value| !value.is_empty()))
        .or_else(|| system.map(str::to_string))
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
        let mut net = Net::built("2.0.0", Some(&proxy));
        let answer = net.get("http://updates.invalid/version.json").expect("answered through the proxy");
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, b"{\"version\": \"v2.0.1\"}");
        let request = asked.join().unwrap();
        assert!(request.starts_with("GET http://updates.invalid/version.json"), "{request}");
        assert!(request.contains("BlackListDetect/2.0.0"), "{request}");
    }
}
