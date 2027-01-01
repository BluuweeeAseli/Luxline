use crate::data::storage::{data_file, lock, write};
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
fn toggled(content: &str, url: &str) -> String {
    let mut lines: Vec<&str> = content.lines().collect();
    if lines.contains(&url) {
        lines.retain(|line| *line != url);
    } else {
        lines.push(url);
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}

pub fn toggle(url: &str) -> io::Result<()> {
    let _lock = lock();
    write(&data_file("bookmarks.txt"), toggled(&load(), url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_twice_restores_the_list() {
        let added = toggled("https://a.test/\n", "https://b.test/");
        assert_eq!(added, "https://a.test/\nhttps://b.test/\n");
        assert_eq!(toggled(&added, "https://b.test/"), "https://a.test/\n");
    }
}
