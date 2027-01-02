// Menu behind the toolbar button. It is a panel, not a GTK menu: a GTK menu
// grabs the mouse, which stops the hints of the other toolbar buttons
use super::{
    panel,
    widgets::{menu_row, symbol},
};
use crate::{browser::Browser, data::bookmarks, data::history, navigation::is_private, update};
use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

const OPEN_CLASS: &str = "menu-open";
const MENU_PADDING: i32 = 4; // same as `.panel-menu` in base.css
// Moving the pointer across another row on the way to a submenu must not close it
const HOVER_DELAY: Duration = Duration::from_millis(220);

// Which submenu is open, and which hover is the latest
#[derive(Clone, Default)]
struct Side {
    hover: Rc<Cell<u32>>,
    row: Rc<RefCell<Option<gtk::Button>>>,
}

impl Side {
    // Open the submenu of `row`, or close the open one when there is none
    fn show(&self, row: Option<&gtk::Button>, content: Option<&gtk::Box>) {
        self.hover.set(self.hover.get() + 1);
        if let Some(old) = self.row.take() {
            old.style_context().remove_class("active");
        }
        let top = row
            .and_then(|row| {
                let menu = row.parent()?;
                row.translate_coordinates(&menu, 0, 0)
            })
            // The submenu has the same padding above its first row
            .map_or(0, |(_, y)| y - MENU_PADDING);
        if let Some(row) = row {
            row.style_context().add_class("active");
            *self.row.borrow_mut() = Some(row.clone());
        }
        panel::show_side(content, top);
    }

    fn later(&self, run: impl FnOnce(&Side) + 'static) {
        let id = self.hover.get() + 1;
        self.hover.set(id);
        let side = self.clone();
        glib::timeout_add_local_once(HOVER_DELAY, move || {
            // The menu may have been closed in the meantime
            if side.hover.get() == id && panel::is_open(OPEN_CLASS) {
                run(&side);
            }
        });
    }
}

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

// Row of the main menu: pointing at it closes an open submenu
fn plain(row: gtk::Button, side: &Side) -> gtk::Button {
    let side = side.clone();
    row.connect_enter_notify_event(move |_, _| {
        side.later(|side| side.show(None, None));
        glib::Propagation::Proceed
    });
    row
}

// A submenu card
fn card() -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.style_context().add_class("panel-menu");
    card.set_size_request(280, -1);
    card
}

// Row that opens a submenu beside the menu, on click or when pointed at
fn link(text: &str, side: &Side, build: impl Fn() -> gtk::Box + 'static) -> gtk::Button {
    let arrow = symbol("go-next-symbolic");
    let row = menu_row(None, text, Some(arrow.upcast_ref()));
    let build = Rc::new(build);
    let open = {
        let (row, build) = (row.downgrade(), build.clone());
        move |side: &Side| {
            let Some(row) = row.upgrade() else {
                return;
            };
            if side.row.borrow().as_ref() != Some(&row) {
                side.show(Some(&row), Some(&build()));
            }
        }
    };
    let (s, now) = (side.clone(), open.clone());
    row.connect_clicked(move |_| now(&s));
    let s = side.clone();
    row.connect_enter_notify_event(move |_, _| {
        let open = open.clone();
        s.later(move |side| open(side));
        glib::Propagation::Proceed
    });
    row
}

fn separator(page: &gtk::Box) {
    page.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
}

// Pointing at a submenu keeps it open
fn keep_open(card: &gtk::Box, side: &Side) {
    for row in card.children() {
        let hover = side.hover.clone();
        row.connect_local("enter-notify-event", false, move |_| {
            hover.set(hover.get() + 1); // cancels a pending change
            Some(false.to_value())
        });
    }
}

// Built each time, so the list is current
fn bookmark_list(browser: &Browser, side: &Side) -> gtk::Box {
    let list = card();
    let urls = bookmarks::list();
    for url in &urls {
        let target = url.clone();
        list.add(&action(url, "", browser, move |b| b.navigate(&target)));
    }
    if urls.is_empty() {
        let empty = menu_row(None, "No bookmarks yet", None);
        empty.set_sensitive(false);
        list.add(&empty);
    }
    keep_open(&list, side);
    list
}

fn history_list(browser: &Browser, side: &Side) -> gtk::Box {
    let list = card();
    list.add(&action("Open history page", "Ctrl+H", browser, |b| {
        b.open_history()
    }));
    separator(&list);
    for visit in history::list().into_iter().take(8) {
        let text = if visit.title.is_empty() {
            &visit.url
        } else {
            &visit.title
        };
        let target = visit.url.clone();
        list.add(&action(text, "", browser, move |b| b.navigate(&target)));
    }
    keep_open(&list, side);
    list
}

fn build(browser: &Browser) -> gtk::Box {
    let side = Side::default();
    let main = card();
    main.set_size_request(260, -1);
    let row =
        |text: &str, keys: &str, run: fn(&Browser)| plain(action(text, keys, browser, run), &side);

    if let Some(version) = update::available() {
        main.add(&row(&format!("Update available: {version}"), "", |b| {
            if let Err(e) = b.open_tab(Some(update::PAGE.into())) {
                log::error!("Failed to open the release page: {e}");
            }
        }));
        separator(&main);
    }
    main.add(&row("New tab", "Ctrl+T", |b| b.new_tab()));
    main.add(&row("New window", "Ctrl+N", |b| b.new_window(false)));
    main.add(&row("New private window", "Ctrl+Shift+N", |b| {
        b.new_window(true)
    }));
    separator(&main);
    let (b, s) = (browser.clone(), side.clone());
    main.add(&link("Bookmarks", &side, move || bookmark_list(&b, &s)));

    if !is_private() {
        main.add(&row("Downloads", "Ctrl+J", |b| b.open_downloads()));
        let (b, s) = (browser.clone(), side.clone());
        main.add(&link("History", &side, move || history_list(&b, &s)));
    }

    separator(&main);
    if !is_private() {
        main.add(&row("Settings", "", |b| b.open_settings("shields")));
    }
    main.add(&row("Exit", "", |b| b.quit()));
    main
}

pub fn attach(button: &gtk::Button, browser: &Browser) {
    let browser = browser.clone();
    button.connect_clicked(move |button| {
        let menu = build(&browser);
        // Idle: a second click closes the panel while this button is in use
        let button = button.clone();
        glib::idle_add_local_once(move || panel::open(&button, &menu, true, OPEN_CLASS));
    });
}
