use std::net::Ipv4Addr;

// Turn what the user typed into an address that can be opened
pub fn normalize_url(text: &str, search: &str) -> String {
    let text = text.trim();
    if text.contains("://") || text == "about:blank" {
        text.to_string()
    } else if text.contains('.') && !text.contains(' ') {
        format!("https://{text}")
    } else {
        let query = text
            .replace('%', "%25")
            .replace('&', "%26")
            .replace('#', "%23")
            .replace('+', "%2B")
            .replace(' ', "+");
        format!("{search}{query}")
    }
}

// Shorter address for display: hide "https://", "www." and a lone trailing "/"
pub fn display_url(url: &str) -> &str {
    let Some(rest) = url.strip_prefix("https://") else {
        return url;
    };
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    match rest.find('/') {
        Some(i) if i == rest.len() - 1 => &rest[..i],
        _ => rest,
    }
}

// "host:port" part of an address; empty when there is none
pub fn host_of(url: &str) -> &str {
    let rest = url.split("://").nth(1).unwrap_or("");
    rest.split(['/', '?', '#']).next().unwrap_or("")
}

// Name under which the Shields settings of a web page are saved
pub fn site_of(url: &str) -> &str {
    if !url.starts_with("http") {
        return "";
    }
    let host = host_of(url);
    host.strip_prefix("www.").unwrap_or(host)
}

// Devices on this computer or network rarely have certificates
pub fn is_local(host: &str) -> bool {
    let name = host.split(':').next().unwrap_or("");
    name == "localhost"
        || name.ends_with(".local")
        || name
            .parse::<Ipv4Addr>()
            .is_ok_and(|ip| ip.is_private() || ip.is_loopback())
}

// Site data is stored per domain, which also covers its subdomains
pub fn belongs_to(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

// True for a window started with "--private"
pub fn is_private() -> bool {
    std::env::args().any(|arg| arg == "--private")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = "https://search.test/?q=";

    #[test]
    fn keeps_full_addresses_and_adds_https_to_domains() {
        assert_eq!(
            normalize_url(" http://a.test/x ", SEARCH),
            "http://a.test/x"
        );
        assert_eq!(normalize_url("example.com", SEARCH), "https://example.com");
        assert_eq!(normalize_url("about:blank", SEARCH), "about:blank");
    }

    #[test]
    fn searches_for_words_and_escapes_them() {
        assert_eq!(
            normalize_url("c++ & rust #1", SEARCH),
            "https://search.test/?q=c%2B%2B+%26+rust+%231"
        );
    }

    #[test]
    fn shortens_only_secure_addresses() {
        assert_eq!(display_url("https://www.example.com/"), "example.com");
        assert_eq!(display_url("https://example.com/a/"), "example.com/a/");
        assert_eq!(display_url("http://example.com/"), "http://example.com/");
    }

    #[test]
    fn reads_host_and_site() {
        assert_eq!(host_of("https://www.a.test:8080/p?q#f"), "www.a.test:8080");
        assert_eq!(site_of("https://www.a.test/p"), "a.test");
        assert_eq!(site_of("luxline://settings"), "");
    }

    #[test]
    fn knows_local_addresses() {
        for host in [
            "localhost:3000",
            "printer.local",
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.1",
            "172.16.0.1",
        ] {
            assert!(is_local(host), "{host}");
        }
        for host in [
            "example.com",
            "8.8.8.8",
            "172.32.0.1",
            "localhost.example.com",
        ] {
            assert!(!is_local(host), "{host}");
        }
    }

    #[test]
    fn site_data_covers_subdomains_only() {
        assert!(belongs_to("m.youtube.com", "youtube.com"));
        assert!(!belongs_to("notyoutube.com", "youtube.com"));
    }
}
