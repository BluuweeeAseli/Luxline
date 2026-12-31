use gtk::prelude::*;

pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Menu);
    button.set_tooltip_text(Some(tooltip));
    button.set_can_focus(false); // clicking must not take focus from the address bar
    button
}

// The empty parts of this widget can be used to move the window
pub fn draggable(widget: &impl IsA<gtk::Widget>, window: &gtk::ApplicationWindow) -> gtk::EventBox {
    let area = gtk::EventBox::new();
    area.add(widget);
    let window = window.clone();
    area.connect_button_press_event(move |area, event| {
        let (x, y) = event.position();
        // Leave the window edges free for resizing
        let on_edge = !window.is_maximized()
            && ((area.widget_name() == "drag-top" && y < 5.0)
                || x < 5.0
                || x > area.allocated_width() as f64 - 5.0);
        if event.button() != 1 || on_edge {
            return gtk::glib::Propagation::Proceed;
        }
        if event.event_type() == gtk::gdk::EventType::DoubleButtonPress {
            if window.is_maximized() {
                window.unmaximize();
            } else {
                window.maximize();
            }
        } else {
            let (root_x, root_y) = event.root();
            window.begin_move_drag(1, root_x as i32, root_y as i32, event.time());
        }
        gtk::glib::Propagation::Stop
    });
    area.show();
    area
}

// One clickable row of a panel: icon, text, and something on the right
pub fn menu_row(
    icon: Option<&gtk::Image>,
    text: &str,
    end: Option<&gtk::Widget>,
) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    if let Some(icon) = icon {
        content.pack_start(icon, false, false, 0);
    }
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_max_width_chars(40);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.pack_start(&label, true, true, 0);
    if let Some(end) = end {
        content.pack_end(end, false, false, 0);
    }
    let button = gtk::Button::new();
    button.style_context().add_class("menu-row");
    button.add(&content);
    button
}

pub fn symbol(name: &str) -> gtk::Image {
    gtk::Image::from_icon_name(Some(name), gtk::IconSize::Menu)
}
