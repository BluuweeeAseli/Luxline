use crate::storage::{data_file, lock, write};
use std::{fs, io};

fn load() -> String {
    fs::read_to_string(data_file("bookmarks.txt")).unwrap_or_default()
}

pub fn contains(url: &str) -> bool {
    load().lines().any(|line| line == url)
}

pub fn list() -> Vec<String> {
    load().lines().map(String::from).collect()
}

// Add the address if it is new, remove it if it is already saved
pub fn toggle(url: &str) -> io::Result<()> {
    let _lock = lock();
    let content = load();
    let mut lines: Vec<&str> = content.lines().collect();
    if lines.contains(&url) {
        lines.retain(|line| *line != url);
    } else {
        lines.push(url);
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    write(&data_file("bookmarks.txt"), text)
}
