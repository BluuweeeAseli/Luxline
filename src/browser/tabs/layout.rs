// Sharing the title bar between the tabs
use super::{
    Tab,
    rules::{self, TAB_GAP, TAB_HEIGHT, TAB_SPACING},
};
use crate::browser::Browser;
use gtk::prelude::*;

impl Browser {
    // Wait for GTK to finish its layout before changing sizes
    pub fn schedule_resize(&self) {
        let browser = self.clone();
        gtk::glib::idle_add_local_once(move || browser.resize_tabs());
    }

    // Width of a pinned tab and of a normal tab
    pub(super) fn tab_widths(&self) -> (i32, i32) {
        let tabs = self.tabs.borrow();
        let pinned = tabs.iter().filter(|t| t.pinned).count();
        rules::tab_widths(self.strip.allocated_width(), pinned, tabs.len() - pinned)
    }

    // Share the free space between the tabs
    pub(super) fn resize_tabs(&self) {
        let (pinned_size, width) = self.tab_widths();
        let current = self.stack.visible_child();
        let mut x = 0;
        for tab in self.tabs.borrow().iter() {
            let active = current.as_ref() == Some(tab.page.upcast_ref());
            // Layout follows the width on screen, so it changes smoothly
            let size = tab
                .anim
                .unwrap_or(if tab.pinned { pinned_size } else { width });
            tab.apply_layout(size, active);
            if active {
                self.scroller
                    .hadjustment()
                    .clamp_page(x as f64, (x + size) as f64);
            }
            x += size + TAB_SPACING;
        }
    }
}

impl Tab {
    fn apply_layout(&self, size: i32, active: bool) {
        let layout = rules::tab_layout(size, self.pinned, active);
        // The active tab reaches down to the toolbar, its top stays level
        let gap = if active { 0 } else { TAB_GAP };
        let height = TAB_HEIGHT + TAB_GAP - gap;
        if self.button.size_request() != (size, height) {
            self.button.set_size_request(size, height);
            self.button.set_margin_bottom(gap);
            self.content.set_margin_bottom(TAB_GAP - gap); // icon and title stay put
        }
        self.title.set_visible(layout.title);
        self.close_button.set_visible(layout.close_button);
        self.icon.area.set_visible(layout.icon);
        self.content.set_halign(if layout.centered {
            gtk::Align::Center
        } else {
            gtk::Align::Fill
        });
        self.content.set_margin_start(layout.margins.0);
        self.content.set_margin_end(layout.margins.1);
    }
}
