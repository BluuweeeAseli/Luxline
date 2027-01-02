use super::{
    Browser,
    history_page::{js, token},
};
use crate::ui::downloads_popup::DownloadsPopup;
use crate::{
    data::storage::{data_file, lock, write},
    navigation::is_private,
};
use gtk::{gio, glib, prelude::*};
use std::{
    fs,
    path::{Path, PathBuf},
};
use webkit2gtk::{
    BackForwardListExt, DownloadExt, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, WebContextExt, WebViewExt,
};

fn load() -> String {
    fs::read_to_string(data_file("downloads.tsv")).unwrap_or_default()
}

// Keep every line except `remove` (None = clear), then add `new`
fn update(remove: Option<&str>, new: Option<String>) {
    let _lock = lock();
    let mut lines: Vec<String> = load().lines().map(String::from).collect();
    match remove {
        Some(id) => lines.retain(|l| l != id),
        None if new.is_none() => lines.clear(),
        None => {}
    }
    lines.extend(new);
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    if let Err(e) = write(&data_file("downloads.tsv"), text) {
        log::error!("Failed to save downloads: {e}");
    }
}

const POPUP: &str = "luxline-popup";

// Remember that a page opened this view
pub(super) fn mark_popup(engine: &webkit2gtk::WebView) {
    // SAFETY: this key is only ever stored with the type ()
    unsafe { engine.set_data(POPUP, ()) };
}

// Close a popup that never showed a page. Doing it before the download has
// ended would cancel the download
fn close_empty_popup(download: &webkit2gtk::Download) {
    let Some(view) = download.web_view() else {
        return;
    };
    let popup = unsafe { view.data::<()>(POPUP).is_some() };
    let empty = view
        .back_forward_list()
        .and_then(|list| list.current_item())
        .is_none();
    if popup && empty {
        view.emit_by_name::<()>("close", &[]); // same path as window.close()
    }
}

pub(super) fn watch(context: &webkit2gtk::WebContext, popup: DownloadsPopup) {
    context.connect_download_started(move |_, download| {
        // Shown in the window of the page that started it
        let shown = download
            .web_view()
            .and_then(|view| view.toplevel())
            .and_then(|top| {
                Browser::all()
                    .into_iter()
                    .find(|b| top == *b.window.upcast_ref::<gtk::Widget>())
            })
            .map_or_else(|| popup.clone(), |b| b.downloads_popup.clone());
        shown.track(download);
        download.connect_decide_destination(|download, suggested| {
            if download.allows_overwrite() {
                return false; // "Save as" picks its own destination
            }
            let dir = super::settings_page::download_dir();
            let name = Path::new(suggested).file_name().and_then(|n| n.to_str());
            let name = name.unwrap_or("download");
            let path = if crate::data::settings::get("ask_download", "off") == "on" {
                super::settings_page::ask_path(&dir, name)
            } else {
                let mut path = dir.join(name);
                let mut n = 1;
                while path.exists() {
                    path = dir.join(format!("{n}-{name}"));
                    n += 1;
                }
                Some(path)
            };
            match path.and_then(|p| glib::filename_to_uri(p, None).ok()) {
                Some(uri) => {
                    download.set_allow_overwrite(true);
                    download.set_destination(&uri);
                }
                None => download.cancel(),
            }
            true
        });
        download.connect_finished(|download| {
            close_empty_popup(download);
            let Some(target) = download.destination() else {
                return;
            };
            let path = glib::filename_from_uri(&target)
                .map_or_else(|_| PathBuf::from(target.as_str()), |p| p.0);
            let url = download
                .request()
                .and_then(|r| webkit2gtk::URIRequestExt::uri(&r));
            if !is_private() && path.exists() {
                let now = glib::real_time() / 1_000_000;
                let url = url.unwrap_or_default();
                update(None, Some(format!("{now}\t{url}\t{}", path.display())));
            }
        });
    });
}

// Download files that the engine cannot display
pub(super) fn allow(engine: &webkit2gtk::WebView) {
    engine.connect_decide_policy(|_, decision, kind| {
        let response = decision.downcast_ref::<ResponsePolicyDecision>();
        if kind == PolicyDecisionType::Response
            && response.is_some_and(|r| !r.is_mime_type_supported())
        {
            decision.download();
            return true;
        }
        false
    });
}

pub(super) fn render() -> String {
    let rows: Vec<String> = load()
        .lines()
        .rev()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let time = parts.next()?.parse().ok()?;
            let url = parts.next()?;
            let path = Path::new(parts.next()?);
            let name = path.file_name()?.to_string_lossy();
            let day = glib::DateTime::from_unix_local(time)
                .ok()?
                .format("%A, %B %e, %Y")
                .ok()?;
            Some(format!(
                "[{},{},{},{},{}]",
                js(line),
                js(&name),
                js(url),
                js(&day),
                path.exists()
            ))
        })
        .collect();
    include_str!("../../assets/pages/downloads.html")
        .replace("__TOKEN__", token())
        .replace("__DATA__", &format!("[{}]", rows.join(",")))
}

pub(super) fn handle(action: &str, items: &[&str]) {
    if action == "dl-clear" {
        return update(None, None);
    }
    let Some(id) = items.first() else { return };
    if !load().lines().any(|l| l == *id) {
        return;
    }
    let mut parts = id.splitn(3, '\t').skip(1);
    let (url, path) = (
        parts.next().unwrap_or(""),
        Path::new(parts.next().unwrap_or("")),
    );
    let target = match action {
        "dl-open" => Some(path),
        "dl-folder" => path.parent(),
        "dl-remove" => return update(Some(id), None),
        "dl-copy" => return gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(url),
        _ => None,
    };
    if let Some(uri) = target.and_then(|p| glib::filename_to_uri(p, None).ok())
        && let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
    {
        log::error!("Failed to open: {e}");
    }
}

impl Browser {
    pub fn open_downloads(&self) {
        if let Err(e) = self.open_tab(Some("luxline://downloads".into())) {
            log::error!("Failed to open downloads: {e}");
        }
    }
}
