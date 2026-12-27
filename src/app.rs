use crate::browser::Browser;
use crate::navigation::{is_private, normalize_url};
use crate::search::ENGINES;
use crate::ui::{
    background_menu, main_menu, search_menu, shortcuts,
    theme::Theme,
    titlebar::TitleBar,
    toolbar::Toolbar,
    widgets::{draggable, icon_button},
};
use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::unix::WindowExtUnix,
    window::WindowBuilder,
};

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title(if is_private() {
            "Luxline (Private)"
        } else {
            "Luxline"
        })
        .with_decorations(false) // we draw our own title bar with the tabs in it
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 720.0))
        .build(&event_loop)?;
    let vbox = window.default_vbox().ok_or("missing default vbox")?;

    let theme = Theme::new();
    let titlebar = TitleBar::new();
    let toolbar = Toolbar::new();
    let stack = gtk::Stack::new();

    let title_area = draggable(&titlebar.root, window.gtk_window());
    title_area.set_widget_name("drag-top");
    let toolbar_area = draggable(&toolbar.root, window.gtk_window());
    vbox.pack_start(&title_area, false, false, 0);
    vbox.pack_start(&toolbar_area, false, false, 0);

    // Gear button on top of the page, in the top left corner
    let gear = icon_button("emblem-system-symbolic", "Change background");
    gear.set_widget_name("gear");
    gear.set_halign(gtk::Align::Start);
    gear.set_valign(gtk::Align::Start);
    gear.set_margin_start(12);
    gear.set_margin_top(12);
    let body = gtk::Overlay::new();
    body.add(&stack);
    body.add_overlay(&gear);
    vbox.pack_start(&body, true, true, 0);
    body.show_all();

    titlebar.root.show_all();
    toolbar.root.show_all();
    stack.show();

    let (selected, engine_menu) = search_menu::attach(&toolbar.address_bar);
    let browser = Browser::new(
        window.gtk_window().clone(),
        stack.clone(),
        &titlebar,
        &toolbar,
        gear.clone(),
        selected.clone(),
    );
    crate::ui::suggestions::attach(&body, &toolbar.address_bar, &browser);

    // Tabs: switching, resizing, and the "+" button
    let b = browser.clone();
    stack.connect_visible_child_notify(move |_| {
        b.on_tab_switched();
        b.schedule_resize();
    });
    let b = browser.clone();
    titlebar
        .strip
        .connect_size_allocate(move |_, _| b.schedule_resize());
    let b = browser.clone();
    titlebar
        .new_tab_button
        .connect_clicked(move |_| b.new_tab());

    // Toolbar buttons always act on the visible tab
    let b = browser.clone();
    toolbar.back_button.connect_clicked(move |_| b.go_back());
    let b = browser.clone();
    toolbar
        .forward_button
        .connect_clicked(move |_| b.go_forward());
    let b = browser.clone();
    toolbar.reload_button.connect_clicked(move |_| b.reload());
    let b = browser.clone();
    toolbar
        .bookmark_button
        .connect_clicked(move |_| b.toggle_bookmark());
    background_menu::attach(window.gtk_window(), &gear, &browser);

    // Address bar: typing, Enter, and Escape
    let b = browser.clone();
    toolbar
        .address_bar
        .connect_changed(move |_| b.on_address_edited());
    let b = browser.clone();
    toolbar
        .address_bar
        .connect_activate(move |entry| b.navigate(&entry.text()));

    // Short address when idle, full address when focused
    let b = browser.clone();
    toolbar.address_bar.connect_focus_in_event(move |_, _| {
        b.on_address_focus(true);
        gtk::glib::Propagation::Proceed
    });
    let b = browser.clone();
    toolbar.address_bar.connect_focus_out_event(move |_, _| {
        b.on_address_focus(false);
        gtk::glib::Propagation::Proceed
    });

    // Left icon: search engine menu on New Tab, site information on a page
    let b = browser.clone();
    toolbar
        .address_bar
        .connect_icon_press(move |entry, position, event| {
            if position == gtk::EntryIconPosition::Secondary {
                b.show_shields();
                return;
            }
            if b.has_page() {
                b.show_site_info();
            } else {
                engine_menu.popup_at_widget(
                    entry,
                    gtk::gdk::Gravity::SouthWest,
                    gtk::gdk::Gravity::NorthWest,
                    Some(event),
                );
            }
        });

    let b = browser.clone();
    toolbar.address_bar.connect_key_press_event(move |_, key| {
        if key.keyval() == gtk::gdk::keys::constants::Escape {
            b.reset_address();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });

    // First click on the address bar selects the whole URL
    let first_click = Rc::new(Cell::new(false));
    let flag = first_click.clone();
    toolbar
        .address_bar
        .connect_button_press_event(move |entry, _| {
            flag.set(!entry.is_focus());
            gtk::glib::Propagation::Proceed
        });
    toolbar
        .address_bar
        .connect_button_release_event(move |entry, _| {
            if first_click.replace(false) && entry.selection_bounds().is_none() {
                entry.select_region(0, -1);
            }
            gtk::glib::Propagation::Proceed
        });

    shortcuts::connect(window.gtk_window(), &browser);
    main_menu::attach(&toolbar.menu_button, &browser);

    // Follow the system light/dark theme
    let b = browser.clone();
    theme.watch(move |dark| b.apply_theme(dark));

    // First tab: use the command line argument if there is one
    let search = ENGINES[selected.get()].url;
    let start = std::env::args().skip(1).find(|arg| !arg.starts_with("--"));
    browser.open_tab(start.map(|arg| normalize_url(&arg, search)))?;

    event_loop.run(move |event, _, control_flow| {
        let _keep_alive = &browser; // keeps all webviews alive
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            if browser.confirm_close() {
                *control_flow = ControlFlow::Exit;
            }
        }
    });
}
