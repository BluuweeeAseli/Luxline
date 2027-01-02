// All windows of this program. A tab can move to another window without
// loading again, so handlers ask which window a widget is in right now
use super::Browser;
use gtk::{glib, prelude::*};
use std::cell::RefCell;

thread_local! {
    static WINDOWS: RefCell<Vec<Browser>> = const { RefCell::new(Vec::new()) };
}

impl Browser {
    pub fn register(&self) {
        WINDOWS.with(|w| w.borrow_mut().push(self.clone()));
    }

    pub fn all() -> Vec<Browser> {
        WINDOWS.with(|w| w.borrow().clone())
    }

    pub fn show_window(&self) {
        self.window.show();
    }

    // The window that holds `widget` now; `self` when it is in none
    pub(super) fn owner(&self, widget: &impl IsA<gtk::Widget>) -> Browser {
        let top = widget.toplevel();
        Self::all()
            .into_iter()
            .find(|b| top.as_ref() == Some(b.window.upcast_ref()))
            .unwrap_or_else(|| self.clone())
    }

    // True when the window may close. Closing the last one ends the program
    pub fn close_window(&self) -> bool {
        if !self.confirm_close() {
            return false;
        }
        // Remember its pinned tabs, so another window does not erase them
        let pinned: Vec<String> = self
            .tabs
            .borrow()
            .iter()
            .filter(|t| t.pinned)
            .filter_map(|t| t.address())
            .collect();
        let left = WINDOWS.with(|w| {
            let mut windows = w.borrow_mut();
            windows.retain(|b| b.window != self.window);
            windows.len()
        });
        if left == 0 {
            gtk::main_quit();
        } else {
            self.kept_pinned.borrow_mut().extend(pinned);
            // Taken now, so nothing acts on them while the window is destroyed.
            // Freed after GTK has finished closing it
            let tabs = self.tabs.take();
            glib::idle_add_local_once(move || drop(tabs));
        }
        true
    }

    // Windows whose last tab was moved to another one
    pub(super) fn close_empty_windows() {
        for browser in Self::all() {
            if browser.tabs.borrow().is_empty() {
                WINDOWS.with(|w| w.borrow_mut().retain(|b| b.window != browser.window));
                // SAFETY: nothing in it is used again
                unsafe { browser.window.destroy() }
            }
        }
    }

    // "Exit" closes every window
    pub fn quit(&self) {
        for browser in Self::all() {
            browser.window.close();
        }
    }
}
