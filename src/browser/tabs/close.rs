// Closing tabs
use super::{ANIMATION_MS, rules};
use crate::browser::Browser;
use gtk::prelude::*;
use std::time::Duration;

impl Browser {
    pub fn close_current_tab(&self) {
        if let Some(page) = self.stack.visible_child() {
            self.close_tab(&page);
        }
    }

    // Close a tab. Closing the last one closes the window.
    pub(in crate::browser) fn close_tab(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        if self.tabs.borrow().len() <= 1 {
            self.window.close();
            return;
        }
        // The list must not be borrowed while GTK is running handlers
        let closed = self.tabs.borrow_mut().remove(index);
        if closed.pinned {
            self.save_pinned();
        }

        if let Some(url) = closed.address() {
            self.closed.borrow_mut().push(url);
        }

        if self.stack.visible_child().as_ref() == Some(page) {
            let next = {
                let tabs = self.tabs.borrow();
                tabs[rules::next_after_close(index, tabs.len())]
                    .page
                    .clone()
            };
            self.stack.set_visible_child(&next);
        }
        self.stack.remove(page);

        // Shrink first, then remove the tab from the title bar
        closed.revealer.set_reveal_child(false);
        let tab_box = if closed.pinned {
            self.pinned_box.clone()
        } else {
            self.normal_box.clone()
        };
        let revealer = closed.revealer.clone();
        let browser = self.clone();
        let delay = Duration::from_millis(ANIMATION_MS as u64);
        gtk::glib::timeout_add_local_once(delay, move || {
            tab_box.remove(&revealer);
            browser.schedule_resize();
        });
    }
}
