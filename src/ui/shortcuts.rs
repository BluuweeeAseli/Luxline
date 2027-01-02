use crate::{browser::Browser, navigation::is_private};
use gtk::prelude::*;

// Keyboard shortcuts that use Ctrl
pub fn connect(window: &gtk::ApplicationWindow, browser: &Browser) {
    let browser = browser.clone();
    window.connect_key_press_event(move |_, key| {
        if !key.state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            return gtk::glib::Propagation::Proceed;
        }
        let shift = key.state().contains(gtk::gdk::ModifierType::SHIFT_MASK);
        match key.keyval().to_lower() {
            gtk::gdk::keys::constants::t => browser.new_tab(),
            gtk::gdk::keys::constants::w => browser.close_current_tab(),
            gtk::gdk::keys::constants::l => browser.focus_address_bar(),
            gtk::gdk::keys::constants::d => browser.toggle_bookmark(),
            gtk::gdk::keys::constants::n => browser.new_window(shift),
            gtk::gdk::keys::constants::h if !is_private() => browser.open_history(),
            gtk::gdk::keys::constants::j if !is_private() => browser.open_downloads(),
            _ => return gtk::glib::Propagation::Proceed,
        }
        gtk::glib::Propagation::Stop
    });
}
