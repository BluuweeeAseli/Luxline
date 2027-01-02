use super::{Browser, lists};
use adblock::{Engine, FilterSet, lists::ParseOptions, request::Request};
use gtk::{glib, prelude::*};
use std::{sync::mpsc, time::Duration};

// Reports requests that failed to load
pub(super) const SCRIPT: &str = r#"
(() => {
  if (!location.protocol.startsWith("http")) return;
  if (/(^|\.)(google|recaptcha|gstatic)\./.test(location.hostname)) return;
  const seen = new Set();
  const report = (url, type) => {
    try {
      const full = new URL(url, location.href).href;
      if (!full.startsWith("http") || seen.has(full) || seen.size > 500) return;
      seen.add(full);
      window.ipc.postMessage(["blocked", full, type].join("\n"));
    } catch {}
  };
  addEventListener("error", e => {
    const el = e.target, url = el && (el.src || el.href);
    const types = { SCRIPT: "script", IMG: "image", IFRAME: "subdocument", LINK: "stylesheet" };
    if (url) report(url, types[el.tagName] || "other");
  }, true);
  const originalFetch = window.fetch;
  window.fetch = function (input, init) {
    const url = (input && input.url) || String(input);
    return originalFetch.call(this, input, init).catch(error => {
      report(url, "xmlhttprequest");
      throw error;
    });
  };
  const open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    this.addEventListener("error", () => report(url, "xmlhttprequest"));
    return open.call(this, method, url, ...rest);
  };
})();
"#;

// (tab, url, page url, resource type)
pub(super) type Check = (usize, String, String, String);

impl Browser {
    // The filter engine lives in its own thread so the window never freezes
    fn start_counter(&self) -> mpsc::Sender<Check> {
        let (ask, requests) = mpsc::channel::<Check>();
        let (answer, answers) = mpsc::channel::<(usize, String)>();
        std::thread::spawn(move || {
            let mut set = FilterSet::new(false);
            for (name, _, built_in) in lists::LISTS {
                if lists::enabled(name) {
                    set.add_filter_list(lists::text(name, built_in), ParseOptions::default());
                }
            }
            let engine = Engine::new_with_filter_set(set);
            for (tab, url, source, kind) in requests {
                let blocked = Request::new(&url, &source, &kind, "get").is_ok_and(|request| {
                    let r = engine.check_network_request(&request);
                    r.filter.is_some() && (r.exception.is_none() || r.important)
                });
                if blocked && answer.send((tab, url)).is_err() {
                    break;
                }
            }
        });

        glib::timeout_add_local(Duration::from_millis(300), move || {
            let mut changed = false;
            for (key, url) in answers.try_iter() {
                for window in Self::all() {
                    let mut tabs = window.tabs.borrow_mut();
                    if let Some(tab) = tabs.iter_mut().find(|t| t.page.as_ptr() as usize == key) {
                        changed |= tab.blocked.insert(url.clone());
                    }
                }
            }
            if changed {
                for window in Self::all() {
                    if let Some(engine) = window.current_engine() {
                        window.show_shield(&Self::url_of(&engine));
                    }
                }
            }
            glib::ControlFlow::Continue
        });
        ask
    }

    pub(super) fn on_page_message(&self, page: &gtk::Box, message: &str) {
        let Some(report) = message.strip_prefix("blocked\n") else {
            if !self.on_settings_message(message) {
                self.on_history_message(message);
            }
            return;
        };
        let Some((url, kind)) = report.split_once('\n') else {
            return;
        };
        let Some(engine) = self.engine_of(page.upcast_ref()) else {
            return;
        };
        let source = Self::url_of(&engine);
        if !self.blocking_on(&source) {
            return;
        }
        let ask = self
            .counter
            .borrow_mut()
            .get_or_insert_with(|| self.start_counter())
            .clone();
        let _ = ask.send((page.as_ptr() as usize, url.into(), source, kind.into()));
    }

    pub(super) fn reset_blocked(&self, engine: &webkit2gtk::WebView) {
        let mut tabs = self.tabs.borrow_mut();
        use wry::WebViewExtUnix;
        if let Some(tab) = tabs.iter_mut().find(|t| &t.webview.webview() == engine) {
            tab.blocked.clear();
        }
    }

    pub(super) fn blocked_count(&self) -> usize {
        self.current_index()
            .map_or(0, |i| self.tabs.borrow()[i].blocked.len())
    }

    pub(super) fn show_shield(&self, url: &str) {
        let side = gtk::EntryIconPosition::Secondary;
        let icon = url.starts_with("http").then_some("security-high-symbolic");
        self.address_bar.set_icon_from_icon_name(side, icon);
        self.address_bar
            .set_icon_tooltip_text(side, icon.map(|_| "Shields"));
    }
}
