use crate::storage::{config_file, lock, write};
use std::fs;

fn load() -> String {
    fs::read_to_string(config_file("settings")).unwrap_or_default()
}

pub fn get(key: &str, default: &str) -> String {
    load()
        .lines()
        .find_map(|l| {
            l.split_once('=')
                .filter(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        })
        .unwrap_or_else(|| default.into())
}

pub fn set(key: &str, value: &str) {
    let _lock = lock();
    let mut lines: Vec<String> = load()
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k != key))
        .map(String::from)
        .collect();
    lines.push(format!("{key}={value}"));
    if let Err(e) = write(&config_file("settings"), lines.join("\n")) {
        eprintln!("Failed to save settings: {e}");
    }
}
