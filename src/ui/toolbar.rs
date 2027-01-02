use super::downloads_popup::DownloadsPopup;
use super::widgets::icon_button;
use crate::navigation::is_private;
use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};

// Width on each side of the address bar in a wide window
const SIDE_WIDTH: i32 = 200;
// In a narrower window the sides give up space to keep the address bar this wide
const ADDRESS_WIDTH: i32 = 540;
// Below this the toolbar is packed tighter and the bookmark button is hidden
const NARROW_WIDTH: i32 = 760;

pub struct Toolbar {
    pub root: gtk::Box,
    pub back_button: gtk::Button,
    pub forward_button: gtk::Button,
    pub reload_button: gtk::Button,
    pub bookmark_button: gtk::Button,
    pub bookmark_icon: gtk::DrawingArea,
    pub bookmarked: Rc<Cell<bool>>,
    pub address_bar: gtk::Entry,
    pub menu_button: gtk::Button,
    pub menu_icon: gtk::DrawingArea,
    pub downloads: DownloadsPopup,
}

impl Toolbar {
    pub fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        root.set_widget_name("toolbar");

        let back_button = icon_button("go-previous-symbolic", "Back");
        let forward_button = icon_button("go-next-symbolic", "Forward");
        let reload_button = icon_button("view-refresh-symbolic", "Reload");

        let bookmarked = Rc::new(Cell::new(false));
        let bookmark_icon = ribbon(bookmarked.clone());
        let bookmark_button = gtk::Button::new();
        bookmark_button.add(&bookmark_icon);
        bookmark_button.set_can_focus(false);

        let address_bar = gtk::Entry::new();

        // Add new tools to `left` or `right`.
        let left = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let right = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        // Both sides stay equally wide, so the address bar is always centered
        let sides = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        sides.add_widget(&left);
        sides.add_widget(&right);
        fit_width(&root, &left, &right, &bookmark_button);

        for button in [
            &back_button,
            &forward_button,
            &reload_button,
            &bookmark_button,
        ] {
            left.pack_start(button, false, false, 0);
        }

        // Drawn here: some icon themes show three dots for the menu
        let menu_icon = hamburger();
        let menu_button = gtk::Button::new();
        menu_button.add(&menu_icon);
        menu_button.set_tooltip_text(Some("Menu"));
        menu_button.set_can_focus(false);
        right.pack_end(&menu_button, false, false, 0);
        if is_private() {
            right.pack_end(&glasses(), false, false, 0);
        }

        let downloads = DownloadsPopup::new();
        right.pack_end(&downloads.button, false, false, 0);
        root.pack_start(&left, false, false, 0);
        root.pack_start(&address_bar, true, true, 0);
        root.pack_start(&right, false, false, 0);

        Toolbar {
            root,
            back_button,
            forward_button,
            reload_button,
            bookmark_button,
            bookmark_icon,
            bookmarked,
            address_bar,
            menu_button,
            menu_icon,
            downloads,
        }
    }
}

// A side never gets narrower than its buttons, whatever is asked here
fn fit_width(root: &gtk::Box, left: &gtk::Box, right: &gtk::Box, bookmark: &gtk::Button) {
    left.set_size_request(SIDE_WIDTH, -1);
    right.set_size_request(SIDE_WIDTH, -1);
    let (left, right, bookmark) = (left.clone(), right.clone(), bookmark.clone());
    root.connect_size_allocate(move |root, space| {
        let width = ((space.width() - ADDRESS_WIDTH) / 2).clamp(0, SIDE_WIDTH);
        let narrow = space.width() < NARROW_WIDTH;
        if left.width_request() == width && bookmark.is_visible() != narrow {
            return;
        }
        let (root, left, right, bookmark) =
            (root.clone(), left.clone(), right.clone(), bookmark.clone());
        // Sizes must not change while GTK is placing the widgets
        gtk::glib::idle_add_local_once(move || {
            left.set_size_request(width, -1);
            right.set_size_request(width, -1);
            bookmark.set_visible(!narrow);
            root.set_spacing(if narrow { 4 } else { 8 });
            left.set_spacing(if narrow { 0 } else { 4 });
            right.set_spacing(if narrow { 0 } else { 4 });
            if narrow {
                root.style_context().add_class("narrow");
            } else {
                root.style_context().remove_class("narrow");
            }
        });
    });
}

// Three lines, with a red dot when a new version is out
fn hamburger() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(16, 16);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Center);
    area.connect_draw(|area, cr| {
        let color = area.style_context().color(area.state_flags());
        cr.set_source_rgba(color.red(), color.green(), color.blue(), color.alpha());
        cr.set_line_width(1.5);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        for y in [4.0, 8.0, 12.0] {
            cr.move_to(2.5, y);
            cr.line_to(13.5, y);
        }
        let _ = cr.stroke();
        if crate::update::available().is_some() {
            cr.set_source_rgb(0.94, 0.27, 0.27);
            cr.arc(13.0, 3.5, 3.0, 0.0, 2.0 * std::f64::consts::PI);
            let _ = cr.fill();
        }
        gtk::glib::Propagation::Proceed
    });
    area
}

// Ribbon bookmark icon: outline when inactive, filled blue when active
fn ribbon(active: Rc<Cell<bool>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(16, 16);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Center);
    area.connect_draw(move |area, cr| {
        cr.move_to(4.0, 2.0);
        cr.line_to(12.0, 2.0);
        cr.line_to(12.0, 14.0);
        cr.line_to(8.0, 10.5);
        cr.line_to(4.0, 14.0);
        cr.close_path();
        cr.set_line_width(1.5);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        if active.get() {
            cr.set_source_rgb(0.23, 0.51, 0.96);
            let _ = cr.fill_preserve();
        } else {
            let color = area.style_context().color(area.state_flags());
            cr.set_source_rgba(color.red(), color.green(), color.blue(), color.alpha());
        }
        let _ = cr.stroke();
        gtk::glib::Propagation::Proceed
    });
    area
}

// Private window indicator, same size as the toolbar buttons
fn glasses() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(32, 32);
    area.set_valign(gtk::Align::Center);
    area.set_tooltip_text(Some("Private window"));
    area.connect_draw(|_, cr| {
        cr.set_source_rgb(0.91, 0.93, 1.0);
        cr.set_line_width(1.4);
        for x in [11.0, 21.0] {
            cr.new_sub_path();
            cr.arc(x, 18.0, 4.0, 0.0, 2.0 * std::f64::consts::PI);
        }
        cr.move_to(15.0, 17.0);
        cr.curve_to(15.5, 15.5, 16.5, 15.5, 17.0, 17.0);
        cr.move_to(7.0, 17.5);
        cr.line_to(9.0, 11.0);
        cr.move_to(25.0, 17.5);
        cr.line_to(23.0, 11.0);
        let _ = cr.stroke();
        gtk::glib::Propagation::Proceed
    });
    area
}
