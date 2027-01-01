use crate::{background, browser::Browser};
use gtk::prelude::*;

fn finish(result: std::io::Result<()>, browser: &Browser) {
    match result {
        Ok(()) => browser.refresh_backgrounds(),
        Err(e) => log::error!("Failed to save background: {e}"),
    }
}

pub fn attach(window: &gtk::ApplicationWindow, button: &gtk::Button, browser: &Browser) {
    let menu = gtk::Menu::new();
    let color = gtk::MenuItem::with_label("Solid color…");
    let image = gtk::MenuItem::with_label("Choose image…");
    let reset = gtk::MenuItem::with_label("Reset to default");

    let (w, b) = (window.clone(), browser.clone());
    color.connect_activate(move |_| {
        let dialog = gtk::ColorChooserDialog::new(Some("Background color"), Some(&w));
        if dialog.run() == gtk::ResponseType::Ok {
            let c = dialog.rgba();
            let byte = |v: f64| (v * 255.0).round() as u8;
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                byte(c.red()),
                byte(c.green()),
                byte(c.blue())
            );
            finish(background::set_color(&hex), &b);
        }
        dialog.close();
    });

    let (w, b) = (window.clone(), browser.clone());
    image.connect_activate(move |_| {
        let dialog = gtk::FileChooserNative::new(
            Some("Choose background image"),
            Some(&w),
            gtk::FileChooserAction::Open,
            Some("Open"),
            Some("Cancel"),
        );
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Images"));
        filter.add_pixbuf_formats();
        dialog.add_filter(filter);
        if dialog.run() == gtk::ResponseType::Accept
            && let Some(path) = dialog.filename()
        {
            finish(background::set_image(&path), &b);
        }
    });

    let b = browser.clone();
    reset.connect_activate(move |_| finish(background::reset(), &b));

    for item in [&color, &image, &reset] {
        menu.append(item);
    }
    menu.show_all();
    button.connect_button_press_event(move |button, event| {
        if event.button() != 1 {
            return gtk::glib::Propagation::Proceed;
        }
        super::panel::track_menu(&menu);
        menu.popup_at_widget(
            button,
            gtk::gdk::Gravity::SouthWest,
            gtk::gdk::Gravity::NorthWest,
            Some(event),
        );
        gtk::glib::Propagation::Stop
    });
}
