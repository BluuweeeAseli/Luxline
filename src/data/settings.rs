use crate::data::storage::{config_file, lock, write};
use std::fs;

fn load() -> String {
    fs::read_to_string(config_file("settings")).unwrap_or_default()
}

// The file holds one "key=value" per line
fn find<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    content
        .lines()
        .find_map(|l| l.split_once('=').filter(|(k, _)| *k == key))
        .map(|(_, value)| value)
}

fn replace(content: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = content
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k != key))
        .map(String::from)
        .collect();
    lines.push(format!("{key}={value}"));
    lines.join("\n")
}

pub fn get(key: &str, default: &str) -> String {
    find(&load(), key).unwrap_or(default).to_string()
}

pub fn set(key: &str, value: &str) {
    let _lock = lock();
    if let Err(e) = write(&config_file("settings"), replace(&load(), key, value)) {
        log::error!("Failed to save settings: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_value_even_with_equal_signs() {
        let text = "a=1\nurl=https://x.test/?q=2";
        assert_eq!(find(text, "url"), Some("https://x.test/?q=2"));
        assert_eq!(find(text, "missing"), None);
    }

    #[test]
    fn replaces_without_duplicating() {
        assert_eq!(replace("a=1\nb=2", "a", "3"), "b=2\na=3");
    }
}
