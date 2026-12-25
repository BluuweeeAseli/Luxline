use crate::browser::Browser;
use gtk::prelude::*;

// Ctrl+T new tab, Ctrl+W close tab, Ctrl+L focus address bar
pub fn connect(window: &gtk::ApplicationWindow, browser: &Browser) {
    let browser = browser.clone();
    window.connect_key_press_event(move |_, key| {
        if !key.state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            return gtk::glib::Propagation::Proceed;
        }
        match key.keyval().to_lower() {
            gtk::gdk::keys::constants::t => browser.new_tab(),
            gtk::gdk::keys::constants::w => browser.close_current_tab(),
            gtk::gdk::keys::constants::l => browser.focus_address_bar(),
            gtk::gdk::keys::constants::n => browser
                .new_window(key.state().contains(gtk::gdk::ModifierType::SHIFT_MASK)),
            _ => return gtk::glib::Propagation::Proceed,
        }
        gtk::glib::Propagation::Stop
    });
}
