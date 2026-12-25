use crate::assets;
use crate::search::{load_selected, save_selected, SearchEngine, ENGINES};
use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};

pub fn show_engine(entry: &gtk::Entry, engine: &SearchEngine) {
    entry.set_icon_from_pixbuf(gtk::EntryIconPosition::Primary, assets::pixbuf(engine.icon).as_ref());
    entry.set_icon_tooltip_text(gtk::EntryIconPosition::Primary, Some("Change search engine"));
    entry.set_placeholder_text(Some(&format!("Search {} or type a URL", engine.name)));
}

// Returns the selected engine and the menu to pick another one
pub fn attach(address_bar: &gtk::Entry) -> (Rc<Cell<usize>>, gtk::Menu) {
    let selected = Rc::new(Cell::new(load_selected()));
    show_engine(address_bar, &ENGINES[selected.get()]);

    let menu = gtk::Menu::new();
    for (index, engine) in ENGINES.iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let image = gtk::Image::from_pixbuf(assets::pixbuf(engine.icon).as_ref());
        row.pack_start(&image, false, false, 0);
        row.pack_start(&gtk::Label::new(Some(engine.name)), false, false, 0);
        let item = gtk::MenuItem::new();
        item.add(&row);
        let (entry, selected) = (address_bar.clone(), selected.clone());
        item.connect_activate(move |_| {
            selected.set(index);
            show_engine(&entry, &ENGINES[index]);
            save_selected(index);
        });
        menu.append(&item);
    }
    menu.show_all();
    (selected, menu)
}