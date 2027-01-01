use super::{
    Browser,
    history_page::{js, token},
    lists,
};
use crate::{
    data::settings,
    search::{self, ENGINES},
};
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
    let engines: Vec<String> = ENGINES
        .iter()
        .map(|e| {
            let icon = format!("data:image/png;base64,{}", glib::base64_encode(e.icon));
            format!("[{},{}]", js(e.name), js(&icon))
        })
        .collect();
    let values = [
        ("dir", download_dir().display().to_string()),
        ("ask_download", settings::get("ask_download", "off")),
        ("show_downloads", settings::get("show_downloads", "on")),
        ("sleep_tabs", settings::get("sleep_tabs", "off")),
        ("lazy_tabs", settings::get("lazy_tabs", "off")),
        ("mode", settings::get("mode", "standard")),
        ("scripts", settings::get("scripts", "off")),
        ("fingerprint", settings::get("fingerprint", "off")),
        ("cookies", settings::get("cookies", "third")),
        ("https_only", settings::get("https_only", "on")),
        ("dns", settings::get("dns", "off")),
        ("dns_custom", settings::get("dns_custom", "")),
        ("search_engine", search::normal_name().trim().to_string()),
        ("private_engine", search::private_name()),
    ];
    let mut data: Vec<String> = values
        .iter()
        .map(|(k, v)| format!("{k}:{}", js(v)))
        .collect();
    data.push(format!("lists:[{}]", lists.join(",")));
    data.push(format!("engines:[{}]", engines.join(",")));
    include_str!("../../assets/pages/settings.html")
        .replace("__TOKEN__", token())
        .replace("__DATA__", &format!("{{{}}}", data.join(",")))
}

impl Browser {
    pub fn open_settings(&self, section: &str) {
        if let Err(e) = self.open_tab(Some(format!("luxline://settings/{section}"))) {
            log::error!("Failed to open settings: {e}");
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
                let engine = ENGINES.iter().position(|e| e.name == value);
                match (key, engine) {
                    ("search_engine", Some(index)) => {
                        search::save_normal(index);
                        if !crate::navigation::is_private() {
                            self.selected.set(index);
                        }
                        return true;
                    }
                    ("private_engine", Some(index)) => {
                        settings::set(key, value);
                        if crate::navigation::is_private() {
                            self.selected.set(index);
                        }
                        return true;
                    }
                    _ => {}
                }
                let list = lists::LISTS.iter().find(|l| format!("list_{}", l.0) == key);
                let known = [
                    "ask_download",
                    "show_downloads",
                    "mode",
                    "scripts",
                    "fingerprint",
                    "cookies",
                    "https_only",
                    "dns",
                    "dns_custom",
                    "sleep_tabs",
                    "lazy_tabs",
                ];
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
                    if dialog.run() == gtk::ResponseType::Accept
                        && let Some(path) = dialog.filename()
                    {
                        settings::set("download_dir", &path.display().to_string());
                        browser.reload();
                    }
                });
                true
            }
            _ => false,
        }
    }
}
