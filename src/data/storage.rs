use gtk::glib;
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

fn app_file(base: PathBuf, name: &str) -> PathBuf {
    let dir = base.join("luxline");
    // Only the owner may open the folder
    let ready = fs::create_dir_all(&dir)
        .and_then(|_| fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)));
    if let Err(e) = ready {
        log::error!("Failed to prepare {}: {e}", dir.display());
    }
    dir.join(name)
}

// ~/.config/luxline
pub fn config_file(name: &str) -> PathBuf {
    app_file(glib::user_config_dir(), name)
}

// ~/.local/share/luxline
pub fn data_file(name: &str) -> PathBuf {
    app_file(glib::user_data_dir(), name)
}

// Write to a temporary file first, so a crash cannot cut the real file in half
pub fn write(path: &Path, data: impl AsRef<[u8]>) -> io::Result<()> {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(data.as_ref())?;
    file.sync_all()?;
    fs::rename(temp, path)
}

// Stops two windows from changing the same data at once. Released when dropped.
pub fn lock() -> Option<fs::File> {
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(data_file("lock"))
        .ok()?;
    file.lock().ok()?;
    Some(file)
}
