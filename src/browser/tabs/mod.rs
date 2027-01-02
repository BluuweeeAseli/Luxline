// The tab list: the `Tab` type, opening tabs and switching between them
mod carry;
mod close;
mod create;
mod detach;
mod drag;
mod layout;
mod page;
mod pin;
pub(super) mod rules;
pub(super) use drag::Slide;

use super::{Browser, pinned, tab_icon::TabIcon};
use crate::data::settings;
use gtk::prelude::*;
use webkit2gtk::WebViewExt;
use wry::{NewWindowResponse, WebView, WebViewExtUnix};

const ANIMATION_MS: u32 = 180;

// One tab = one GTK container holding one webview
pub(super) struct Tab {
    pub(super) page: gtk::Box,
    pub(super) webview: WebView, // must be stored, dropping it destroys the web page
    pub(super) button: gtk::EventBox, // the tab in the title bar
    pub(super) icon: TabIcon,
    pub(super) revealer: gtk::Revealer, // animates open and close
    content: gtk::Box,
    pub(super) title: gtk::Label,
    close_button: gtk::Button,
    pub(super) pinned: bool,
    pub(super) restored_url: Option<String>, // saved address, until it has loaded
    // Address bar state of this tab
    pub(super) draft: Option<String>,
    pub(super) address_focused: bool,
    pub(super) selection: (i32, i32),
    pub(super) search: Option<usize>, // search engine locked to this tab
    anim: Option<i32>,                // current width while pinning or unpinning
    pub(super) blocked: std::collections::HashSet<String>,
    pub(super) last_active: std::time::Instant,
    pub(super) sleeping: bool,
    pub(super) group: usize, // tabs that may share one page process
}

impl Tab {
    // Address of the tab, also while its page is not loaded
    pub(super) fn address(&self) -> Option<String> {
        let current = self.webview.webview().uri().map(|u| u.to_string());
        rules::pinned_address(current, self.restored_url.as_deref())
    }
}

// What a new tab starts with
pub(super) enum Start<'a> {
    Empty,
    Address(String),
    FromPage(&'a webkit2gtk::WebView), // WebKit loads it itself
    Nothing,                           // loaded when the tab is opened
}

impl Browser {
    pub fn new_tab(&self) {
        if let Err(e) = self.open_tab(None) {
            log::error!("Failed to open tab: {e}");
            return;
        }
        // Short loading animation while the tab slides in
        let tabs = self.tabs.borrow();
        if let Some(tab) = tabs.last() {
            tab.icon.intro(&tab.webview.webview(), self.dark.clone());
        }
    }

    // Open a new tab. `url = None` means an empty tab.
    pub fn open_tab(&self, url: Option<String>) -> wry::Result<()> {
        // Addresses opened by the app are upgraded before the first request
        let start = match url {
            Some(url) => Start::Address(self.upgrade_url(url)),
            None => Start::Empty,
        };
        self.create_tab(start).map(|_| ())
    }

    // Bring back the pinned tabs, then open the first normal tab. Addresses
    // load once the HTTPS rules are active
    pub fn open_first_tab(&self, url: Option<String>) -> wry::Result<()> {
        let mut pending = Vec::new();
        let lazy = settings::get("lazy_tabs", "off") == "on";
        for saved in pinned::load() {
            let start = if lazy { Start::Nothing } else { Start::Empty };
            let engine = self.create_tab(start)?;
            let index = self.tabs.borrow().len() - 1;
            if let Some(tab) = self.tabs.borrow_mut().get_mut(index) {
                tab.restored_url = Some(saved.clone());
                tab.address_focused = false;
            }
            self.set_pinned(index, true);
            if lazy {
                // `set_pinned` may have moved it
                let position = self
                    .tabs
                    .borrow()
                    .iter()
                    .position(|t| t.webview.webview() == engine);
                if let Some(position) = position {
                    self.show_unloaded(position, &saved);
                }
            } else {
                pending.push((engine, saved));
            }
        }
        let engine = self.create_tab(Start::Empty)?;
        // Opening the other tabs copied the address bar focus to the pinned ones
        for tab in self.tabs.borrow_mut().iter_mut().filter(|t| t.pinned) {
            tab.address_focused = false;
        }
        if let Some(url) = url {
            // There is a page to show, so the address bar must not take the focus
            if let Some(tab) = self.tabs.borrow_mut().last_mut() {
                tab.address_focused = false;
            }
            engine.grab_focus();
            pending.push((engine, url));
        }
        self.watch_inactive_tabs();
        self.build_https_filter(move |browser| {
            for (engine, url) in pending {
                engine.load_uri(&browser.upgrade_url(url));
            }
        });
        Ok(())
    }

    // target="_blank" links and window.open()
    fn open_from_page(&self, url: &str, opener: &webkit2gtk::WebView) -> NewWindowResponse {
        if !rules::page_may_open(url, &Self::url_of(opener)) {
            return NewWindowResponse::Deny;
        }
        match self.create_tab(Start::FromPage(opener)) {
            Ok(webview) => NewWindowResponse::Create { webview },
            Err(e) => {
                log::error!("Failed to open tab: {e}");
                NewWindowResponse::Deny
            }
        }
    }

    pub(super) fn switch_to(&self, page: &gtk::Widget) {
        self.save_address_state();
        self.stack.set_visible_child(page);
    }

    // Position of a page in the tab list
    pub(super) fn index_of(&self, page: &gtk::Widget) -> Option<usize> {
        self.tabs
            .borrow()
            .iter()
            .position(|tab| tab.page.upcast_ref::<gtk::Widget>() == page)
    }
}
