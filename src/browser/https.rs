use super::Browser;
use crate::settings;
use gtk::{glib, prelude::*};
use std::{cell::RefCell, collections::HashSet, net::Ipv4Addr, rc::Rc};
use webkit2gtk::{LoadEvent, NetworkError, WebViewExt};

type Hosts = Rc<RefCell<HashSet<String>>>;

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or("");
    rest.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

// Local devices rarely have certificates
fn is_local(host: &str) -> bool {
    let name = host.split(':').next().unwrap_or("");
    name == "localhost"
        || name.ends_with(".local")
        || name.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private() || ip.is_loopback())
}

impl Browser {
    fn ask_insecure(&self, engine: webkit2gtk::WebView, url: String, allowed: Hosts) {
        let window = self.window.clone();
        glib::idle_add_local_once(move || {
            let host = host_of(&url);
            let dialog = gtk::MessageDialog::new(
                Some(&window),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Warning,
                gtk::ButtonsType::None,
                "Connection is not secure",
            );
            dialog.set_secondary_text(Some(&format!(
                "{host} does not support a secure connection."
            )));
            dialog.add_button("Cancel", gtk::ResponseType::Cancel);
            dialog.add_button("Continue", gtk::ResponseType::Accept);
            dialog.set_titlebar(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
            dialog.content_area().set_margin_top(20);
            let accepted = dialog.run() == gtk::ResponseType::Accept;
            dialog.close();
            if accepted {
                allowed.borrow_mut().insert(host);
                engine.load_uri(&url);
            }
        });
    }

    // Try HTTPS first; ask before using plain HTTP
    pub(super) fn connect_https_only(&self, engine: &webkit2gtk::WebView) {
        let tried: Hosts = Rc::default();
        let allowed: Hosts = Rc::default();

        let (browser, t, a) = (self.clone(), tried.clone(), allowed.clone());
        engine.connect_load_changed(move |engine, event| {
            let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
            let host = host_of(&url);
            if event == LoadEvent::Committed && url.starts_with("https://") {
                t.borrow_mut().clear(); // also covers redirects to another host
            }
            if !matches!(event, LoadEvent::Started | LoadEvent::Redirected)
                || !url.starts_with("http://")
                || is_local(&host)
                || a.borrow().contains(&host)
                || settings::get("https_only", "on") != "on"
            {
                return;
            }
            engine.stop_loading();
            if t.borrow_mut().insert(host.clone()) {
                let secure = url.replacen("http://", "https://", 1);
                let engine = engine.clone();
                glib::idle_add_local_once(move || engine.load_uri(&secure));
            } else {
                // The site sent us back to HTTP
                t.borrow_mut().remove(&host);
                browser.ask_insecure(engine.clone(), url, a.clone());
            }
        });

        let browser = self.clone();
        engine.connect_load_failed(move |engine, _, url, error| {
            if error.matches(NetworkError::Cancelled)
                || !url.starts_with("https://")
                || !tried.borrow_mut().remove(&host_of(url))
            {
                return false;
            }
            let plain = url.replacen("https://", "http://", 1);
            browser.ask_insecure(engine.clone(), plain, allowed.clone());
            true
        });
    }
}
