use crate::storage::data_file;
use std::{fs, io};

fn load() -> String {
    fs::read_to_string(data_file("bookmarks.txt")).unwrap_or_default()
}

pub fn contains(url: &str) -> bool {
    load().lines().any(|line| line == url)
}

// Add the address if it is new, remove it if it is already saved
pub fn toggle(url: &str) -> io::Result<()> {
    let content = load();
    let mut lines: Vec<&str> = content.lines().collect();
    if lines.contains(&url) {
        lines.retain(|line| *line != url);
    } else {
        lines.push(url);
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(data_file("bookmarks.txt"), text)
}

pub fn list() -> Vec<String> {
    load().lines().map(String::from).collect()
}