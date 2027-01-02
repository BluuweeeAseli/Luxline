use super::{Browser, shields};
use crate::{
    data::settings,
    navigation::{host_of, is_local},
};
use gtk::{
    gio::TlsCertificateFlags,
    glib::{self, translate::ToGlibPtr},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
};
use webkit2gtk::{
    LoadEvent, NavigationPolicyDecision, NavigationPolicyDecisionExt, NetworkError,
    PolicyDecisionType, URIRequestExt, UserContentManager, WebViewExt,
};
use webkit2gtk_sys as ffi;

// Shared by all tabs
#[derive(Default)]
pub(super) struct Https {
    tried: RefCell<HashSet<String>>, // upgraded hosts that have not loaded yet
    allowed: RefCell<HashSet<String>>, // hosts the user accepted as plain HTTP
    broken: RefCell<HashSet<String>>, // hosts that showed a bad certificate
    filter: Cell<Option<*mut ffi::WebKitUserContentFilter>>,
}

// Local addresses as URL patterns, the same set as `is_local`
const LOCAL_PATTERNS: [&str; 8] = [
    r"^http://localhost[:/]",
    r"^http://[^/:]+\.local[:/]",
    r"^http://127\.[0-9]+\.[0-9]+\.[0-9]+[:/]",
    r"^http://10\.[0-9]+\.[0-9]+\.[0-9]+[:/]",
    r"^http://192\.168\.[0-9]+\.[0-9]+[:/]",
    r"^http://172\.1[6-9]\.[0-9]+\.[0-9]+[:/]",
    r"^http://172\.2[0-9]\.[0-9]+\.[0-9]+[:/]",
    r"^http://172\.3[01]\.[0-9]+\.[0-9]+[:/]",
];

// WebKit rule list that rewrites top-level http:// requests before they are sent
fn rules(allowed: &HashSet<String>) -> String {
    let mut rules = vec![serde_json::json!({
        "trigger": {
            "url-filter": "^http://",
            "resource-type": ["document"],
            "load-context": ["top-frame"]
        },
        "action": { "type": "make-https" }
    })];
    // make-https leaves other ports alone, so stop those; `load_failed` retries them
    rules.push(serde_json::json!({
        "trigger": {
            "url-filter": "^http://[^/]+:[0-9]+/",
            "resource-type": ["document"],
            "load-context": ["top-frame"]
        },
        "action": { "type": "block" }
    }));
    let hosts = allowed.iter().map(|host| {
        let escaped: String = host
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c.to_string()
                } else {
                    format!("\\{c}")
                }
            })
            .collect();
        format!("^http://{escaped}/")
    });
    for pattern in LOCAL_PATTERNS.iter().map(|p| p.to_string()).chain(hosts) {
        rules.push(serde_json::json!({
            "trigger": { "url-filter": pattern },
            "action": { "type": "ignore-previous-rules" }
        }));
    }
    serde_json::Value::Array(rules).to_string()
}

fn certificate_problem(problems: TlsCertificateFlags) -> &'static str {
    if problems.contains(TlsCertificateFlags::BAD_IDENTITY) {
        "The certificate belongs to a different website."
    } else if problems.contains(TlsCertificateFlags::EXPIRED) {
        "The certificate has expired."
    } else if problems.contains(TlsCertificateFlags::NOT_ACTIVATED) {
        "The certificate is not valid yet."
    } else if problems.contains(TlsCertificateFlags::REVOKED) {
        "The certificate has been revoked."
    } else if problems.contains(TlsCertificateFlags::UNKNOWN_CA) {
        "The certificate was not issued by a trusted authority."
    } else {
        "The certificate is not safe to use."
    }
}

// Shown instead of the website. It has no button that continues
fn certificate_page(host: &str, problems: TlsCertificateFlags) -> String {
    let host = glib::markup_escape_text(host);
    let problem = certificate_problem(problems);
    format!(
        r#"<!doctype html><meta charset="utf-8"><meta name="color-scheme" content="light dark">
<title>Connection is not private</title>
<style>body {{ font: 15px sans-serif; max-width: 32em; margin: 18vh auto; padding: 0 24px; line-height: 1.5 }}</style>
<h2>Connection is not private</h2>
<p>Luxline did not load <b>{host}</b>. {problem}</p>
<p>Someone could be trying to read what you send. Check that your computer's date and time are correct, or try again later.</p>"#
    )
}

impl Browser {
    // True when this address has to use HTTPS
    fn must_upgrade(&self, url: &str) -> bool {
        url.starts_with("http://")
            && settings::get("https_only", "on") == "on"
            && !is_local(host_of(url))
            && !self.https.allowed.borrow().contains(host_of(url))
    }

