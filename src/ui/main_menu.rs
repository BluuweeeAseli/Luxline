use crate::{bookmarks, browser::Browser};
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

fn fill_bookmarks(menu: &gtk::Menu, browser: &Browser) {
    for child in menu.children() {
        menu.remove(&child);
    }
    let urls = bookmarks::list();
    for url in &urls {
        let label = gtk::Label::new(Some(url));
        label.set_xalign(0.0);
        label.set_max_width_chars(45);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let entry = gtk::MenuItem::new();
        entry.add(&label);
        let (browser, url) = (browser.clone(), url.clone());
        entry.connect_activate(move |_| browser.navigate(&url));
        menu.append(&entry);
    }
    if urls.is_empty() {
        let empty = gtk::MenuItem::with_label("No bookmarks yet");
        empty.set_sensitive(false);
        menu.append(&empty);
    }
    menu.show_all();
}

pub fn attach(button: &gtk::Button, browser: &Browser) {
    let menu = gtk::Menu::new();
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
    let submenu = gtk::Menu::new();
    bookmarks_item.set_submenu(Some(&submenu));

    menu.append(&new_tab);
    menu.append(&new_window);
    menu.append(&private_window);
    menu.append(&gtk::SeparatorMenuItem::new());
    menu.append(&bookmarks_item);
    menu.show_all();

    // Read the bookmarks again every time the menu opens
    let b = browser.clone();
    menu.connect_show(move |_| fill_bookmarks(&submenu, &b));
    
    // Remove the leftover hover color when the menu closes
    let owner = button.clone();
    menu.connect_hide(move |_| {
        owner.unset_state_flags(gtk::StateFlags::PRELIGHT | gtk::StateFlags::ACTIVE);
    });
    button.connect_clicked(move |button| {
        menu.popup_at_widget(button, gtk::gdk::Gravity::SouthEast, gtk::gdk::Gravity::NorthEast, None);
    });
}