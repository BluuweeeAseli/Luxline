// "Sleep inactive tabs": the page process of a tab that has not been looked at
// for a while is ended to free memory. The page loads again when it is opened
use super::{tabs::Tab, Browser};
use crate::settings;
use gtk::{glib, prelude::*};
use std::{cell::Cell, collections::HashSet};
use webkit2gtk::WebViewExt;
use wry::WebViewExtUnix;

const SLEEP_AFTER_SECS: u64 = 10 * 60;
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
    fn can_sleep(&self, current: Option<&gtk::Widget>) -> bool {
        if self.sleeping {
            return true;
        }
        let engine = self.webview.webview();
        let web_page = engine.uri().is_some_and(|u| u.starts_with("http"));
        current != Some(self.page.upcast_ref())
            && !self.pinned // pinned tabs are often chats and players
            && web_page
            && !engine.is_loading()
            && !engine.is_playing_audio()
            && self.last_active.elapsed().as_secs() >= SLEEP_AFTER_SECS
    }
}

impl Browser {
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
        let current = self.stack.visible_child();
        let engines: Vec<_> = {
            let mut tabs = self.tabs.borrow_mut();
            // Ending a shared process would also empty the other tabs of the
            // group, so a group sleeps only when all of its tabs can
            let busy: HashSet<usize> = tabs
                .iter()
                .filter(|tab| !tab.can_sleep(current.as_ref()))
                .map(|tab| tab.group)
                .collect();
            tabs.iter_mut()
                .filter(|tab| !tab.sleeping && !busy.contains(&tab.group))
                .map(|tab| {
                    tab.sleeping = true;
                    tab.button.style_context().add_class("sleeping");
                    tab.icon.sleep();
                    tab.webview.webview()
                })
                .collect()
        };
        // The list must not be borrowed while WebKit runs its handlers
        for engine in engines {
            engine.terminate_web_process();
        }
    }

    // Load the page of a sleeping tab again
    pub(super) fn wake(&self, index: usize) {
        let (engine, icon) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.get_mut(index).filter(|tab| tab.sleeping) else {
                return;
            };
            tab.sleeping = false;
            tab.button.style_context().remove_class("sleeping");
            (tab.webview.webview(), tab.icon.clone())
        };
        icon.wake(&engine, self.dark.get());
        engine.reload();
    }
}
