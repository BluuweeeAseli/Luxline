use crate::navigation::is_private;
use gtk::{gio, glib, prelude::*};
use std::rc::Rc;

const BASE: &str = include_str!("../../assets/styles/base.css");
const DARK: &str = include_str!("../../assets/styles/dark.css");
const LIGHT: &str = include_str!("../../assets/styles/light.css");
const PRIVATE: &str = include_str!("../../assets/styles/private.css");

pub struct Theme {
    css: gtk::CssProvider,
    portal: Option<gio::DBusProxy>, // system settings on GNOME, KDE, and others
}

impl Theme {
    pub fn new() -> Rc<Self> {
        let css = gtk::CssProvider::new();
        if let Some(screen) = gtk::gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
            );
        }
        let portal = gio::DBusProxy::for_bus_sync(
            gio::BusType::Session,
            gio::DBusProxyFlags::NONE,
            None,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            gio::Cancellable::NONE,
        )
        .ok();
        Rc::new(Theme { css, portal })
    }

    // 1 = dark, 2 = light, anything else = no preference
    fn portal_preference(&self) -> Option<u32> {
        let params = ("org.freedesktop.appearance", "color-scheme").to_variant();
        let reply = self
            .portal
            .as_ref()?
            .call_sync(
                "Read",
                Some(&params),
                gio::DBusCallFlags::NONE,
                500,
                gio::Cancellable::NONE,
            )
            .ok()?;
        let mut value = reply.child_value(0);

        // Unwrap only while the value really is a variant
        while value.type_() == glib::VariantTy::VARIANT {
            value = value.as_variant()?;
        }
        value.get::<u32>()
    }

    fn is_dark(&self) -> bool {
        match self.portal_preference() {
            Some(1) => true,
            Some(2) => false,
            _ => gtk::Settings::default()
                .and_then(|s| s.gtk_theme_name())
                .is_some_and(|name| name.to_lowercase().contains("dark")),
        }
    }

    fn apply(&self, dark: bool) {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(dark);
        }
        let colors = if is_private() {
            PRIVATE
        } else if dark {
            DARK
        } else {
            LIGHT
        };
        if let Err(e) = self
            .css
            .load_from_data(format!("{colors}\n{BASE}").as_bytes())
        {
            log::error!("Failed to load style: {e}");
        }
    }

    // Apply the system theme now and again every time it changes
    pub fn watch(self: &Rc<Self>, on_change: impl Fn(bool) + 'static) {
        let theme = self.clone();
        let update: Rc<dyn Fn()> = Rc::new(move || {
            let dark = is_private() || theme.is_dark();
            theme.apply(dark);
            on_change(dark);
        });
        update();

        if let Some(settings) = gtk::Settings::default() {
            let update = update.clone();
            settings.connect_gtk_theme_name_notify(move |_| update());
        }
        if let Some(portal) = &self.portal {
            portal.connect_local("g-signal", false, move |values: &[glib::Value]| {
                let signal = values.get(2).and_then(|v| v.get::<String>().ok());
                if signal.as_deref() == Some("SettingChanged") {
                    update();
                }
                None
            });
        }
    }
}

// The empty page follows the theme; websites stay white so their text is readable
pub fn page_color(url: &str, dark: bool) -> gtk::gdk::RGBA {
    let blank = url.is_empty() || url == "about:blank";
    let v = if !dark {
        1.0
    } else if url.starts_with("luxline://") {
        30.0 / 255.0
    } else if blank {
        61.0 / 255.0
    } else {
        1.0
    };
    gtk::gdk::RGBA::new(v, v, v, 1.0)
}
