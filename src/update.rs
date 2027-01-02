// Reminder that a newer release is on GitHub. Nothing is downloaded or installed
use crate::{
    data::storage::{data_file, write},
    navigation::is_private,
};
use gtk::glib;
use std::{cell::RefCell, fs, sync::mpsc, time::Duration};

const API: &str = "https://api.github.com/repos/BluuweeeAseli/Luxline/releases/latest";
pub const PAGE: &str = "https://github.com/BluuweeeAseli/Luxline/releases/latest";
const ASK_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);
const TIMEOUT: Duration = Duration::from_secs(10);

thread_local! {
    static NEWER: RefCell<Option<String>> = const { RefCell::new(None) };
}

// Version of the newer release, once it is known
pub fn available() -> Option<String> {
    NEWER.with(|n| n.borrow().clone())
}

// "v1.2.3" or "1.2.3"
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let found = [next()?, next()?, next()?];
    parts.next().is_none().then_some(found)
}

fn newer(latest: &str, current: &str) -> bool {
    matches!((numbers(latest), numbers(current)), (Some(l), Some(c)) if l > c)
}

fn ask_github() -> Option<String> {
    let text = ureq::get(API)
        .header("user-agent", "Luxline")
        .config()
        .timeout_global(Some(TIMEOUT))
        .build()
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| log::warn!("Failed to check for updates: {e}"))
        .ok()?;
    let release: serde_json::Value = serde_json::from_str(&text).ok()?;
    release["tag_name"].as_str().map(String::from)
}

// The latest release, asked at most once a day
fn latest() -> Option<String> {
    let path = data_file("latest-release");
    let fresh = fs::metadata(&path)
        .and_then(|m| m.modified())
        .is_ok_and(|time| time.elapsed().is_ok_and(|age| age < ASK_AGAIN));
    if fresh {
        return fs::read_to_string(path).ok();
    }
    let tag = ask_github()?;
    if let Err(e) = write(&path, &tag) {
        log::error!("Failed to save the latest version: {e}");
    }
    Some(tag)
}

// Look in the background; `found` runs when there is something new to show
pub fn watch(found: impl Fn() + 'static) {
    if is_private() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(latest()));
    glib::timeout_add_local(Duration::from_millis(500), move || match rx.try_recv() {
        Ok(tag) => {
            if let Some(tag) = tag.filter(|tag| newer(tag, env!("CARGO_PKG_VERSION"))) {
                let version = tag.trim().trim_start_matches('v').to_string();
                NEWER.with(|n| *n.borrow_mut() = Some(version));
                found();
            }
            glib::ControlFlow::Break
        }
        Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_an_update() {
        assert!(newer("v0.7.0", "0.6.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("v0.6.0", "0.6.0"));
        assert!(!newer("v0.5.0", "0.6.0"));
        assert!(!newer("nightly", "0.6.0"));
    }
}
