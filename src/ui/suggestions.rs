use crate::{browser::Browser, data::bookmarks, data::history, navigation::is_private};
use gtk::{glib, prelude::*};
use std::{cell::RefCell, rc::Rc};

const MAX: usize = 8;

struct Item {
    icon: &'static str,
    title: String,
    url: String,
}

fn matches(text: &str) -> Vec<Item> {
    let query = text.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    // First row: exactly what was typed
    let mut items = vec![Item {
        icon: "edit-find-symbolic",
        title: text.into(),
        url: text.into(),
    }];
    let mut add = |icon: &'static str, title: &str, url: &str| {
        let found = title.to_lowercase().contains(&query) || url.to_lowercase().contains(&query);
        if found && items.len() < MAX && !items.iter().any(|i| i.url == url) {
            items.push(Item {
                icon,
                title: title.into(),
                url: url.into(),
            });
        }
    };
    if !is_private() {
        for page in ["settings", "history", "downloads"] {
            add("emblem-system-symbolic", page, &format!("luxline://{page}"));
        }
    }
    for url in bookmarks::list() {
        add("user-bookmarks-symbolic", &url, &url);
    }
    if !is_private() {
        for visit in history::list() {
            add("document-open-recent-symbolic", &visit.title, &visit.url);
        }
    }
    items
}

fn row(item: &Item) -> gtk::ListBoxRow {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.add(&gtk::Image::from_icon_name(
        Some(item.icon),
        gtk::IconSize::Menu,
    ));
    let label = gtk::Label::new(None);
    let title = glib::markup_escape_text(&item.title);
    if item.title == item.url {
        label.set_markup(&title);
    } else {
        let url = glib::markup_escape_text(&item.url);
        label.set_markup(&format!("{title}  <span alpha='60%'>— {url}</span>"));
    }
    label.set_xalign(0.0);
    label.set_max_width_chars(1); // never wider than the address bar
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.pack_start(&label, true, true, 0);
    let row = gtk::ListBoxRow::new();
    row.set_can_focus(false); // focus stays in the address bar
    row.add(&content);
    row
}

// Dropdown under the address bar, drawn on top of the page
pub fn attach(body: &gtk::Overlay, entry: &gtk::Entry, browser: &Browser) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_widget_name("suggestions");
    panel.set_halign(gtk::Align::Start);
    panel.set_valign(gtk::Align::Start);
    panel.set_no_show_all(true);
    let list = gtk::ListBox::new();
    list.set_can_focus(false);
    list.show();
    panel.pack_start(&list, true, true, 0);
    body.add_overlay(&panel);
    let urls: Rc<RefCell<Vec<String>>> = Rc::default();

    let (b, p, l, u, overlay) = (
        browser.clone(),
        panel.clone(),
        list.clone(),
        urls.clone(),
        body.clone(),
    );
    entry.connect_changed(move |entry| {
        for child in l.children() {
            l.remove(&child);
        }
        // Only react to typing, not to address changes made by the browser
        let items = if b.is_syncing() || !entry.is_focus() {
            Vec::new()
        } else {
            matches(&entry.text())
        };
        *u.borrow_mut() = items.iter().map(|i| i.url.clone()).collect();
        if items.is_empty() {
            p.hide();
            return;
        }
        for item in &items {
            l.add(&row(item));
        }
        l.show_all();
        let (x, _) = entry
            .translate_coordinates(&overlay, 0, 0)
            .unwrap_or((0, 0));
        p.set_margin_start(x);
        p.set_size_request(entry.allocated_width(), -1);
        p.show();
    });

    let (b, p, u) = (browser.clone(), panel.clone(), urls.clone());
    list.connect_row_activated(move |_, row| {
        let url = u.borrow().get(row.index() as usize).cloned();
        p.hide();
        if let Some(url) = url {
            b.navigate(&url);
        }
    });

    let (b, p, l, u) = (browser.clone(), panel.clone(), list, urls);
    entry.connect_key_press_event(move |_, key| {
        use gtk::gdk::keys::constants as keys;
        if !p.is_visible() {
            return glib::Propagation::Proceed;
        }
        let len = u.borrow().len() as i32;
        let selected = l.selected_row().map(|r| r.index());
        match key.keyval() {
            keys::Down | keys::Up if len > 0 => {
                let next = match (selected, key.keyval() == keys::Down) {
                    (None, true) => 0,
                    (None, false) => len - 1,
                    (Some(i), true) => (i + 1) % len,
                    (Some(i), false) => (i + len - 1) % len,
                };
                l.select_row(l.row_at_index(next).as_ref());
                return glib::Propagation::Stop;
            }
            keys::Return | keys::KP_Enter => {
                p.hide();
                let url = selected.and_then(|i| u.borrow().get(i as usize).cloned());
                if let Some(url) = url {
                    b.navigate(&url);
                    return glib::Propagation::Stop;
                }
            }
            keys::Escape => p.hide(),
            _ => {}
        }
        glib::Propagation::Proceed
    });

    entry.connect_focus_out_event(move |_, _| {
        panel.hide();
        glib::Propagation::Proceed
    });
}
