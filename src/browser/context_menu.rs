use super::Browser;
use crate::navigation::is_private;
use gtk::{gio, prelude::*};
use std::{path::PathBuf, process::Command};
use webkit2gtk::{
    ContextMenu, ContextMenuAction, ContextMenuExt, ContextMenuItem, DownloadExt, HitTestResultExt,
    SettingsExt, WebViewExt,
};

fn add_item(menu: &ContextMenu, name: &str, label: &str, run: impl Fn() + 'static) {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| run());
    menu.append(&ContextMenuItem::from_gaction(&action, label, None));
}

fn separator(menu: &ContextMenu) {
    menu.append(&ContextMenuItem::new_separator());
}

fn copy_text(text: &str) {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(text);
}

// A window of the other kind (private or not) is a program of its own
fn start_program(url: &str, private: bool) {
    // An AppImage must be started again through its own file
    let program = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map_or_else(std::env::current_exe, Ok);
    let spawned = program.and_then(|program| {
        let mut command = Command::new(program);
        if private {
            command.arg("--private");
        }
        if !url.is_empty() {
            command.arg(url);
        }
        command.spawn()
    });
    if let Err(e) = spawned {
        log::error!("Failed to open window: {e}");
    }
}

fn file_name(url: &str) -> String {
    if let Some(data) = url.strip_prefix("data:image/") {
        let extension = data.split([';', '+', ',']).next().unwrap_or("png");
        return format!("image.{extension}");
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("");
    if name.is_empty() {
        "download".into()
    } else {
        name.into()
    }
}

impl Browser {
    fn save_as(&self, engine: &webkit2gtk::WebView, url: &str) {
        let dialog = gtk::FileChooserNative::new(
            Some("Save as"),
            Some(&self.window),
            gtk::FileChooserAction::Save,
            Some("Save"),
            Some("Cancel"),
        );
        dialog.set_do_overwrite_confirmation(true);
        dialog.set_current_name(file_name(url).as_str());
        if dialog.run() != gtk::ResponseType::Accept {
            return;
        }
        let Some(path) = dialog.filename() else {
            return;
        };
        let Ok(destination) = gtk::glib::filename_to_uri(&path, None) else {
            return;
        };
        let download: Option<webkit2gtk::Download> = engine.download_uri(url);
        if let Some(download) = download {
            download.set_allow_overwrite(true); // already confirmed in the dialog
            download.connect_decide_destination(move |download, _| {
                download.set_destination(&destination);
                true
            });
            download.connect_failed(|_, e| log::error!("Download failed: {e}"));
        }
    }

    // Open a tab without leaving the current one
    fn open_in_background(&self, url: String) {
        let current = self.stack.visible_child();
        if let Err(e) = self.open_tab(Some(url)) {
            log::error!("Failed to open tab: {e}");
        }
        if let Some(page) = current {
            self.switch_to(&page);
        }
    }

    pub(super) fn connect_context_menu(&self, engine: &webkit2gtk::WebView) {
        // Needed for "Inspect"
        if let Some(settings) = WebViewExt::settings(engine) {
            settings.set_enable_developer_extras(true);
        }

        let browser = self.clone();
        engine.connect_context_menu(move |engine, menu, _, hit| {
            let browser = browser.owner(engine);
            let link = hit.link_uri().map(|u| u.to_string());
            let image = hit.image_uri().map(|u| u.to_string());
            if link.is_none() && image.is_none() {
                return false; // text, inputs, and empty areas keep the default menu
            }
            menu.remove_all();

            if let Some(url) = link {
                let (b, u) = (browser.clone(), url.clone());
                add_item(menu, "link-tab", "Open link in new tab", move || {
                    b.open_in_background(u.clone())
                });
                let (b, u) = (browser.clone(), url.clone());
                add_item(menu, "link-window", "Open link in new window", move || {
                    b.open_window(&u, is_private())
                });
                let (b, u) = (browser.clone(), url.clone());
                add_item(
                    menu,
                    "link-private",
                    "Open link in private window",
                    move || b.open_window(&u, true),
                );
                separator(menu);
                let (b, e, u) = (browser.clone(), engine.clone(), url.clone());
                add_item(menu, "link-save", "Save link as…", move || {
                    b.save_as(&e, &u)
                });
                add_item(menu, "link-copy", "Copy link address", move || {
                    copy_text(&url)
                });
                separator(menu);
            }

            if let Some(url) = image {
                let (b, u) = (browser.clone(), url.clone());
                add_item(menu, "image-tab", "Open image in new tab", move || {
                    b.open_in_background(u.clone())
                });
                let (b, e, u) = (browser.clone(), engine.clone(), url.clone());
                add_item(menu, "image-save", "Save image as…", move || {
                    b.save_as(&e, &u)
                });
                menu.append(&ContextMenuItem::from_stock_action_with_label(
                    ContextMenuAction::CopyImageToClipboard,
                    "Copy image",
                ));
                let u = url.clone();
                add_item(menu, "image-copy", "Copy image address", move || {
                    copy_text(&u)
                });
                // Google can only read images that have a web address
                if url.starts_with("http") {
                    let b = browser.clone();
                    add_item(
                        menu,
                        "image-search",
                        "Search image with Google",
                        move || {
                            let query = url
                                .replace('%', "%25")
                                .replace('&', "%26")
                                .replace('#', "%23")
                                .replace('+', "%2B")
                                .replace('=', "%3D")
                                .replace('?', "%3F");
                            b.open_in_background(format!(
                                "https://lens.google.com/uploadbyurl?url={query}"
                            ));
                        },
                    );
                }
                separator(menu);
            }

            menu.append(&ContextMenuItem::from_stock_action_with_label(
                ContextMenuAction::InspectElement,
                "Inspect",
            ));
            false // show the menu
        });
    }

    // Tabs can be dragged between windows of the same program
    fn open_window(&self, url: &str, private: bool) {
        if private != is_private() {
            return start_program(url, private);
        }
        let target = crate::app::open_window(Some(self));
        target.show_window();
        if url.is_empty() {
            target.new_tab();
        } else if let Err(e) = target.open_tab(Some(url.into())) {
            log::error!("Failed to open window: {e}");
        }
    }

    pub fn new_window(&self, private: bool) {
        self.open_window("", private);
    }
}
