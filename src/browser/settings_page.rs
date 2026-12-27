use super::{
    Browser,
    history_page::{js, token},
    lists,
};
use crate::settings;
use gtk::{glib, prelude::*};
use std::path::{Path, PathBuf};

pub(super) fn download_dir() -> PathBuf {
    let saved = settings::get("download_dir", "");
    if !saved.is_empty() && Path::new(&saved).is_dir() {
        return saved.into();
    }
    glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(glib::home_dir)
}

pub(super) fn ask_path(dir: &Path, name: &str) -> Option<PathBuf> {
    let dialog = gtk::FileChooserNative::new(
        Some("Save file"),
        None::<&gtk::Window>,
        gtk::FileChooserAction::Save,
        Some("Save"),
        Some("Cancel"),
    );
    dialog.set_do_overwrite_confirmation(true);
    dialog.set_current_folder(dir);
    dialog.set_current_name(name);
    (dialog.run() == gtk::ResponseType::Accept)
        .then(|| dialog.filename())
        .flatten()
}

pub(super) fn render() -> String {
    let lists: Vec<String> = lists::TITLES
        .iter()
        .map(|(name, title, _)| format!("[{},{},{}]", js(name), js(title), lists::enabled(name)))
        .collect();
    let data = format!(
        "{{dir:{},ask_download:{},mode:{},scripts:{},fingerprint:{},cookies:{},lists:[{}]}}",
        js(&download_dir().display().to_string()),
        js(&settings::get("ask_download", "off")),
        js(&settings::get("mode", "standard")),
        js(&settings::get("scripts", "off")),
        js(&settings::get("fingerprint", "off")),
        js(&settings::get("cookies", "third")),
        lists.join(",")
    );
    include_str!("../../assets/pages/settings.html")
        .replace("__TOKEN__", token())
        .replace("__DATA__", &data)
}

impl Browser {
    pub fn open_settings(&self, section: &str) {
        if let Err(e) = self.open_tab(Some(format!("luxline://settings#{section}"))) {
            eprintln!("Failed to open settings: {e}");
        }
    }

    pub fn quit(&self) {
        self.window.close();
    }

    // True when the message came from the settings page
    pub(super) fn on_settings_message(&self, message: &str) -> bool {
        let parts: Vec<&str> = message.lines().collect();
        match parts[..] {
            [t, "set", key, value] if t == token() => {
                let list = lists::LISTS.iter().find(|l| format!("list_{}", l.0) == key);
                let known = ["ask_download", "mode", "scripts", "fingerprint", "cookies"];
                if list.is_none() && !known.contains(&key) {
                    return true;
                }
                settings::set(key, value);
                if let (Some(&(name, _, _)), "on") = (list, value) {
                    self.enable_list(name);
                }
                self.lists_changed();
                true
            }
            [t, "choose-folder"] if t == token() => {
                let browser = self.clone();
                glib::idle_add_local_once(move || {
                    let dialog = gtk::FileChooserNative::new(
                        Some("Download folder"),
                        Some(&browser.window),
                        gtk::FileChooserAction::SelectFolder,
                        Some("Select"),
                        Some("Cancel"),
                    );
                    if dialog.run() == gtk::ResponseType::Accept {
                        if let Some(path) = dialog.filename() {
                            settings::set("download_dir", &path.display().to_string());
                            browser.reload();
                        }
                    }
                });
                true
            }
            _ => false,
        }
    }
}
