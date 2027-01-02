// Moving a tab between windows. The page moves as it is: no reload
use crate::browser::Browser;
use gtk::prelude::*;

impl Browser {
    // Give the tab a window of its own, of the same size as this one
    pub(in crate::browser) fn move_to_new_window(&self, page: &gtk::Widget) {
        if self.index_of(page).is_none() || self.tabs.borrow().len() < 2 {
            return;
        }
        let (width, height) = self.window.size();
        let target = crate::app::open_window(Some(self));
        target.window.set_default_size(width, height);
        target.show_window();
        self.move_tab(page, &target, 0);
    }

    // Move a tab into `target`, at `slot` inside its pinned or normal group.
    // A window left without tabs is closed by `close_empty_windows`
    pub(super) fn move_tab(&self, page: &gtk::Widget, target: &Browser, slot: usize) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        if self.window == target.window {
            return;
        }
        self.save_address_state();
        target.save_address_state();
        // The lists must not be borrowed while GTK is running handlers
        let tab = self.tabs.borrow_mut().remove(index);
        if self.stack.visible_child().as_ref() == Some(page) {
            let next = {
                let tabs = self.tabs.borrow();
                (!tabs.is_empty()).then(|| {
                    tabs[super::rules::next_after_close(index, tabs.len())]
                        .page
                        .clone()
                })
            };
            if let Some(next) = next {
                self.stack.set_visible_child(&next);
            }
        }
        self.stack.remove(page);
        self.slide.forget(&tab.revealer);

        let (from, to) = if tab.pinned {
            (&self.pinned_box, &target.pinned_box)
        } else {
            (&self.normal_box, &target.normal_box)
        };
        from.remove(&tab.revealer);
        to.pack_start(&tab.revealer, false, false, 0);

        let (content, engine, icon, pinned) = (
            tab.page.clone(),
            wry::WebViewExtUnix::webview(&tab.webview),
            tab.icon.clone(),
            tab.pinned,
        );
        {
            let mut tabs = target.tabs.borrow_mut();
            let pinned_count = tabs.iter().filter(|t| t.pinned).count();
            let (first, count) = if pinned {
                (0, pinned_count)
            } else {
                (pinned_count, tabs.len() - pinned_count)
            };
            let slot = slot.min(count);
            to.reorder_child(&tab.revealer, slot as i32);
            tabs.insert(first + slot, tab);
        }
        target.stack.add(&content);
        target.stack.set_visible_child(&content);
        icon.update(&engine, self.dark.get()); // restarts a loading spinner
        if pinned {
            self.save_pinned();
        }
        self.schedule_resize();
        target.schedule_resize();
        target.window.present();
    }
}
