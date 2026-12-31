use super::Browser;
use crate::settings;
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, TcpListener, TcpStream, ToSocketAddrs},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use gtk::glib::prelude::ObjectExt;
use webkit2gtk::{
    NetworkProxyMode, NetworkProxySettings, WebContextExt, WebViewExt, WebsiteDataManagerExt,
};

const TIMEOUT: Duration = Duration::from_secs(8);
const CACHE_TIME: Duration = Duration::from_secs(60);

// DNS-over-HTTPS address of the chosen provider; None = use the system DNS
fn server() -> Option<String> {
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

// Standard DNS question (RFC 1035)
fn question(host: &str, kind: u8) -> Vec<u8> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.').filter(|l| !l.is_empty()) {
        q.push(label.len().min(63) as u8);
        q.extend(label.bytes().take(63));
    }
    q.extend([0, 0, kind, 0, 1]);
    q
}

fn skip_name(data: &[u8], mut i: usize) -> Option<usize> {
    loop {
        match *data.get(i)? {
            0 => return Some(i + 1),
            n if n >= 0xC0 => return Some(i + 2),
            n => i += 1 + n as usize,
        }
    }
}

// IP addresses in a DNS answer
fn addresses(data: &[u8]) -> Option<Vec<IpAddr>> {
    let count = |i: usize| Some(u16::from_be_bytes([*data.get(i)?, *data.get(i + 1)?]) as usize);
    let mut i = 12;
    for _ in 0..count(4)? {
        i = skip_name(data, i)? + 4;
    }
    let mut found = Vec::new();
    for _ in 0..count(6)? {
        i = skip_name(data, i)?;
        let (kind, length) = (count(i)?, count(i + 8)?);
        let value = data.get(i + 10..i + 10 + length)?;
        if let (1, Ok(v4)) = (kind, <[u8; 4]>::try_from(value)) {
            found.push(IpAddr::from(v4));
        } else if let (28, Ok(v6)) = (kind, <[u8; 16]>::try_from(value)) {
            found.push(IpAddr::from(v6));
        }
        i += 10 + length;
    }
    Some(found)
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
    let Some(server) = server() else { return system() };

    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = format!("{server} {host}");
    if let Some((time, ips)) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        if time.elapsed() < CACHE_TIME {
            return Ok(ips);
        }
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
            .map_err(io::Error::other)?;
        let ips = addresses(&answer).unwrap_or_default();
        if !ips.is_empty() {
            if let Ok(mut c) = cache.lock() {
                c.insert(key, (Instant::now(), ips.clone()));
            }
            return Ok(ips);
        }
    }
    Err(io::Error::other(format!("no address for {host}")))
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

fn handle(mut client: TcpStream) -> io::Result<()> {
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

    if method == "CONNECT" {
        let server = connect(target, 443)?;
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
        return pipe(client, server);
    }
    // Plain HTTP
    let rest = target.strip_prefix("http://").ok_or_else(|| io::Error::other("bad address"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut server = connect(host, 80)?;
    let kept: String = headers
        .split("\r\n")
        .filter(|l| {
            let l = l.to_ascii_lowercase();
            !l.is_empty() && !l.starts_with("connection:") && !l.starts_with("proxy-connection:")
        })
        .map(|l| format!("{l}\r\n"))
        .collect();
    write!(server, "{method} /{path} {version}\r\n{kept}Connection: close\r\n\r\n")?;
    pipe(client, server)
}

fn proxy_port() -> Option<u16> {
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    *PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for client in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    if let Err(e) = handle(client) {
                        eprintln!("Secure DNS: {e}");
                    }
                });
            }
        });
        Some(port)
    })
}

impl Browser {
    pub(super) fn apply_dns(&self, engine: &webkit2gtk::WebView) {
        let Some(data) = engine.context().and_then(|c| c.website_data_manager()) else { return };
        let port = server().and_then(|_| proxy_port());
        // Setting the proxy again cuts every open connection, downloads included,
        // and this runs after each page load: only touch it when it changes
        const APPLIED: &str = "luxline-proxy-port";
        // SAFETY: this key is only ever stored with the type Option<u16>
        let applied = unsafe { data.data::<Option<u16>>(APPLIED).map(|p| *p.as_ref()) };
        if applied.unwrap_or(None) == port {
            return;
        }
        unsafe { data.set_data(APPLIED, port) };
        match port {
            Some(port) => {
                let url = format!("http://127.0.0.1:{port}");
                let mut proxy = NetworkProxySettings::new(Some(&url), &[]);
                data.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
            }
            None => data.set_network_proxy_settings(NetworkProxyMode::Default, None),
        }
    }
}
