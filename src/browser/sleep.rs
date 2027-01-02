// "Sleep inactive tabs": the page process of a tab that has not been looked at
// for a while is ended to free memory. The page loads again when it is opened
use super::{
    Browser,
    tabs::{
        Tab,
        rules::{SleepState, tabs_to_sleep},
    },
};
use crate::{data::settings, navigation::host_of};
use gtk::{glib, prelude::*};
use std::cell::Cell;
use webkit2gtk::{FaviconDatabaseExt, WebContextExt, WebViewExt};
use wry::WebViewExtUnix;

const CHECK_EVERY_SECS: u32 = 30;

thread_local! {
    static NEXT_GROUP: Cell<usize> = const { Cell::new(0) };
}

// Tabs opened by a page can share its process, so they form one group
pub(super) fn new_group() -> usize {
    NEXT_GROUP.with(|next| {
        next.set(next.get() + 1);
        next.get()
    })
}

impl Tab {
    fn sleep_state(&self, current: Option<&gtk::Widget>) -> SleepState {
        let engine = self.webview.webview();
        SleepState {
            group: self.group,
            sleeping: self.sleeping,
            current: current == Some(self.page.upcast_ref()),
            pinned: self.pinned,
            web_page: engine.uri().is_some_and(|u| u.starts_with("http")),
            loading: engine.is_loading(),
            playing_audio: engine.is_playing_audio(),
            idle_secs: self.last_active.elapsed().as_secs(),
        }
    }

    // Mark the tab as asleep: the site's icon turns grey
    fn fall_asleep(&mut self) {
        self.sleeping = true;
        self.button.style_context().add_class("sleeping");
        self.icon.sleep();
        let name = self
            .button
            .tooltip_text()
            .unwrap_or_else(|| "New Tab".into());
        self.button
            .set_tooltip_text(Some(&format!("{name} (sleeping)")));
    }
}

impl Browser {
    // A restored tab that is only loaded when it is opened
    pub(super) fn show_unloaded(&self, index: usize, url: &str) {
        let (engine, icon) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.get_mut(index) else {
                return;
            };
            let name = host_of(url);
            tab.title.set_text(name);
            tab.button.set_tooltip_text(Some(name));
            tab.fall_asleep();
            (tab.webview.webview(), tab.icon.clone())
        };
        // The icon saved on an earlier visit
        let Some(database) = engine.context().and_then(|c| c.favicon_database()) else {
            return;
        };
        database.favicon(url, gtk::gio::Cancellable::NONE, move |found| {
            if let Ok(surface) = found {
                icon.show_saved(surface);
            }
        });
    }

    pub(super) fn watch_inactive_tabs(&self) {
        let browser = self.clone();
        glib::timeout_add_seconds_local(CHECK_EVERY_SECS, move || {
            if settings::get("sleep_tabs", "off") == "on" {
                browser.sleep_inactive_tabs();
            }
            glib::ControlFlow::Continue
        });
    }

    fn sleep_inactive_tabs(&self) {
        // Tabs that share a process can be in different windows
        let windows = Self::all();
        let mut states = Vec::new();
        let mut places = Vec::new();
        for (window, browser) in windows.iter().enumerate() {
            let current = browser.stack.visible_child();
            for (index, tab) in browser.tabs.borrow().iter().enumerate() {
                states.push(tab.sleep_state(current.as_ref()));
                places.push((window, index));
            }
        }
        let engines: Vec<_> = tabs_to_sleep(&states)
            .into_iter()
            .map(|found| {
                let (window, index) = places[found];
                let tab = &mut windows[window].tabs.borrow_mut()[index];
                tab.fall_asleep();
                tab.webview.webview()
            })
            .collect();
        // The list must not be borrowed while WebKit runs its handlers
        for engine in engines {
            engine.terminate_web_process();
        }
    }

    // Load the page of a sleeping tab again
    pub(super) fn wake(&self, index: usize) {
        let (engine, icon, address) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.get_mut(index).filter(|tab| tab.sleeping) else {
                return;
            };
            tab.sleeping = false;
            tab.button.style_context().remove_class("sleeping");
            if let Some(name) = tab.button.tooltip_text() {
                let name = name.trim_end_matches(" (sleeping)");
                tab.button.set_tooltip_text(Some(name));
            }
            (tab.webview.webview(), tab.icon.clone(), tab.address())
        };
        icon.wake(&engine, self.dark.get());
        // A tab that was never loaded has nothing to reload
        match address.filter(|_| engine.uri().is_none()) {
            Some(url) => engine.load_uri(&self.upgrade_url(url)),
            None => engine.reload(),
        }
    }
}
