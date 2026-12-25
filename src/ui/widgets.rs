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
