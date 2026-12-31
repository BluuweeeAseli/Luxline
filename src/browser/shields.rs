mod panel;

use super::{
    Browser,
    lists::{self, LISTS},
};
use crate::{
    navigation::is_private,
    settings,
    storage::{config_file, data_file, write},
};
use adblock::{FilterSet, lists::ParseOptions};
use gtk::{
    gio,
    glib::{self, translate::ToGlibPtr},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashMap, hash_map::DefaultHasher},
    ffi::{CString, c_void},
    fs,
    hash::{Hash, Hasher},
    os::unix::ffi::OsStrExt,
    ptr,
    sync::mpsc,
    time::Duration,
};
use webkit2gtk::{
    CookieAcceptPolicy, CookieManagerExt, SettingsExt, UserContentManagerExt, WebContextExt,
    WebViewExt,
};
use webkit2gtk_sys as ffi;
use wry::WebViewExtUnix;

#[derive(Clone)]
struct Site {
    up: bool,
    mode: String, // "standard", "aggressive" or "allow"
    scripts_blocked: bool,
}

// Sites without their own choice follow the Settings page
impl Default for Site {
    fn default() -> Self {
        Site {
            up: true,
            mode: settings::get("mode", "standard"),
            scripts_blocked: settings::get("scripts", "off") == "on",
        }
    }
}

#[derive(Default)]
pub(super) struct Shields {
    filters: RefCell<Vec<(&'static str, *mut ffi::WebKitUserContentFilter)>>,
    sites: RefCell<Option<HashMap<String, Site>>>,
    started: Cell<bool>,
    youtube: OnceCell<webkit2gtk::UserScript>,
}

fn host_of(url: &str) -> String {
    if !url.starts_with("http") {
        return String::new();
    }
    let rest = url.split("://").nth(1).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

fn load_sites() -> HashMap<String, Site> {
    fs::read_to_string(config_file("shields.tsv"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            let [host, up, mode, scripts] = p[..] else {
                return None;
            };
            let site = Site {
                up: up == "1",
                mode: mode.into(),
                scripts_blocked: scripts == "1",
            };
            Some((host.to_string(), site))
        })
        .collect()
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

// ---- WebKit filter store (not wrapped by the Rust bindings) ----
pub(super) type Done = Box<dyn FnOnce(*mut ffi::WebKitUserContentFilter)>;
type Finish = unsafe extern "C" fn(
    *mut ffi::WebKitUserContentFilterStore,
    *mut gio::ffi::GAsyncResult,
    *mut *mut glib::ffi::GError,
) -> *mut ffi::WebKitUserContentFilter;

unsafe fn finish(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
    get: Finish,
) {
    // SAFETY: `data` is the box created in `load` or `save`, used exactly once
    unsafe {
        let done = Box::from_raw(data as *mut Done);
        let mut error = ptr::null_mut();
        let filter = get(store.cast(), result, &mut error);
        if !error.is_null() {
            glib::ffi::g_error_free(error);
        }
        done(filter);
    }
}

unsafe extern "C" fn loaded(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    unsafe {
        finish(
            store,
            result,
            data,
            ffi::webkit_user_content_filter_store_load_finish,
        )
    }
}

unsafe extern "C" fn saved(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    unsafe {
        finish(
            store,
            result,
            data,
            ffi::webkit_user_content_filter_store_save_finish,
        )
    }
}

fn new_store() -> Option<*mut ffi::WebKitUserContentFilterStore> {
    let folder = CString::new(data_file("filters").as_os_str().as_bytes()).ok()?;
    Some(unsafe { ffi::webkit_user_content_filter_store_new(folder.as_ptr()) })
}

fn load(key: &str, done: Done) {
    let (Some(store), Ok(key)) = (new_store(), CString::new(key)) else {
        return;
    };
    let data = Box::into_raw(Box::new(done));
    unsafe {
        ffi::webkit_user_content_filter_store_load(
            store,
            key.as_ptr(),
            ptr::null_mut(),
            Some(loaded),
            data.cast(),
        );
        glib::gobject_ffi::g_object_unref(store.cast());
    }
}

pub(super) fn save(key: &str, json: String, done: Done) {
    let (Some(store), Ok(key)) = (new_store(), CString::new(key)) else {
        return;
    };
    let source = glib::Bytes::from_owned(json.into_bytes());
    let data = Box::into_raw(Box::new(done));
    unsafe {
        let bytes = ToGlibPtr::<*mut glib::ffi::GBytes>::to_glib_none(&source);
        ffi::webkit_user_content_filter_store_save(
            store,
            key.as_ptr(),
            bytes.0,
            ptr::null_mut(),
            Some(saved),
            data.cast(),
        );
        glib::gobject_ffi::g_object_unref(store.cast());
    }
}

impl Browser {
    fn filter_done(&self, name: &'static str) -> Done {
        let browser = self.clone();
        Box::new(move |filter| {
            if filter.is_null() {
                eprintln!("Failed to compile filter list: {name}");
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
        let engines: Vec<_> = self
            .tabs
            .borrow()
            .iter()
            .map(|t| t.webview.webview())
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
            .unwrap_or_default()
    }

    fn set_site(&self, host: &str, change: impl FnOnce(&mut Site)) {
        let mut sites = self.shields.sites.borrow_mut();
        let sites = sites.get_or_insert_with(load_sites);
        change(sites.entry(host.into()).or_default());
        if is_private() {
            return; // kept in memory only
        }
        let text: String = sites
            .iter()
            .map(|(h, s)| {
                format!(
                    "{h}\t{}\t{}\t{}\n",
                    s.up as u8, s.mode, s.scripts_blocked as u8
                )
            })
            .collect();
        if let Err(e) = write(&config_file("shields.tsv"), text) {
            eprintln!("Failed to save Shields: {e}");
        }
    }

    pub(super) fn blocking_on(&self, url: &str) -> bool {
        let site = self.site(&host_of(url));
        site.up && site.mode != "allow"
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
        let host = host_of(url);
        let site = self.site(&host);
        if let Some(settings) = WebViewExt::settings(engine) {
            // Never block scripts on Luxline's own pages
            let blocked = !host.is_empty() && site.up && site.scripts_blocked;
            settings.set_enable_javascript(!blocked);
        }
        let Some(manager) = engine.user_content_manager() else {
            return;
        };
        manager.remove_all_filters();
        self.add_https_filter(&manager); // stays on even when Shields are down
        self.apply_fingerprint(&manager, site.up, &host);
        let blocking = site.up && site.mode != "allow";
        let youtube = self.shields.youtube.get_or_init(lists::youtube_script);
        manager.remove_script(youtube);
        if !blocking {
            return;
        }
        manager.add_script(youtube);
        for (name, filter) in self.shields.filters.borrow().iter() {
            if lists::enabled(name) || (*name == "annoyance" && site.mode == "aggressive") {
                unsafe {
                    ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, *filter);
                }
            }
        }
    }
}
