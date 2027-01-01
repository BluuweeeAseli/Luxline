// Pinned tabs, kept between starts
use crate::data::storage::{data_file, write};
use crate::navigation::is_private;
use std::{fs, sync::OnceLock};

// Only one window owns the list, so a second window neither copies nor erases it.
// The lock is held as long as the program runs
pub(super) fn owns_list() -> bool {
    static LOCK: OnceLock<Option<fs::File>> = OnceLock::new();
    LOCK.get_or_init(|| {
        if is_private() {
            return None;
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(data_file("pinned.lock"))
            .ok()?;
        file.try_lock().ok()?;
        Some(file)
    })
    .is_some()
}

// One address per line, in tab order
pub(super) fn load() -> Vec<String> {
    if !owns_list() {
        return Vec::new();
    }
    let text = fs::read_to_string(data_file("pinned.txt")).unwrap_or_default();
    text.lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

pub(super) fn save(urls: &[String]) {
    if !owns_list() {
        return;
    }
    let path = data_file("pinned.txt");
    let text: String = urls.iter().map(|u| format!("{u}\n")).collect();
    // Called on every address change, so skip writes that change nothing
    if fs::read_to_string(&path).unwrap_or_default() != text
        && let Err(e) = write(&path, text)
    {
        log::error!("Failed to save pinned tabs: {e}");
    }
}
