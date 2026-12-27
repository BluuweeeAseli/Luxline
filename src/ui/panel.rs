use gtk::{glib, prelude::*};
use std::cell::RefCell;

thread_local! {
    static OPEN: RefCell<Option<(&'static str, gtk::EventBox)>> = const { RefCell::new(None) };
}

pub fn close() {
    if let Some((_, backdrop)) = OPEN.with(|o| o.borrow_mut().take()) {
        unsafe { backdrop.destroy() }
    }
}

// Panel below the address bar, aligned with its left or right edge
pub fn open(
    anchor: &impl IsA<gtk::Widget>,
    entry: &gtk::Entry,
    content: &gtk::Box,
    right: bool,
    class: &'static str,
) {
    let same = OPEN.with(|o| o.borrow().as_ref().is_some_and(|p| p.0 == class));
    close();
    if same {
        return; // a second click on the icon closes the panel
    }
    let Some(overlay) = anchor
        .ancestor(gtk::Overlay::static_type())
        .and_then(|w| w.downcast::<gtk::Overlay>().ok())
    else {
        return;
    };

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.set_widget_name("site-info");
    card.add(content);
    let panel = gtk::EventBox::new();
    panel.add(&card);
    panel.set_valign(gtk::Align::Start);
    panel.connect_button_press_event(|_, _| glib::Propagation::Stop);

    let (x, _) = entry.translate_coordinates(&overlay, 0, 0).unwrap_or((0, 0));
    if right {
        panel.set_halign(gtk::Align::End);
        panel.set_margin_end(overlay.allocated_width() - x - entry.allocated_width());
    } else {
        panel.set_halign(gtk::Align::Start);
        panel.set_margin_start(x);
    }

    // Invisible layer: a click outside the panel closes it
    let backdrop = gtk::EventBox::new();
    backdrop.set_visible_window(false);
    backdrop.add(&panel);
    backdrop.connect_button_press_event(|_, _| {
        glib::idle_add_local_once(close);
        glib::Propagation::Stop
    });

    let window = entry.toplevel();
    let escape = window.as_ref().map(|window| {
        window.connect_local("key-press-event", false, |values| {
            let event = values[1].get::<gtk::gdk::Event>().ok();
            let pressed = event.and_then(|e| e.keyval());
            let handled = pressed == Some(*gtk::gdk::keys::constants::Escape);
            if handled {
                glib::idle_add_local_once(close);
            }
            Some(handled.to_value())
        })
    });
    let escape = RefCell::new(escape);
    let owner = entry.clone();
    owner.style_context().add_class(class);
    backdrop.connect_destroy(move |_| {
        owner.style_context().remove_class(class);
        if let (Some(window), Some(id)) = (window.as_ref(), escape.borrow_mut().take()) {
            window.disconnect(id);
        }
    });

    overlay.add_overlay(&backdrop);
    backdrop.show_all();
    OPEN.with(|o| *o.borrow_mut() = Some((class, backdrop)));
}
