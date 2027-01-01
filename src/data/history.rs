use crate::{
    data::storage::{data_file, lock, write},
    navigation::is_private,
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
    parse(&load())
}

// One visit per line: time, address, title, separated by tabs
fn parse(content: &str) -> Vec<Visit> {
    content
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
        log::error!("Failed to save history: {e}");
    }
}

// Each id is "time<TAB>url"
pub fn delete(ids: &[&str]) -> io::Result<()> {
    let _lock = lock();
    let content = load();
    save(&without(&content, ids))
}

fn without<'a>(content: &'a str, ids: &[&str]) -> Vec<&'a str> {
    content
        .lines()
        .filter(|line| {
            let id = line.rsplit_once('\t').map_or(*line, |(id, _)| id);
            !ids.contains(&id)
        })
        .collect()
}

pub fn clear() -> io::Result<()> {
    let _lock = lock();
    save(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "1\thttps://a.test/\tA\nbroken line\n2\thttps://b.test/\tB";

    #[test]
    fn lists_newest_first_and_skips_broken_lines() {
        let visits = parse(TEXT);
        assert_eq!(visits.len(), 2);
        assert_eq!((visits[0].time, visits[0].title.as_str()), (2, "B"));
    }

    #[test]
    fn deletes_by_time_and_address() {
        let left = without(TEXT, &["1\thttps://a.test/"]);
        assert_eq!(left, ["broken line", "2\thttps://b.test/\tB"]);
    }
}
