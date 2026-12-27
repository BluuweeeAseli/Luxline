use gtk::{gio, glib, prelude::*};
use webkit2gtk::WebViewExt;

pub fn show_icon(entry: &gtk::Entry, url: &str, dark: bool) {
    let position = gtk::EntryIconPosition::Primary;
    if url.starts_with("luxline://") {
        entry.set_icon_from_pixbuf(position, crate::assets::tab_icon(dark).as_ref());
    } else if url.starts_with("https://") {
        entry.set_icon_from_icon_name(position, Some("channel-secure-symbolic"));
    } else {
        entry.set_icon_from_icon_name(position, Some("channel-insecure-symbolic"));
    }
    entry.set_icon_tooltip_text(position, Some("View site information"));
}

fn label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_line_wrap(true);
    label.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_max_width_chars(40);
    label
}

fn certificate_details(certificate: &gio::TlsCertificate) -> gtk::Expander {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let add = |title: &str, value: Option<String>| {
        let value = value.unwrap_or_else(|| "Unknown".into());
        list.pack_start(&label(&format!("{title}\n{value}")), false, false, 0);
    };
    let date = |name: &str| {
        certificate
            .property::<Option<glib::DateTime>>(name)
            .and_then(|d| d.format("%d %B %Y").ok())
            .map(|d| d.to_string())
    };
    add("Issued to", certificate.property("subject-name"));
    add("Issued by", certificate.property("issuer-name"));
    add("Valid from", date("not-valid-before"));
    add("Valid until", date("not-valid-after"));

    if let Some(pem) = certificate.property::<Option<String>>("certificate-pem") {
        let copy = gtk::Button::with_label("Copy certificate (PEM)");
        copy.connect_clicked(move |button| {
            gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&pem);
            button.set_label("Copied ✓");
        });
        list.pack_start(&copy, false, false, 0);
    }

    let expander = gtk::Expander::new(Some("Certificate details"));
    expander.add(&list);
    expander
}

pub fn show(entry: &gtk::Entry, engine: &webkit2gtk::WebView) {
    let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .filter(|host| !host.is_empty())
        .unwrap_or(&url);
    let info = engine.tls_info();

    let status = if url.starts_with("https://") {
        match &info {
            Some((_, errors)) if errors.is_empty() => "Connection is secure",
            Some(_) => "There is a problem with this certificate",
            None => "Certificate information is not available",
        }
    } else if url.starts_with("http://") {
        "Connection is not secure. Do not enter passwords or card numbers."
    } else {
        "This is a local or internal page"
    };

    let local = url.starts_with("luxline://");
    let host = if local { "Luxline" } else { host };
    let status = if local {
        "You're viewing a secure Luxline page"
    } else {
        status
    };

    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_border_width(12);
    content.set_size_request(280, -1);
    content.pack_start(&label(host), false, false, 0);
    content.pack_start(&label(status), false, false, 0);
    if let Some((certificate, _)) = &info {
        content.pack_start(&certificate_details(certificate), false, false, 0);
    }

    let popover = gtk::Popover::new(Some(entry));
    popover.set_widget_name("site-info");
    popover.set_pointing_to(&entry.icon_area(gtk::EntryIconPosition::Primary));
    popover.set_position(gtk::PositionType::Bottom);
    popover.add(&content);

    // Keep the lock icon highlighted while the popup is open
    entry.style_context().add_class("site-open");
    let owner = entry.clone();
    popover.connect_closed(move |popover| {
        owner.style_context().remove_class("site-open");
        let popover = popover.clone();
        // Free the popover after GTK has finished closing it
        glib::idle_add_local_once(move || unsafe { popover.destroy() });
    });

    content.show_all();
    popover.popup();
}
