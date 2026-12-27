use crate::storage::{config_file, write};
use std::fs;

pub struct SearchEngine {
    pub name: &'static str,
    pub url: &'static str,
    pub icon: &'static [u8],
}

macro_rules! search_engine {
    ($name:literal, $url:literal, $domain:literal) => {
        SearchEngine {
            name: $name,
            url: $url,
            icon: include_bytes!(concat!("../assets/icons/search/", $domain, ".png")),
        }
    };
}

pub const ENGINES: [SearchEngine; 7] = [
    search_engine!("Brave", "https://search.brave.com/search?q=", "brave.com"),
    search_engine!("Google", "https://www.google.com/search?q=", "google.com"),
    search_engine!("DuckDuckGo", "https://duckduckgo.com/?q=", "duckduckgo.com"),
    search_engine!("Qwant", "https://www.qwant.com/?q=", "qwant.com"),
    search_engine!("Bing", "https://www.bing.com/search?q=", "bing.com"),
    search_engine!(
        "Startpage",
        "https://www.startpage.com/sp/search?query=",
        "startpage.com"
    ),
    search_engine!("Ecosia", "https://www.ecosia.org/search?q=", "ecosia.org"),
];

// Index of the saved search engine; Google by default
pub fn load_selected() -> usize {
    let saved = fs::read_to_string(config_file("search-engine")).unwrap_or_default();
    ENGINES
        .iter()
        .position(|e| e.name == saved.trim())
        .unwrap_or(1)
}

pub fn save_selected(index: usize) {
    if let Err(e) = write(&config_file("search-engine"), ENGINES[index].name) {
        eprintln!("Failed to save search engine: {e}");
    }
}
