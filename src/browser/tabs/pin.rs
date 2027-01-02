// Pinned tabs: moving between the two groups and saving their addresses
use super::ANIMATION_MS;
use crate::browser::{Browser, pinned};
use gtk::prelude::*;
use std::time::Duration;

impl Browser {
    // Move a tab to the pinned or normal group
    pub(super) fn set_pinned(&self, index: usize, pinned: bool) {
        let mut tabs = self.tabs.borrow_mut();
        let mut tab = tabs.remove(index);
        tab.pinned = pinned;
        let style = tab.button.style_context();
        if pinned {
            style.add_class("pinned");
        } else {
            style.remove_class("pinned");
        }
        let (from, to) = if pinned {
            (&self.normal_box, &self.pinned_box)
        } else {
            (&self.pinned_box, &self.normal_box)
        };
        from.remove(&tab.revealer);
        to.pack_start(&tab.revealer, false, false, 0);
        if !pinned {
            to.reorder_child(&tab.revealer, 0);
        }
        // The border between the groups: last pinned and first normal position
        let pinned_count = tabs.iter().filter(|t| t.pinned).count();
        tabs.insert(pinned_count, tab);
    }

    // Remember which pages are pinned for the next start, in every window
    pub(in crate::browser) fn save_pinned(&self) {
        let mut urls = Vec::new();
        for browser in Self::all() {
            let Ok(tabs) = browser.tabs.try_borrow() else {
                return;
            };
            urls.extend(tabs.iter().filter(|t| t.pinned).filter_map(|t| t.address()));
        }
        urls.extend(self.kept_pinned.borrow().iter().cloned());
        pinned::save(&urls);
    }

    // Move the tab to the other group, then animate its width
    pub(in crate::browser) fn toggle_pin(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        let (from_width, pinned) = {
            let mut tabs = self.tabs.borrow_mut();
            let tab = &mut tabs[index];
            if tab.anim.is_some() {
                return; // already animating
            }
            let from_width = tab.button.allocated_width();
            tab.anim = Some(from_width);
            (from_width, !tab.pinned)
        };
        self.set_pinned(index, pinned);
        self.save_pinned();
        self.resize_tabs();
        self.animate_width(page.clone(), from_width);
    }

    fn animate_width(&self, page: gtk::Widget, from: i32) {
        let browser = self.clone();
        let start = gtk::glib::monotonic_time(); // microseconds
        gtk::glib::timeout_add_local(Duration::from_millis(15), move || {
            let Some(index) = browser.index_of(&page) else {
                return gtk::glib::ControlFlow::Break; // tab was closed
            };
            let elapsed = (gtk::glib::monotonic_time() - start) as f64;
            let t = (elapsed / (ANIMATION_MS as f64 * 1000.0)).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3); // fast start, soft stop
            let (pinned_size, width) = browser.tab_widths();
            let done = t >= 1.0;
            {
                let mut tabs = browser.tabs.borrow_mut();
                let tab = &mut tabs[index];
                let to = if tab.pinned { pinned_size } else { width };
                let now = from as f64 + (to - from) as f64 * eased;
                tab.anim = (!done).then_some(now.round() as i32);
            }
            browser.resize_tabs();
            if done {
                gtk::glib::ControlFlow::Break
            } else {
                gtk::glib::ControlFlow::Continue
            }
        });
    }
}
