use super::widgets::{icon_button, menu_row, symbol};
use crate::navigation::belongs_to;
use gtk::{gio, glib, prelude::*};
use webkit2gtk::{
    WebViewExt, WebsiteDataManagerExt, WebsiteDataManagerExtManual, WebsiteDataTypes,
};

// Drawn here, as icon themes have nothing like it
fn sliders(dark: bool) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 16, 16).ok()?;
    let cr = gtk::cairo::Context::new(&surface).ok()?;
    let shade = if dark { 0.78 } else { 0.37 };
    cr.set_source_rgb(shade, shade, shade);
    cr.set_line_width(1.5);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    // A knob on the left above, on the right below, each with its line
    for (knob, y, from, to) in [(4.0, 4.5, 8.5, 14.0), (12.0, 11.5, 2.0, 7.5)] {
        cr.new_sub_path();
        cr.arc(knob, y, 2.2, 0.0, 2.0 * std::f64::consts::PI);
        cr.move_to(from, y);
        cr.line_to(to, y);
        cr.stroke().ok()?;
    }
    drop(cr);
    gtk::gdk::pixbuf_get_from_surface(&surface, 0, 0, 16, 16)
}

pub fn show_icon(entry: &gtk::Entry, url: &str, dark: bool, bad_certificate: bool) {
    let position = gtk::EntryIconPosition::Primary;
    if url.starts_with("luxline://") {
        entry.set_icon_from_pixbuf(position, crate::assets::tab_icon(dark).as_ref());
    } else if url.starts_with("https://") && !bad_certificate {
        entry.set_icon_from_pixbuf(position, sliders(dark).as_ref());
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

// Sub-page with a back row on top
fn subpage(stack: &gtk::Stack, name: &str, title: &str) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let back = menu_row(Some(&symbol("go-previous-symbolic")), title, None);
    let s = stack.clone();
    back.connect_clicked(move |_| s.set_visible_child_name("main"));
    page.add(&back);
    stack.add_named(&page, name);
    page
}

fn link(icon: &str, text: &str) -> gtk::Button {
    let arrow = symbol("go-next-symbolic");
    menu_row(Some(&symbol(icon)), text, Some(arrow.upcast_ref()))
}

// Fill the "Cookies and site data" page with what is stored for this host
fn load_site_data(page: &gtk::Box, engine: &webkit2gtk::WebView, host: &str) {
    let status = label("Checking…");
    status.style_context().add_class("panel-text");
    let delete = gtk::Button::with_label("Delete data");
    delete.set_no_show_all(true);
    page.add(&status);
    page.add(&delete);
    let Some(manager) = engine.website_data_manager() else {
        status.set_text("Site data is not available");
        return;
    };
    let host = host.to_string();
    let m = manager.clone();
    manager.fetch(
        WebsiteDataTypes::ALL,
        gio::Cancellable::NONE,
        move |result| {
            let found: Vec<_> = result
                .unwrap_or_default()
                .into_iter()
                .filter(|data| data.name().is_some_and(|name| belongs_to(&host, &name)))
                .collect();
            if found.is_empty() {
                status.set_text("This site has not stored any data");
                return;
            }
            let names: Vec<String> = found
                .iter()
                .filter_map(|d| d.name())
                .map(Into::into)
                .collect();
            status.set_text(&format!(
                "Stored data for {}. Deleting it may sign you out.",
                names.join(", ")
            ));
            delete.show();
            delete.connect_clicked(move |button| {
                let data: Vec<_> = found.iter().collect();
                m.remove(
                    WebsiteDataTypes::ALL,
                    &data,
                    gio::Cancellable::NONE,
                    |result| {
                        if let Err(e) = result {
                            log::error!("Failed to delete site data: {e}");
                        }
                    },
                );
                status.set_text("Site data deleted");
                button.hide();
            });
        },
    );
}

// `site_settings` opens the settings of this site (the Shields panel)
pub fn show(entry: &gtk::Entry, engine: &webkit2gtk::WebView, site_settings: impl Fn() + 'static) {
    let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .filter(|host| !host.is_empty())
        .unwrap_or(&url);
    let info = engine.tls_info();
    let secure = url.starts_with("https://") && info.as_ref().is_some_and(|i| i.1.is_empty());
    let local = url.starts_with("luxline://");

    let status = if local {
        "You're viewing a secure Luxline page"
    } else if secure {
        "Connection is secure"
    } else if url.starts_with("https://") {
        "There is a problem with this certificate"
    } else if url.starts_with("http://") {
        "Connection is not secure"
    } else {
        "This is a local or internal page"
    };

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    let main = gtk::Box::new(gtk::Orientation::Vertical, 2);
    stack.add_named(&main, "main");

    // Header: site name and close button
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = label(if local { "Luxline" } else { host });
    title.style_context().add_class("panel-title");
    header.pack_start(&title, true, true, 0);
    let close = icon_button("window-close-symbolic", "Close");
    close.style_context().add_class("menu-row"); // flat, like the rows
    close.connect_clicked(|_| {
        glib::idle_add_local_once(super::panel::close);
    });
    header.pack_end(&close, false, false, 0);
    main.add(&header);

    if local || !url.starts_with("http") {
        let text = label(status);
        text.style_context().add_class("panel-text");
        main.add(&text);
    } else {
        let icon = if secure {
            "channel-secure-symbolic"
        } else {
            "channel-insecure-symbolic"
        };
        let connection = link(icon, status);
        let s = stack.clone();
        connection.connect_clicked(move |_| s.set_visible_child_name("connection"));
        main.add(&connection);

        let page = subpage(&stack, "connection", "Connection");
        let text = label(if secure {
            "Information you send to this site, such as passwords, is encrypted."
        } else {
            "Do not enter passwords or card numbers on this page."
        });
        text.style_context().add_class("panel-text");
        page.add(&text);
        if let Some((certificate, _)) = &info {
            page.add(&certificate_details(certificate));
        }

        let cookies = link("drive-harddisk-symbolic", "Cookies and site data");
        let data_page = subpage(&stack, "cookies", "Cookies and site data");
        let (s, engine, name) = (
            stack.clone(),
            engine.clone(),
            host.split(':').next().unwrap_or(host).to_string(),
        );
        let loaded = std::cell::Cell::new(false);
        cookies.connect_clicked(move |_| {
            if !loaded.replace(true) {
                load_site_data(&data_page, &engine, &name);
                data_page.show_all();
            }
            s.set_visible_child_name("cookies");
        });
        main.add(&cookies);

        let settings = link("emblem-system-symbolic", "Site settings");
        let open = std::rc::Rc::new(site_settings);
        settings.connect_clicked(move |_| {
            let open = open.clone();
            glib::idle_add_local_once(move || open());
        });
        main.add(&settings);
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.style_context().add_class("panel-menu");
    content.set_size_request(300, -1);
    content.add(&stack);
    super::panel::open(entry, &content, false, "site-open");
}
