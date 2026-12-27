use super::{Browser, context_menu::open_window};
use crate::{bookmarks, navigation::is_private};
use gtk::prelude::*;
use webkit2gtk::WebViewExt;
use wry::WebViewExtUnix;

impl Browser {
    pub(super) fn show_tab_menu(&self, page: &gtk::Widget, event: &gtk::gdk::EventButton) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        let Some(engine) = self.engine_of(page) else {
            return;
        };
        let url = Self::url_of(&engine);

        // Tabs that each "close" item would remove; pinned tabs are kept
        let (mut same, mut others, mut right) = (vec![], vec![], vec![]);
        let (pinned, total) = {
            let tabs = self.tabs.borrow();
            for (i, tab) in tabs.iter().enumerate() {
                if i == index || tab.pinned {
                    continue;
                }
                let target: gtk::Widget = tab.page.clone().upcast();
                if !url.is_empty() && Self::url_of(&tab.webview.webview()) == url {
                    same.push(target.clone());
                }
                if i > index {
                    right.push(target.clone());
                }
                others.push(target);
            }
            (tabs[index].pinned, tabs.len())
        };

        let menu = gtk::Menu::new();
        menu.set_attach_widget(Some(&self.tabs.borrow()[index].button));
        let add = |label: &str, enabled: bool, run: Box<dyn Fn(&Browser)>| {
            let item = gtk::MenuItem::with_label(label);
            item.set_sensitive(enabled);
            let browser = self.clone();
            item.connect_activate(move |_| run(&browser));
            menu.append(&item);
        };
        let line = || menu.append(&gtk::SeparatorMenuItem::new());

        let p = page.clone();
        add(
            "New tab to the right",
            true,
            Box::new(move |b| b.open_beside(&p, None)),
        );
        let (p, u) = (page.clone(), url.clone());
        add(
            "Move tab to new window",
            total > 1 && !u.is_empty(),
            Box::new(move |b| {
                open_window(&u, is_private());
                b.close_tab(&p);
            }),
        );
        line();
        let e = engine.clone();
        add("Reload", true, Box::new(move |_| e.reload()));
        let (p, u) = (page.clone(), url.clone());
        add(
            "Duplicate",
            true,
            Box::new(move |b| b.open_beside(&p, (!u.is_empty()).then(|| u.clone()))),
        );
        let p = page.clone();
        add(
            if pinned { "Unpin" } else { "Pin" },
            true,
            Box::new(move |b| b.toggle_pin(&p)),
        );
        let (e, muted) = (engine.clone(), engine.is_muted());
        add(
            if muted { "Unmute tab" } else { "Mute tab" },
            true,
            Box::new(move |_| e.set_is_muted(!muted)),
        );
        line();
        let p = page.clone();
        add("Close", true, Box::new(move |b| b.close_tab(&p)));
        for (label, targets) in [
            ("Close duplicate tabs", same),
            ("Close other tabs", others),
            ("Close tabs to the right", right),
        ] {
            add(
                label,
                !targets.is_empty(),
                Box::new(move |b| targets.iter().for_each(|t| b.close_tab(t))),
            );
        }
        line();
        let can_reopen = !self.closed.borrow().is_empty();
        add(
            "Reopen closed tab",
            can_reopen,
            Box::new(|b| {
                let last = b.closed.borrow_mut().pop();
                if let Some(url) = last {
                    let _ = b.open_tab(Some(url)).map_err(|e| eprintln!("{e}"));
                }
            }),
        );
        add(
            "Bookmark all tabs",
            true,
            Box::new(|b| {
                let urls: Vec<String> = b
                    .tabs
                    .borrow()
                    .iter()
                    .map(|t| Self::url_of(&t.webview.webview()))
                    .collect();
                for url in urls
                    .iter()
                    .filter(|u| !u.is_empty() && !bookmarks::contains(u))
                {
                    let _ = bookmarks::toggle(url).map_err(|e| eprintln!("{e}"));
                }
            }),
        );
        menu.show_all();
        menu.popup_easy(event.button(), event.time());
    }

    fn open_beside(&self, anchor: &gtk::Widget, url: Option<String>) {
        if let Err(e) = self.open_tab(url) {
            return eprintln!("Failed to open tab: {e}");
        }
        let Some(index) = self.index_of(anchor) else {
            return;
        };
        let mut tabs = self.tabs.borrow_mut();
        let Some(tab) = tabs.pop() else { return };
        let pinned = tabs.iter().filter(|t| t.pinned).count();
        let target = (index + 1).max(pinned);
        self.normal_box
            .reorder_child(&tab.revealer, (target - pinned) as i32);
        tabs.insert(target, tab);
    }
}
