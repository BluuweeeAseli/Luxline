// Messages go to the terminal and to ~/.local/share/luxline/luxline.log
// Set LUXLINE_LOG=debug for more detail (also: error, warn, info)
use crate::{data::storage::data_file, navigation::is_private};
use gtk::glib;
use log::{LevelFilter, Log, Metadata, Record};
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 1024 * 1024; // then it is kept as luxline.log.old

struct Logger {
    file: Option<PathBuf>, // None in a private window: nothing is written to disk
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // Only our own messages: libraries log web addresses
        metadata.target().starts_with("luxline") && metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let time = glib::DateTime::now_local()
            .and_then(|now| now.format("%Y-%m-%d %H:%M:%S"))
            .map(|text| text.to_string())
            .unwrap_or_default();
        let line = format!("{time} {:5} {}\n", record.level(), record.args());
        let _ = std::io::stderr().write_all(line.as_bytes());
        if let Some(file) = &self.file {
            let _ = append(file, &line, MAX_BYTES);
        }
    }

    fn flush(&self) {}
}

fn append(path: &Path, line: &str, max_bytes: u64) -> std::io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.len() + line.len() as u64 > max_bytes) {
        fs::rename(path, path.with_extension("log.old"))?;
    }
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)?
        .write_all(line.as_bytes())
}

pub fn init() {
    let level = std::env::var("LUXLINE_LOG")
        .ok()
        .and_then(|name| name.parse().ok())
        .unwrap_or(LevelFilter::Info);
    let file = (!is_private()).then(|| data_file("luxline.log"));
    if log::set_boxed_logger(Box::new(Logger { file })).is_ok() {
        log::set_max_level(level);
    }
    // A crash is the most useful thing to find in the log
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("Crash: {panic}");
        default(panic);
    }));
    log::info!("Luxline {} started", env!("CARGO_PKG_VERSION"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_log_is_rotated_once() {
        let dir = std::env::temp_dir().join(format!("luxline-log-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("luxline.log");
        for line in ["first\n", "second\n", "third\n"] {
            append(&path, line, 10).unwrap();
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "third\n");
        let old = fs::read_to_string(dir.join("luxline.log.old")).unwrap();
        assert_eq!(old, "second\n");
        fs::remove_dir_all(dir).unwrap();
    }
}
