use gtk::glib;
use std::{fs, path::PathBuf};

fn app_file(base: PathBuf, name: &str) -> PathBuf {
    let dir = base.join("luxline");
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("Failed to create {}: {e}", dir.display());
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