use super::widgets::icon_button;
use gtk::prelude::*;

pub struct TitleBar {
    pub root: gtk::HeaderBar,
    pub strip: gtk::Box,
    pub scroller: gtk::ScrolledWindow,
    pub pinned_box: gtk::Box,
    pub normal_box: gtk::Box,
    pub new_tab_button: gtk::Button,
}

impl TitleBar {
    pub fn new() -> Self {
        let root = gtk::HeaderBar::new();
        root.set_widget_name("titlebar");
        root.set_show_close_button(true);

        let strip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        strip.set_hexpand(true);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let pinned_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let normal_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.pack_start(&pinned_box, false, false, 0);
        row.pack_start(&normal_box, false, false, 0);

        // The scroller stops the tabs from making the window wider
        let scroller = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        scroller.set_widget_name("tabs");
        scroller.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
        scroller.set_propagate_natural_width(true);
        scroller.add(&row);

        let new_tab_button = icon_button("list-add-symbolic", "New tab (Ctrl+T)");
        new_tab_button.set_widget_name("new-tab");
        new_tab_button.set_valign(gtk::Align::Center);
        strip.pack_start(&scroller, false, false, 0);
        strip.pack_start(&new_tab_button, false, false, 0);
        root.set_custom_title(Some(&strip));

        TitleBar {
            root,
            strip,
            scroller,
            pinned_box,
            normal_box,
            new_tab_button,
        }
    }
}
