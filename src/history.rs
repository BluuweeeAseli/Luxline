use crate::{
    navigation::is_private,
    storage::{data_file, lock, write},
};
use gtk::glib;
use std::{fs, io};

const LIMIT: usize = 2000;

pub struct Visit {
    pub time: i64,
    pub url: String,
    pub title: String,
}

fn load() -> String {
    fs::read_to_string(data_file("history.tsv")).unwrap_or_default()
}

fn save(lines: &[&str]) -> io::Result<()> {
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    write(&data_file("history.tsv"), text)
}

// Newest first
pub fn list() -> Vec<Visit> {
    load()
        .lines()
        .rev()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            Some(Visit {
                time: parts.next()?.parse().ok()?,
                url: parts.next()?.into(),
                title: parts.next()?.into(),
            })
        })
        .collect()
}

pub fn add(url: &str, title: &str) {
    if is_private() || !url.starts_with("http") {
        return;
    }
    let _lock = lock();
    let content = load();
    let mut lines: Vec<&str> = content.lines().collect();
    // A reload replaces the previous entry
    if lines
        .last()
        .is_some_and(|l| l.split('\t').nth(1) == Some(url))
    {
        lines.pop();
    }
    let now = glib::real_time() / 1_000_000;
    let line = format!("{now}\t{url}\t{}", title.replace(['\t', '\n', '\r'], " "));
    lines.push(&line);
    let skip = lines.len().saturating_sub(LIMIT);
    if let Err(e) = save(&lines[skip..]) {
        eprintln!("Failed to save history: {e}");
    }
}

// Each id is "time<TAB>url"
pub fn delete(ids: &[&str]) -> io::Result<()> {
    let _lock = lock();
    let content = load();
    let lines: Vec<&str> = content
        .lines()
        .filter(|line| {
            let id = line.rsplit_once('\t').map_or(*line, |(id, _)| id);
            !ids.contains(&id)
        })
        .collect();
    save(&lines)
}

pub fn clear() -> io::Result<()> {
    let _lock = lock();
    save(&[])
}
