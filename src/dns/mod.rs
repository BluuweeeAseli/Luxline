// Secure DNS: a local proxy that looks names up with DNS-over-HTTPS
mod wire;

use crate::data::settings;
use gtk::glib;
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, TcpListener, TcpStream, ToSocketAddrs},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use wire::{addresses, question};

const TIMEOUT: Duration = Duration::from_secs(8);
const CACHE_TIME: Duration = Duration::from_secs(60);

// DNS-over-HTTPS address of the chosen provider; None = use the system DNS
pub fn server() -> Option<String> {
    let url = match settings::get("dns", "off").as_str() {
        "cloudflare" => "https://cloudflare-dns.com/dns-query".into(),
        "google" => "https://dns.google/dns-query".into(),
        "cleanbrowsing" => "https://doh.cleanbrowsing.org/doh/family-filter/".into(),
        "nextdns" => "https://dns.nextdns.io".into(),
        "opendns" => "https://doh.opendns.com/dns-query".into(),
        "custom" => settings::get("dns_custom", ""),
        _ => return None,
    };
    url.starts_with("https://").then_some(url)
}

type Cache = Mutex<HashMap<String, (Instant, Vec<IpAddr>)>>;

fn resolve(host: &str) -> io::Result<Vec<IpAddr>> {
    if let Ok(ip) = host.parse() {
        return Ok(vec![ip]);
    }
    let system = || Ok((host, 0).to_socket_addrs()?.map(|a| a.ip()).collect());
    // Local names only exist in the system DNS
    if host == "localhost" || host.ends_with(".local") || !host.contains('.') {
        return system();
    }
    let Some(server) = server() else {
        return system();
    };

    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = format!("{server} {host}");
    if let Some((time, ips)) = cache.lock().ok().and_then(|c| c.get(&key).cloned())
        && time.elapsed() < CACHE_TIME
    {
        return Ok(ips);
    }
    // 1 = IPv4, 28 = IPv6
    for kind in [1, 28] {
        let answer = ureq::post(&server)
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .config()
            .timeout_global(Some(TIMEOUT))
            .build()
            .send(&question(host, kind)[..])
            .and_then(|mut r| r.body_mut().read_to_vec())
            .map_err(|e| {
                log::warn!("Secure DNS lookup failed: {e}");
                io::Error::other(e)
            })?;
        let ips = addresses(&answer).unwrap_or_default();
        if !ips.is_empty() {
            if let Ok(mut c) = cache.lock() {
                c.insert(key, (Instant::now(), ips.clone()));
            }
            return Ok(ips);
        }
    }
    Err(io::Error::other("no address found"))
}

fn connect(address: &str, default_port: u16) -> io::Result<TcpStream> {
    let (host, port) = match address.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, p.parse().unwrap_or(default_port)),
        _ => (address, default_port),
    };
    let mut last = io::Error::other("no address");
    for ip in resolve(host.trim_matches(['[', ']']))? {
        match TcpStream::connect_timeout(&(ip, port).into(), TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

// Copy data in both directions
fn pipe(a: TcpStream, b: TcpStream) -> io::Result<()> {
    let (mut from, mut to) = (a.try_clone()?, b.try_clone()?);
    std::thread::spawn(move || {
        let _ = io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
    });
    let (mut from, mut to) = (b, a);
    let _ = io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Write);
    Ok(())
}

const DENIED: &[u8] = b"HTTP/1.1 407 Proxy Authentication Required\r\n\
    Proxy-Authenticate: Basic realm=\"luxline\"\r\n\
    Content-Length: 0\r\nConnection: close\r\n\r\n";

// True when the request carries the password of this run
fn authorized(headers: &str, expected: &str) -> bool {
    headers.split("\r\n").any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            name.eq_ignore_ascii_case("proxy-authorization") && value.trim() == expected
        })
    })
}

// Headers passed on to the website, without the ones meant for the proxy
fn forwarded(headers: &str) -> String {
    headers
        .split("\r\n")
        .filter(|line| {
            let line = line.to_ascii_lowercase();
            !line.is_empty()
                && !line.starts_with("connection:")
                && !line.starts_with("proxy-connection:")
                && !line.starts_with("proxy-authorization:")
        })
        .map(|line| format!("{line}\r\n"))
        .collect()
}

fn handle(mut client: TcpStream, expected: &str) -> io::Result<()> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && head.len() < 64 * 1024 {
        client.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    let (first, headers) = head.split_once("\r\n").unwrap_or_default();
    let parts: Vec<&str> = first.split(' ').collect();
    let [method, target, version] = parts[..] else {
        return Err(io::Error::other("bad request"));
    };
    // Other programs and users on this computer must not use the proxy
    if !authorized(headers, expected) {
        return client.write_all(DENIED);
    }

    if method == "CONNECT" {
        let server = connect(target, 443)?;
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
        return pipe(client, server);
    }
    // Plain HTTP
    let rest = target
        .strip_prefix("http://")
        .ok_or_else(|| io::Error::other("bad address"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut server = connect(host, 80)?;
    let kept = forwarded(headers);
    write!(
        server,
        "{method} /{path} {version}\r\n{kept}Connection: close\r\n\r\n"
    )?;
    pipe(client, server)
}

// A new random password for every run
fn new_password() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn start_proxy() -> io::Result<(u16, String)> {
    let password = new_password()?;
    let expected = format!(
        "Basic {}",
        glib::base64_encode(format!("luxline:{password}").as_bytes())
    );
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let expected = expected.clone();
            std::thread::spawn(move || {
                if let Err(e) = handle(client, &expected) {
                    log::debug!("Secure DNS connection failed: {e}");
                }
            });
        }
    });
    Ok((port, password))
}

// Port and password of the local proxy, started on first use
pub fn proxy() -> Option<(u16, &'static str)> {
    static PROXY: OnceLock<Option<(u16, String)>> = OnceLock::new();
    PROXY
        .get_or_init(|| {
            start_proxy()
                .map_err(|e| log::error!("Failed to start Secure DNS: {e}"))
                .ok()
        })
        .as_ref()
        .map(|(port, password)| (*port, password.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_is_accepted() {
        let headers = "Host: a.test\r\nProxy-Authorization: Basic abc\r\n";
        assert!(authorized(headers, "Basic abc"));
        assert!(!authorized(headers, "Basic abd"));
        assert!(!authorized("Host: a.test\r\n", "Basic abc"));
    }

    #[test]
    fn the_password_is_not_sent_to_websites() {
        let kept =
            forwarded("Host: a.test\r\nProxy-Authorization: Basic abc\r\nConnection: x\r\n\r\n");
        assert_eq!(kept, "Host: a.test\r\n");
    }
}
