use crate::assets;
use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    f64::consts::PI,
    rc::Rc,
    time::Duration,
};
use webkit2gtk::WebViewExt;

const INTRO_MS: u64 = 450;

#[derive(Clone)]
pub(super) struct TabIcon {
    pub(super) area: gtk::DrawingArea,
    pixbuf: Rc<RefCell<Option<gtk::gdk_pixbuf::Pixbuf>>>, // None = draw the globe
    loading: Rc<Cell<bool>>,
    angle: Rc<Cell<f64>>,
    ticking: Rc<Cell<bool>>, // true while the animation timer runs
    intro: Rc<Cell<bool>>,   // short animation of a new tab
    asleep: Rc<Cell<bool>>,  // grey icon that no longer follows the page
}

// System icon for Luxline's own pages, colored to match the theme
fn page_icon(url: &str, dark: bool) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let name = if url.starts_with("luxline://settings") {
        "emblem-system-symbolic"
    } else if url.starts_with("luxline://history") {
        "document-open-recent-symbolic"
    } else if url.starts_with("luxline://downloads") {
        "folder-download-symbolic"
    } else {
        return None;
    };
    let shade = if dark { 0.93 } else { 0.13 };
    let color = gtk::gdk::RGBA::new(shade, shade, shade, 1.0);
    let info =
        gtk::IconTheme::default()?.lookup_icon(name, 16, gtk::IconLookupFlags::FORCE_SIZE)?;
    info.load_symbolic(&color, None, None, None)
        .ok()
        .map(|(pixbuf, _)| pixbuf)
}

// A page's icon at the size used in tabs
fn small_icon(surface: gtk::cairo::Surface) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let s = gtk::cairo::ImageSurface::try_from(surface).ok()?;
    gtk::gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height())?.scale_simple(
        16,
        16,
        gtk::gdk_pixbuf::InterpType::Bilinear,
    )
}

fn globe(cr: &gtk::cairo::Context, radius: f64) {
    cr.new_sub_path();
    cr.arc(9.0, 9.0, radius, 0.0, 2.0 * PI);
    cr.move_to(9.0 - radius, 9.0);
    cr.line_to(9.0 + radius, 9.0);
    let _ = cr.save();
    cr.translate(9.0, 9.0);
    cr.scale(0.45, 1.0);
    cr.new_sub_path();
    cr.arc(0.0, 0.0, radius, 0.0, 2.0 * PI);
    let _ = cr.restore();
    let _ = cr.stroke();
}

impl TabIcon {
    pub(super) fn new() -> Self {
        let icon = TabIcon {
            area: gtk::DrawingArea::new(),
            pixbuf: Rc::default(),
            loading: Rc::default(),
            angle: Rc::default(),
            ticking: Rc::default(),
            intro: Rc::default(),
            asleep: Rc::default(),
        };
        icon.area.set_size_request(18, 18);
        icon.area.set_valign(gtk::Align::Center);

        let (pixbuf, loading, angle) = (
            icon.pixbuf.clone(),
            icon.loading.clone(),
            icon.angle.clone(),
        );
        let asleep = icon.asleep.clone();
        icon.area.connect_draw(move |area, cr| {
            let color = area.style_context().color(area.state_flags());
            if let Some(pixbuf) = pixbuf.borrow().as_ref() {
                cr.set_source_pixbuf(pixbuf, 1.0, 1.0);
                let _ = cr.paint_with_alpha(if asleep.get() { 0.55 } else { 1.0 });
                return glib::Propagation::Proceed;
            }
            let alpha = if asleep.get() { 0.4 } else { color.alpha() };
            cr.set_source_rgba(color.red(), color.green(), color.blue(), alpha);
            cr.set_line_width(1.1);
            if loading.get() {
                globe(cr, 4.5);
                // Text color, slightly soft: off-white on dark themes
                cr.set_source_rgba(color.red(), color.green(), color.blue(), 0.85);
                cr.set_line_width(1.8);
                cr.arc(9.0, 9.0, 7.8, angle.get(), angle.get() + 1.4 * PI);
                let _ = cr.stroke();
            } else {
                globe(cr, 6.5);
            }
            glib::Propagation::Proceed
        });
        icon
    }

    // Choose what to show from the current state of the page
    pub(super) fn update(&self, engine: &webkit2gtk::WebView, dark: bool) {
        if self.asleep.get() {
            return;
        }
        let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
        let blank = url.is_empty() || url == "about:blank";
        let local = page_icon(&url, dark);
        let intro = self.intro.get();
        let loading = intro || (!blank && local.is_none() && engine.is_loading());
        let pixbuf = if intro {
            None
        } else if blank {
            assets::tab_icon(dark)
        } else if local.is_some() {
            local
        } else if loading {
            None
        } else {
            engine.favicon().and_then(small_icon)
        };
        *self.pixbuf.borrow_mut() = pixbuf;
        self.loading.set(loading);
        if loading {
            self.animate();
        }
        self.area.queue_draw();
    }

    pub(super) fn intro(&self, engine: &webkit2gtk::WebView, dark: Rc<Cell<bool>>) {
        self.intro.set(true);
        self.update(engine, dark.get());
        let (icon, engine) = (self.clone(), engine.clone());
        glib::timeout_add_local_once(Duration::from_millis(INTRO_MS), move || {
            icon.intro.set(false);
            icon.update(&engine, dark.get());
        });
    }

    // Keep the current icon, in grey
    pub(super) fn sleep(&self) {
        self.asleep.set(true);
        self.loading.set(false);
        let mut pixbuf = self.pixbuf.borrow_mut();
        let grey = pixbuf.as_ref().and_then(|color| {
            let grey = color.copy()?;
            color.saturate_and_pixelate(&grey, 0.0, false);
            Some(grey)
        });
        if grey.is_some() {
            *pixbuf = grey;
        }
        drop(pixbuf);
        self.area.queue_draw();
    }

    // Icon of a tab that has not been loaded yet
    pub(super) fn show_saved(&self, surface: gtk::cairo::Surface) {
        if !self.asleep.get() {
            return;
        }
        if let Some(icon) = small_icon(surface) {
            *self.pixbuf.borrow_mut() = Some(icon);
            self.sleep(); // turn it grey
        }
    }

    pub(super) fn wake(&self, engine: &webkit2gtk::WebView, dark: bool) {
        self.asleep.set(false);
        self.update(engine, dark);
    }

    fn animate(&self) {
        if self.ticking.replace(true) {
            return;
        }
        let icon = self.clone();
        glib::timeout_add_local(Duration::from_millis(30), move || {
            // Stop when loading is done or the tab has been closed
            if !icon.loading.get() || !icon.area.is_realized() {
                icon.ticking.set(false);
                return glib::ControlFlow::Break;
            }
            icon.angle.set((icon.angle.get() + 0.2) % (2.0 * PI));
            icon.area.queue_draw();
            glib::ControlFlow::Continue
        });
    }
}
