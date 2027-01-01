// Menu behind the toolbar button. It is a panel, not a GTK menu: a GTK menu
// grabs the mouse, which stops the hints of the other toolbar buttons
use super::{
    panel,
    widgets::{menu_row, symbol},
};
use crate::{browser::Browser, data::bookmarks, data::history, navigation::is_private};
use gtk::{glib, prelude::*};

// Row that runs an action and closes the menu
fn action(
    text: &str,
    shortcut: &str,
    browser: &Browser,
    run: impl Fn(&Browser) + 'static,
) -> gtk::Button {
    let keys = gtk::Label::new(Some(shortcut));
    keys.style_context().add_class("dim-label");
    let row = menu_row(None, text, Some(keys.upcast_ref()));
    let browser = browser.clone();
    row.connect_clicked(move |_| {
        panel::close();
        run(&browser);
    });
    row
}

// Row that switches to another page of the menu
fn link(text: &str, stack: &gtk::Stack, page: &'static str) -> gtk::Button {
    let arrow = symbol("go-next-symbolic");
    let row = menu_row(None, text, Some(arrow.upcast_ref()));
    let stack = stack.clone();
    row.connect_clicked(move |_| stack.set_visible_child_name(page));
    row
}

fn page(stack: &gtk::Stack, name: &str, back: Option<&str>) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if let Some(title) = back {
        let arrow = symbol("go-previous-symbolic");
        let row = menu_row(Some(&arrow), title, None);
        let stack = stack.clone();
        row.connect_clicked(move |_| stack.set_visible_child_name("main"));
        page.add(&row);
        page.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
    }
    stack.add_named(&page, name);
    page
}

fn separator(page: &gtk::Box) {
    page.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
}

// Built each time, so bookmarks and history are current
fn build(browser: &Browser) -> gtk::Box {
    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    let main = page(&stack, "main", None);
    main.add(&action("New tab", "Ctrl+T", browser, |b| b.new_tab()));
    main.add(&action("New window", "Ctrl+N", browser, |b| {
        b.new_window(false)
    }));
    main.add(&action(
        "New private window",
        "Ctrl+Shift+N",
        browser,
        |b| b.new_window(true),
    ));
    separator(&main);
    main.add(&link("Bookmarks", &stack, "bookmarks"));

    let saved = page(&stack, "bookmarks", Some("Bookmarks"));
    let urls = bookmarks::list();
    for url in &urls {
        let target = url.clone();
        saved.add(&action(url, "", browser, move |b| b.navigate(&target)));
    }
    if urls.is_empty() {
        let empty = menu_row(None, "No bookmarks yet", None);
        empty.set_sensitive(false);
        saved.add(&empty);
    }

    if !is_private() {
        main.add(&action("Downloads", "Ctrl+J", browser, |b| {
            b.open_downloads()
        }));
        main.add(&link("History", &stack, "history"));
        let recent = page(&stack, "history", Some("History"));
        recent.add(&action("Open history page", "Ctrl+H", browser, |b| {
            b.open_history()
        }));
        separator(&recent);
        for visit in history::list().into_iter().take(8) {
            let text = if visit.title.is_empty() {
                &visit.url
            } else {
                &visit.title
            };
            let target = visit.url.clone();
            recent.add(&action(text, "", browser, move |b| b.navigate(&target)));
        }
    }

    separator(&main);
    if !is_private() {
        main.add(&action("Settings", "", browser, |b| {
            b.open_settings("shields")
        }));
    }
    main.add(&action("Exit", "", browser, |b| b.quit()));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.style_context().add_class("panel-menu");
    content.set_size_request(260, -1);
    content.add(&stack);
    content
}

pub fn attach(button: &gtk::Button, browser: &Browser) {
    let browser = browser.clone();
    button.connect_clicked(move |button| {
        let menu = build(&browser);
        // Idle: a second click closes the panel while this button is in use
        let button = button.clone();
        glib::idle_add_local_once(move || panel::open(&button, &menu, true, "menu-open"));
    });
}
