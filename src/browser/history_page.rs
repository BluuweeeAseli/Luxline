use super::{Browser, downloads};
use crate::data::history;
use crate::{navigation::is_private, ui::downloads_popup::DownloadsPopup};
use gtk::{gio, glib};
use std::sync::{Once, OnceLock};
use webkit2gtk::{URISchemeRequestExt, WebContextExt, WebViewExt};

pub const URL: &str = "luxline://history";
const PAGE: &str = include_str!("../../assets/pages/history.html");

// Secret that only our own pages know, so websites cannot send commands
pub(super) fn token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| glib::uuid_string_random().to_string())
}

// Safe JavaScript string, even for titles that contain HTML
pub(super) fn js(text: &str) -> String {
    let mut out = String::from("\"");
    for unit in text.encode_utf16() {
        match char::from_u32(unit as u32) {
            Some(c) if c.is_ascii_alphanumeric() || c == ' ' => out.push(c),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    out.push('"');
    out
}

fn render() -> String {
    let rows: Vec<String> = history::list()
        .iter()
        .filter_map(|v| {
            let date = glib::DateTime::from_unix_local(v.time).ok()?;
            let day = date.format("%A, %B %e, %Y").ok()?;
            let clock = date.format("%H:%M").ok()?;
            let id = format!("{}\t{}", v.time, v.url);
            Some(format!(
                "[{},{},{},{},{}]",
                js(&id),
                js(&v.url),
                js(&v.title),
                js(&day),
                js(&clock)
            ))
        })
        .collect();
    PAGE.replace("__TOKEN__", token())
        .replace("__DATA__", &format!("[{}]", rows.join(",")))
}

pub(super) fn register(engine: &webkit2gtk::WebView, popup: &DownloadsPopup) {
    static ONCE: Once = Once::new();
    let Some(context) = engine.context() else {
        return;
    };
    let mut first = false;
    ONCE.call_once(|| first = true);
    // Each private tab has its own context
    if first || is_private() {
        downloads::watch(&context, popup.clone());
    }
    if first {
        context.register_uri_scheme("luxline", |request| {
            let wants_downloads = request.uri().is_some_and(|u| u.contains("downloads"));
            let html = if request
                .uri()
                .is_some_and(|u| u.starts_with("luxline://settings"))
            {
                super::settings_page::render()
            } else if wants_downloads {
                downloads::render()
            } else {
                render()
            }
            .into_bytes();
            let length = html.len() as i64;
            let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(html));
            request.finish(&stream, length, Some("text/html"));
        });
    }
}

impl Browser {
    pub fn open_history(&self) {
        if let Err(e) = self.open_tab(Some(URL.into())) {
            log::error!("Failed to open history: {e}");
        }
    }

    // Message: token, action, then one item per line
    pub(super) fn on_history_message(&self, message: &str) {
        let mut lines = message.lines();
        if lines.next() != Some(token()) {
            return;
        }
        let action = lines.next().unwrap_or("");
        let items: Vec<&str> = lines.collect();
        let result = match action {
            "delete" => history::delete(&items),
            "clear" => history::clear(),
            "open" => {
                for url in items {
                    let (browser, url) = (self.clone(), url.to_string());
                    glib::idle_add_local_once(move || {
                        if let Err(e) = browser.open_tab(Some(url)) {
                            log::error!("Failed to open tab: {e}");
                        }
                    });
                }
                Ok(())
            }
            _ => {
                downloads::handle(action, &items);
                Ok(())
            }
        };
        if let Err(e) = result {
            log::error!("Failed to update history: {e}");
        }
    }
}
