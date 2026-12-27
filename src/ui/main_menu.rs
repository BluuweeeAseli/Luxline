use crate::{bookmarks, browser::Browser, history, navigation::is_private};
use gtk::prelude::*;

// Menu row with its shortcut on the right
fn item(label: &str, shortcut: &str) -> gtk::MenuItem {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 32);
    let keys = gtk::Label::new(Some(shortcut));
    keys.style_context().add_class("dim-label");
    row.pack_start(&gtk::Label::new(Some(label)), false, false, 0);
    row.pack_end(&keys, false, false, 0);
    let item = gtk::MenuItem::new();
    item.add(&row);
    item
}

// Menu row for a page, long text ends with "..."
fn page_item(text: &str, url: &str, browser: &Browser) -> gtk::MenuItem {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_max_width_chars(45);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let entry = gtk::MenuItem::new();
    entry.add(&label);
    let (browser, url) = (browser.clone(), url.to_string());
    entry.connect_activate(move |_| browser.navigate(&url));
    entry
}

fn clear(menu: &gtk::Menu) {
    for child in menu.children() {
        menu.remove(&child);
    }
}

fn fill_bookmarks(menu: &gtk::Menu, browser: &Browser) {
    clear(menu);
    let urls = bookmarks::list();
    for url in &urls {
        menu.append(&page_item(url, url, browser));
    }
    if urls.is_empty() {
        let empty = gtk::MenuItem::with_label("No bookmarks yet");
        empty.set_sensitive(false);
        menu.append(&empty);
    }
    menu.show_all();
}

fn fill_history(menu: &gtk::Menu, browser: &Browser) {
    clear(menu);
    let open = item("Open history page", "Ctrl+H");
    let b = browser.clone();
    open.connect_activate(move |_| b.open_history());
    menu.append(&open);
    menu.append(&gtk::SeparatorMenuItem::new());

    for visit in history::list().into_iter().take(8) {
        let text = if visit.title.is_empty() {
            &visit.url
        } else {
            &visit.title
        };
        menu.append(&page_item(text, &visit.url, browser));
    }
    menu.show_all();
}

pub fn attach(button: &gtk::Button, browser: &Browser) {
    let menu = gtk::Menu::new();
    menu.set_attach_widget(Some(button));

    let new_tab = item("New tab", "Ctrl+T");
    let new_window = item("New window", "Ctrl+N");
    let private_window = item("New private window", "Ctrl+Shift+N");
    let b = browser.clone();
    new_tab.connect_activate(move |_| b.new_tab());
    let b = browser.clone();
    new_window.connect_activate(move |_| b.new_window(false));
    let b = browser.clone();
    private_window.connect_activate(move |_| b.new_window(true));

    let bookmarks_item = gtk::MenuItem::with_label("Bookmarks");
    let saved = gtk::Menu::new();
    bookmarks_item.set_submenu(Some(&saved));
    let history_item = gtk::MenuItem::with_label("History");
    let recent = gtk::Menu::new();
    history_item.set_submenu(Some(&recent));

    menu.append(&new_tab);
    menu.append(&new_window);
    menu.append(&private_window);
    menu.append(&gtk::SeparatorMenuItem::new());
    menu.append(&bookmarks_item);
    let downloads = item("Downloads", "Ctrl+J");
    let b = browser.clone();
    downloads.connect_activate(move |_| b.open_downloads());
    if !is_private() {
        menu.append(&downloads);
    }

    if !is_private() {
        menu.append(&history_item);
    }

    menu.show_all();

    menu.append(&gtk::SeparatorMenuItem::new());
    let settings = item("Settings", "");
    let b = browser.clone();
    settings.connect_activate(move |_| b.open_settings("shields"));
    if !is_private() {
        menu.append(&settings);
    }
    let exit = item("Exit", "");
    let b = browser.clone();
    exit.connect_activate(move |_| b.quit());
    menu.append(&exit);
    menu.show_all();

    // Read the lists again every time the menu opens
    let b = browser.clone();
    menu.connect_show(move |_| {
        fill_bookmarks(&saved, &b);
        fill_history(&recent, &b);
    });

    // Remove the leftover hover color when the menu closes
    let owner = button.clone();
    menu.connect_hide(move |_| {
        owner.unset_state_flags(gtk::StateFlags::PRELIGHT | gtk::StateFlags::ACTIVE);
    });

    button.connect_clicked(move |button| {
        menu.popup_at_widget(
            button,
            gtk::gdk::Gravity::SouthEast,
            gtk::gdk::Gravity::NorthEast,
            None,
        );
    });
}