    // The page shown for this address must not get a padlock
    pub(super) fn certificate_failed(&self, engine: &webkit2gtk::WebView, url: &str) -> bool {
        self.https.broken.borrow().contains(host_of(url))
            && !engine
                .tls_info()
                .is_some_and(|(_, problems)| problems.is_empty())
    }

    pub(super) fn upgrade_url(&self, url: String) -> String {
        if !self.must_upgrade(&url) {
            return url;
        }
        self.https
            .tried
            .borrow_mut()
            .insert(host_of(&url).to_string());
        url.replacen("http://", "https://", 1)
    }

    // Compile the rule list again; `then` runs once it is active in every tab
    pub(super) fn build_https_filter(&self, then: impl FnOnce(&Browser) + 'static) {
        let json = rules(&self.https.allowed.borrow());
        let browser = self.clone();
        let done: shields::Done = Box::new(move |filter| {
            if filter.is_null() {
                log::error!("Failed to compile the HTTPS-only rules");
            } else {
                browser.https.filter.set(Some(filter));
                browser.apply_all();
            }
            then(&browser);
        });
        shields::save("https-only", json, done);
    }

    pub(super) fn add_https_filter(&self, manager: &UserContentManager) {
        if settings::get("https_only", "on") != "on" {
            return;
        }
        if let Some(filter) = self.https.filter.get() {
            unsafe {
                ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, filter);
            }
        }
    }

    fn ask_insecure(&self, engine: webkit2gtk::WebView, url: String) {
        let browser = self.clone();
        glib::idle_add_local_once(move || {
            let host = host_of(&url).to_string();
            let dialog = gtk::MessageDialog::new(
                Some(&browser.window),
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
                browser.https.allowed.borrow_mut().insert(host);
                browser.build_https_filter(move |_| engine.load_uri(&url));
            }
        });
    }

    // Try HTTPS first; ask before using plain HTTP
    pub(super) fn connect_https_only(&self, engine: &webkit2gtk::WebView) {
        // Remember what was asked for, so a failed upgrade can be offered as HTTP
        let browser = self.clone();
        engine.connect_decide_policy(move |_, decision, kind| {
            if kind == PolicyDecisionType::NavigationAction {
                let url = decision
                    .downcast_ref::<NavigationPolicyDecision>()
                    .and_then(|d| d.navigation_action())
                    .and_then(|action| action.request())
                    .and_then(|request| request.uri());
                if let Some(url) = url.filter(|url| browser.must_upgrade(url)) {
                    browser
                        .https
                        .tried
                        .borrow_mut()
                        .insert(host_of(&url).to_string());
                }
            }
            false
        });

        let browser = self.clone();
        engine.connect_load_changed(move |engine, event| {
            let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
            if event == LoadEvent::Committed && url.starts_with("https://") {
                browser.https.tried.borrow_mut().remove(host_of(&url));
            }
        });

        // A bad certificate is never offered over plain HTTP: someone may be
        // reading the connection
        let browser = self.clone();
        engine.connect_load_failed_with_tls_errors(move |engine, url, _, problems| {
            browser.https.tried.borrow_mut().remove(host_of(url));
            browser
                .https
                .broken
                .borrow_mut()
                .insert(host_of(url).to_string());
            log::warn!("Blocked a page with a bad certificate");
            engine.load_alternate_html(&certificate_page(host_of(url), problems), url, None);
            true
        });

        let browser = self.clone();
        engine.connect_load_failed(move |engine, _, url, error| {
            // A plain HTTP request stopped by the rules: try HTTPS instead
            if browser.must_upgrade(url) {
                let (engine, secure) = (engine.clone(), browser.upgrade_url(url.into()));
                glib::idle_add_local_once(move || engine.load_uri(&secure));
                return true;
            }
            if error.matches(NetworkError::Cancelled)
                || !url.starts_with("https://")
                || !browser.https.tried.borrow_mut().remove(host_of(url))
            {
                return false;
            }
            let plain = url.replacen("https://", "http://", 1);
            browser.owner(engine).ask_insecure(engine.clone(), plain);
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificate_page_names_the_problem_and_escapes_the_host() {
        let page = certificate_page("a<b>.test", TlsCertificateFlags::EXPIRED);
        assert!(page.contains("has expired") && page.contains("a&lt;b&gt;.test"));
        assert!(!page.contains("Continue"));
    }

    #[test]
    fn rules_upgrade_and_exempt_allowed_hosts() {
        let allowed = HashSet::from(["old.test".to_string()]);
        let json: serde_json::Value = serde_json::from_str(&rules(&allowed)).unwrap();
        let list = json.as_array().unwrap();
        assert_eq!(list[0]["action"]["type"], "make-https");
        assert_eq!(
            list.last().unwrap()["trigger"]["url-filter"],
            r"^http://old\.test/"
        );
    }
}
