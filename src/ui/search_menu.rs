// Search engine picker on the address bar icon
use super::{
    panel,
    widgets::{menu_row, symbol},
};
use crate::assets;
use crate::search::{ENGINES, SearchEngine, load_selected, save_selected};
use gtk::{glib, prelude::*};
use std::{cell::Cell, rc::Rc};

pub fn show_engine(entry: &gtk::Entry, engine: &SearchEngine) {
    entry.set_icon_from_pixbuf(
        gtk::EntryIconPosition::Primary,
        assets::pixbuf(engine.icon).as_ref(),
    );
    entry.set_icon_tooltip_text(
        gtk::EntryIconPosition::Primary,
        Some("Change search engine"),
    );
    entry.set_placeholder_text(Some(&format!("Search {} or type a URL", engine.name)));
}

// Show the saved engine and return the selection
pub fn attach(address_bar: &gtk::Entry) -> Rc<Cell<usize>> {
    let selected = Rc::new(Cell::new(load_selected()));
    show_engine(address_bar, &ENGINES[selected.get()]);
    selected
}

pub fn show(address_bar: &gtk::Entry, selected: &Rc<Cell<usize>>) {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    list.style_context().add_class("engine-list");
    list.set_size_request(220, -1);
    for (index, engine) in ENGINES.iter().enumerate() {
        let image = gtk::Image::from_pixbuf(assets::pixbuf(engine.icon).as_ref());
        // Check mark on the engine in use
        let active = index == selected.get();
        let check = active.then(|| symbol("object-select-symbolic").upcast::<gtk::Widget>());
        let row = menu_row(Some(&image), engine.name, check.as_ref());
        if active {
            row.style_context().add_class("active");
        }
        let (entry, selected) = (address_bar.clone(), selected.clone());
        row.connect_clicked(move |_| {
            selected.set(index);
            show_engine(&entry, &ENGINES[index]);
            save_selected(index);
            glib::idle_add_local_once(panel::close);
        });
        list.add(&row);
    }
    panel::open(address_bar, &list, false, "engine-open");
}
