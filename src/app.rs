use crate::browser::Browser;
use crate::navigation::{is_private, normalize_url};
use crate::search::ENGINES;
use crate::ui::{
    background_menu, flares, main_menu, search_menu, shortcuts, suggestions,
    theme::Theme,
    titlebar::TitleBar,
    toolbar::Toolbar,
    widgets::{draggable, icon_button},
};
use crate::update;
use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};

// A new window without tabs. `first` is an already open window to share with
pub fn open_window(first: Option<&Browser>) -> Browser {
    let window = gtk::ApplicationWindow::builder()
        .title(if is_private() {
            "Luxline (Private)"
        } else {
            "Luxline"
        })
        .default_width(1100)
        .default_height(720)
        .icon_name("luxline")
        .build();

    let titlebar = TitleBar::new();
    flares::attach(&titlebar);
    let toolbar = Toolbar::new();
    let stack = gtk::Stack::new();

    // GTK draws the frame: corners and window buttons follow the user's theme
    titlebar.root.show_all();
    window.set_titlebar(Some(&titlebar.root));

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&vbox);
    let toolbar_area = draggable(&toolbar.root, &window);
    vbox.pack_start(&toolbar_area, false, false, 0);

    // Gear button on top of the page, in the top left corner
    let gear = icon_button("emblem-system-symbolic", "Change background");
    gear.set_widget_name("gear");
    gear.set_halign(gtk::Align::Start);
    gear.set_valign(gtk::Align::Start);
    gear.set_margin_start(8);
    gear.set_margin_top(8);
    let body = gtk::Overlay::new();
    body.add(&stack);
    body.add_overlay(&gear);
    vbox.pack_start(&body, true, true, 0);
    crate::ui::corners::round_bottom(&body, &titlebar.root);
    crate::ui::panel::init(&window, &body);
    toolbar.root.show_all();
    vbox.show();
    body.show_all();

    let selected = match first {
        Some(first) => {
            let selected = first.selected_engine();
            search_menu::show_engine(&toolbar.address_bar, &ENGINES[selected.get()]);
            selected
        }
        None => search_menu::attach(&toolbar.address_bar),
    };
    let browser = Browser::new(
        window.clone(),
        stack.clone(),
        &titlebar,
        &toolbar,
        gear.clone(),
        selected.clone(),
        first,
    );
    suggestions::attach(&body, &toolbar.address_bar, &browser);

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

    // Toolbar buttons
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
    background_menu::attach(&window, &gear, &browser);
    main_menu::attach(&toolbar.menu_button, &browser);

    // Address bar
    let b = browser.clone();
    toolbar
        .address_bar
        .connect_changed(move |_| b.on_address_edited());
    let b = browser.clone();
    toolbar
        .address_bar
        .connect_activate(move |entry| b.navigate(&entry.text()));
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

    // Icons inside the address bar: Shields, search engine, site information
    let b = browser.clone();
    let engine = selected.clone();
    toolbar
        .address_bar
        .connect_icon_press(move |entry, position, _| {
            if position == gtk::EntryIconPosition::Secondary {
                b.show_shields();
            } else if b.has_page() {
                b.show_site_info();
            } else {
                search_menu::show(entry, &engine);
            }
        });

    shortcuts::connect(&window, &browser);
    let b = browser.clone();
    window.connect_delete_event(move |_, _| {
        if b.close_window() {
            gtk::glib::Propagation::Proceed
        } else {
            gtk::glib::Propagation::Stop
        }
    });
    browser
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    gtk::glib::set_prgname(Some("luxline"));
    let theme = Theme::new();
    let browser = open_window(None);
    theme.watch(|dark| {
        for browser in Browser::all() {
            browser.apply_theme(dark);
        }
    });

    let search = ENGINES[browser.selected_engine().get()].url;
    let start = std::env::args().skip(1).find(|arg| !arg.starts_with("--"));
    // The first page waits until the HTTPS-only rules are ready
    let first = start.map(|arg| normalize_url(&arg, search));
    browser.open_first_tab(first)?;
    browser.show_window();
    update::watch(|| {
        for browser in Browser::all() {
            browser.redraw_menu_icon();
        }
    });
    gtk::main();
    Ok(())
}
