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
    let Some(rest) = url.strip_prefix("https://") else { return url };
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    match rest.find('/') {
        Some(i) if i == rest.len() - 1 => &rest[..i],
        _ => rest,
    }
}

// True for a window started with "--private"
pub fn is_private() -> bool {
    std::env::args().any(|arg| arg == "--private")
}