mod panel;
mod rules;
mod store;

use super::{
    Browser,
    lists::{self, LISTS},
};
use crate::{
    data::settings,
    data::storage::{config_file, data_file, write},
    navigation::is_private,
    navigation::site_of,
};
use adblock::{FilterSet, lists::ParseOptions};
use gtk::glib::{self, translate::ToGlibPtr};
use rules::{Site, format_sites, parse_sites};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashMap, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    sync::mpsc,
    time::Duration,
};
use store::load;
pub(super) use store::{Done, save};
use webkit2gtk::{
    CookieAcceptPolicy, CookieManagerExt, SettingsExt, UserContentManagerExt, WebContextExt,
    WebViewExt,
};
use webkit2gtk_sys as ffi;
use wry::WebViewExtUnix;

// Sites without their own choice follow the Settings page
fn default_site() -> Site {
    Site {
        up: true,
        mode: settings::get("mode", "standard"),
        scripts_blocked: settings::get("scripts", "off") == "on",
    }
}

#[derive(Default)]
pub(super) struct Shields {
    filters: RefCell<Vec<(&'static str, *mut ffi::WebKitUserContentFilter)>>,
    sites: RefCell<Option<HashMap<String, Site>>>,
    started: Cell<bool>,
    youtube: OnceCell<webkit2gtk::UserScript>,
}

fn load_sites() -> HashMap<String, Site> {
    parse_sites(&fs::read_to_string(config_file("shields.tsv")).unwrap_or_default())
}

fn cookie_setting() -> String {
    settings::get("cookies", "third")
}

// Filter list text -> WebKit content blocker JSON (slow, runs in a thread)
fn convert(text: &str) -> Option<String> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(text.to_string(), ParseOptions::default());
    let (rules, _) = set.into_content_blocking().ok()?;
    serde_json::to_string(&rules).ok()
}

impl Browser {
    fn filter_done(&self, name: &'static str) -> Done {
        let browser = self.clone();
        Box::new(move |filter| {
            if filter.is_null() {
                log::warn!("Failed to compile filter list: {name}");
                return;
            }
            {
                let mut filters = browser.shields.filters.borrow_mut();
                filters.retain(|f| f.0 != name);
                filters.push((name, filter));
            }
            browser.apply_all();
        })
    }

    // Use the compiled copy on disk; compile only when the list has changed
    fn load_filter(&self, name: &'static str, built_in: &'static str) {
        let text = lists::text(name, built_in);
        if text.is_empty() {
            return;
        }
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let hash = hasher.finish().to_string();
        let mark = data_file(&format!("list-{name}.hash"));
        let cached = fs::read_to_string(&mark).is_ok_and(|old| old == hash);
        let browser = self.clone();
        load(
            if cached { name } else { "missing" },
            Box::new(move |filter| {
                if !filter.is_null() {
                    return browser.filter_done(name)(filter);
                }
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || tx.send(convert(&text)));
                glib::timeout_add_local(Duration::from_millis(200), move || match rx.try_recv() {
                    Ok(Some(json)) => {
                        save(name, json, browser.filter_done(name));
                        let _ = write(&mark, &hash);
                        glib::ControlFlow::Break
                    }
                    Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    _ => glib::ControlFlow::Break,
                });
            }),
        );
    }

    // Called when a list is switched on in Settings
    pub(super) fn enable_list(&self, name: &'static str) {
        let Some(&(_, url, built_in)) = LISTS.iter().find(|l| l.0 == name) else {
            return;
        };
        if !lists::text(name, built_in).is_empty() {
            return self.load_filter(name, built_in);
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || tx.send(lists::download(name, url)));
        let browser = self.clone();
        glib::timeout_add_local(Duration::from_millis(200), move || match rx.try_recv() {
            Ok(true) => {
                browser.load_filter(name, built_in);
                browser.lists_changed();
                glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            _ => glib::ControlFlow::Break,
        });
    }

    pub(super) fn lists_changed(&self) {
        *self.counter.borrow_mut() = None; // rebuilt with the new lists
        self.apply_all();
    }

    pub(super) fn apply_all(&self) {
        let engines: Vec<_> = Self::all()
            .iter()
            .flat_map(|browser| {
                let tabs = browser.tabs.borrow();
                tabs.iter().map(|t| t.webview.webview()).collect::<Vec<_>>()
            })
            .collect();
        for engine in engines {
            self.apply_shields(&engine);
        }
    }

    fn site(&self, host: &str) -> Site {
        let mut sites = self.shields.sites.borrow_mut();
        sites
            .get_or_insert_with(load_sites)
            .get(host)
            .cloned()
            .unwrap_or_else(default_site)
    }

    fn set_site(&self, host: &str, change: impl FnOnce(&mut Site)) {
        let mut sites = self.shields.sites.borrow_mut();
        let sites = sites.get_or_insert_with(load_sites);
        change(sites.entry(host.into()).or_insert_with(default_site));
        if is_private() {
            return; // kept in memory only
        }
        let text = format_sites(sites);
        if let Err(e) = write(&config_file("shields.tsv"), text) {
            log::error!("Failed to save Shields: {e}");
        }
    }

    pub(super) fn blocking_on(&self, url: &str) -> bool {
        self.site(site_of(url)).blocking()
    }

    // Apply the rules of the current site to one tab
    pub(super) fn apply_shields(&self, engine: &webkit2gtk::WebView) {
        if !self.shields.started.replace(true) {
            if !is_private() {
                lists::update_in_background();
            }
            for (name, _, built_in) in LISTS {
                if lists::enabled(name) || name == "annoyance" {
                    self.load_filter(name, built_in);
                }
            }
        }
        if let Some(cookies) = engine.context().and_then(|c| c.cookie_manager()) {
            cookies.set_accept_policy(match cookie_setting().as_str() {
                "all" => CookieAcceptPolicy::Always,
                "none" => CookieAcceptPolicy::Never,
                _ => CookieAcceptPolicy::NoThirdParty,
            });
        }
        self.apply_dns(engine);
        let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
        self.apply_page_rules(engine, &url);
    }

    // Rules that depend on the address being shown or loaded
    pub(super) fn apply_page_rules(&self, engine: &webkit2gtk::WebView, url: &str) {
        let host = site_of(url);
        let site = self.site(host);
        if let Some(settings) = WebViewExt::settings(engine) {
            settings.set_enable_javascript(!site.blocks_scripts(host));
        }
        let Some(manager) = engine.user_content_manager() else {
            return;
        };
        manager.remove_all_filters();
        self.add_https_filter(&manager); // stays on even when Shields are down
        self.apply_fingerprint(&manager, site.up, host);
        let youtube = self.shields.youtube.get_or_init(lists::youtube_script);
        manager.remove_script(youtube);
        if !site.blocking() {
            return;
        }
        manager.add_script(youtube);
        for (name, filter) in self.shields.filters.borrow().iter() {
            if site.uses_list(name, lists::enabled(name)) {
                unsafe {
                    ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, *filter);
                }
            }
        }
    }
}
