use gtk::prelude::*;
use std::{cell::RefCell, fs, path::PathBuf, rc::Rc};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::unix::WindowExtUnix,
    window::WindowBuilder,
};
use webkit2gtk::{WebContextExt, WebViewExt};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

// Start page: same color as the active tab
const BLANK_PAGE: &str = "<html><body style='margin:0;background:#3d3d3d'></body></html>";

// Title bar (tabs) and toolbar colors. Window buttons still follow the system theme.
const STYLE: &str = "
#titlebar { background: #202020; border: none; box-shadow: none; min-height: 40px; padding: 0 8px; }
.tab { border-radius: 8px; color: #bbbbbb; }
.tab.pinned { border: 1px solid #4d4d4d; }
.tab.hover { background: #2e2e2e; }
.tab.active { background: #3d3d3d; color: #ffffff; }
.tab.active.hover { background: #474747; }
.tab button, #new-tab { background: none; border: none; box-shadow: none; color: #e6e6e6;
                        min-width: 18px; min-height: 18px; padding: 1px; }
#titlebar .tab button { min-width: 18px; min-height: 18px; padding: 1px; margin: 0; }
.tab button:hover, #new-tab:hover { background: #555555; }
#toolbar { background: #333333; padding: 4px 8px; border-bottom: 1px solid #4a4a4a; }
#toolbar button { background: none; border: none; box-shadow: none; color: #e6e6e6;
                  min-width: 28px; min-height: 28px; padding: 2px; border-radius: 8px; }
#toolbar button:hover { background: #4a4a4a; }
#toolbar button:disabled { color: #777777; }
#toolbar entry { background: #3d3d3d; color: #eeeeee; border: none; box-shadow: none;
                 border-radius: 10px; min-height: 30px; caret-color: #eeeeee; }
";

// Icon shown when a page has no favicon
const DEFAULT_ICON: &str = "text-html-symbolic";

// One tab = one GTK container holding one webview
struct Tab {
    page: gtk::Box,
    webview: WebView,     // must be stored, dropping it destroys the web page
    button: gtk::EventBox, // the tab in the title bar
    title: gtk::Label,
    close_button: gtk::Button,
    pinned: bool,
}

// Everything the event handlers need. Cloning is cheap: it only copies references.
#[derive(Clone)]
struct Browser {
    window: gtk::ApplicationWindow,
    stack: gtk::Stack,      // holds the pages, only one is visible
    pinned_box: gtk::Box,   // pinned tabs (left)
    normal_box: gtk::Box,   // normal tabs (right of the pinned ones)
    tabs: Rc<RefCell<Vec<Tab>>>,
    context: Rc<RefCell<WebContext>>, // shared, so all tabs use the same cookies/logins
    address_bar: gtk::Entry,
    back_button: gtk::Button,
    forward_button: gtk::Button,
}

impl Browser {
    // Find the web engine that belongs to a notebook page
    fn engine_of(&self, page: &gtk::Widget) -> Option<webkit2gtk::WebView> {
        self.tabs
            .borrow()
            .iter()
            .find(|tab| tab.page.upcast_ref::<gtk::Widget>() == page)
            .map(|tab| tab.webview.webview())
    }

    // Web engine of the tab that is currently visible
    fn current_engine(&self) -> Option<webkit2gtk::WebView> {
        let page = self.stack.visible_child()?;
        self.engine_of(&page)
    }

    fn is_current(&self, engine: &webkit2gtk::WebView) -> bool {
        self.current_engine().as_ref() == Some(engine)
    }

    // Sync the address bar and back/forward buttons with a tab
    fn refresh_toolbar(&self, engine: &webkit2gtk::WebView) {
        let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
        self.address_bar.set_text(if url == "about:blank" { "" } else { &url });
        self.back_button.set_sensitive(engine.can_go_back());
        self.forward_button.set_sensitive(engine.can_go_forward());
    }

    // Open a new tab. `url = None` means an empty tab.
    fn open_tab(&self, url: Option<String>) -> wry::Result<()> {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let is_empty = url.is_none();

        let webview = {
            let mut context = self.context.borrow_mut();
            let builder = WebViewBuilder::new_with_web_context(&mut context);
            let builder = match url {
                Some(url) => builder.with_url(url),
                None => builder.with_html(BLANK_PAGE),
            };
            builder.build_gtk(&page)?
        };
        let engine = webview.webview();
        engine.set_background_color(&page_color(if is_empty { "about:blank" } else { "" }));
        // Favicons are only available after the favicon database is enabled
        if let Some(context) = engine.context() {
            context.set_favicon_database_directory(None);
        }

        // Tab: favicon + title + close button
        let button = gtk::EventBox::new(); // EventBox lets a plain box receive clicks
        button.style_context().add_class("tab");
        button.set_size_request(-1, 32); // fixed height, with or without the close button
        button.set_valign(gtk::Align::Center);
        button.set_margin_top(4);
        button.set_margin_bottom(4);

        // The "hover" class is set by hand so it works reliably on an EventBox
        button.add_events(gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK);
        button.connect_enter_notify_event(|tab, _| {
            tab.style_context().add_class("hover");
            gtk::glib::Propagation::Proceed
        });
        button.connect_leave_notify_event(|tab, event| {
            // Inferior = the pointer moved onto the close button, still inside the tab
            if event.detail() != gtk::gdk::NotifyType::Inferior {
                tab.style_context().remove_class("hover");
            }
            gtk::glib::Propagation::Proceed
        });
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let icon = gtk::Image::from_icon_name(Some(DEFAULT_ICON), gtk::IconSize::Menu);
        let title = gtk::Label::new(Some("New Tab"));
        title.set_width_chars(4); // may shrink when there are many tabs
        title.set_max_width_chars(18);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End); // long titles end with "..."
        let close_button = icon_button("window-close-symbolic", "Tutup tab (Ctrl+W)");
        content.pack_start(&icon, false, false, 0);
        content.pack_start(&title, true, true, 0);
        content.pack_start(&close_button, false, false, 0);
        content.set_margin_start(8); // space inside the tab
        content.set_margin_end(8);
        button.add(&content);
        button.show_all();

        let browser = self.clone();
        let closing_page = page.clone();
        close_button.connect_clicked(move |_| browser.close_tab(closing_page.upcast_ref()));

        // Left click = open, middle click = close, right click = menu
        let browser = self.clone();
        let clicked_page = page.clone();
        button.connect_button_press_event(move |_, event| {
            let page: &gtk::Widget = clicked_page.upcast_ref();
            match event.button() {
                1 => browser.stack.set_visible_child(page),
                2 => browser.close_tab(page),
                3 => browser.show_tab_menu(page, event),
                _ => {}
            }
            gtk::glib::Propagation::Stop
        });

        // Favicon of the website, resized to 16x16
        engine.connect_favicon_notify(move |engine| {
            let pixbuf = engine
                .favicon()
                .and_then(|surface| gtk::cairo::ImageSurface::try_from(surface).ok())
                .and_then(|s| gtk::gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height()))
                .and_then(|p| p.scale_simple(16, 16, gtk::gdk_pixbuf::InterpType::Bilinear));
            match pixbuf {
                Some(pixbuf) => icon.set_from_pixbuf(Some(&pixbuf)),
                None => icon.set_from_icon_name(Some(DEFAULT_ICON), gtk::IconSize::Menu),
            }
        });

        let (tab_title, tab_button) = (title.clone(), button.clone());
        engine.connect_title_notify(move |engine| {
            let text = engine.title().map(|t| t.to_string()).unwrap_or_default();
            let text = if text.is_empty() { "New Tab" } else { &text };
            tab_title.set_text(text);
            tab_button.set_tooltip_text(Some(text)); // pinned tabs only show the icon
        });

        // Only the visible tab may change the toolbar
        let browser = self.clone();
        engine.connect_uri_notify(move |engine| {
            let url = engine.uri();
            engine.set_background_color(&page_color(url.as_deref().unwrap_or("")));
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
        });

        // History is only complete once the page loads, so check the buttons here
        let browser = self.clone();
        engine.connect_load_changed(move |engine, _| {
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
        });

        // Register the tab BEFORE showing it, so the switch handler can find it
        self.normal_box.pack_start(&button, false, false, 0);
        self.tabs.borrow_mut().push(Tab {
            page: page.clone(),
            webview,
            button,
            title,
            close_button,
            pinned: false,
        });
        self.stack.add(&page);
        page.show_all();
        self.stack.set_visible_child(&page);

        if is_empty {
            self.address_bar.grab_focus(); // ready to type right away
        }
        Ok(())
    }

    // Position of a page in the tab list
    fn index_of(&self, page: &gtk::Widget) -> Option<usize> {
        self.tabs
            .borrow()
            .iter()
            .position(|tab| tab.page.upcast_ref::<gtk::Widget>() == page)
    }

    // Highlight the visible tab and sync the toolbar
    fn on_tab_switched(&self) {
        let Some(current) = self.stack.visible_child() else { return };
        for tab in self.tabs.borrow().iter() {
            let style = tab.button.style_context();
            if tab.page.upcast_ref::<gtk::Widget>() == &current {
                style.add_class("active");
            } else {
                style.remove_class("active");
            }
        }
        if let Some(engine) = self.engine_of(&current) {
            self.refresh_toolbar(&engine);
        }
    }

    // Pin or unpin: pinned tabs move to the left and show only the icon
    fn toggle_pin(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else { return };
        let mut tabs = self.tabs.borrow_mut();
        let mut tab = tabs.remove(index);
        tab.pinned = !tab.pinned;
        tab.title.set_visible(!tab.pinned);
        tab.close_button.set_visible(!tab.pinned);
        let style = tab.button.style_context();
        if tab.pinned {
            style.add_class("pinned");
        } else {
            style.remove_class("pinned");
        }

        let (from, to) = if tab.pinned {
            (&self.normal_box, &self.pinned_box)
        } else {
            (&self.pinned_box, &self.normal_box)
        };
        from.remove(&tab.button);
        to.pack_start(&tab.button, false, false, 0);

        // Keep the list in the same order as the screen: pinned tabs first
        let pinned_count = tabs.iter().filter(|t| t.pinned).count();
        if !tab.pinned {
            to.reorder_child(&tab.button, 0);
        }
        tabs.insert(pinned_count, tab);
    }

    // Right click menu of a tab
    fn show_tab_menu(&self, page: &gtk::Widget, event: &gtk::gdk::EventButton) {
        let Some(index) = self.index_of(page) else { return };
        let pinned = self.tabs.borrow()[index].pinned;

        let menu = gtk::Menu::new();
        let pin_item = gtk::MenuItem::with_label(if pinned { "Lepas pin" } else { "Pin tab" });
        let close_item = gtk::MenuItem::with_label("Tutup tab");
        let (browser, target) = (self.clone(), page.clone());
        pin_item.connect_activate(move |_| browser.toggle_pin(&target));
        let (browser, target) = (self.clone(), page.clone());
        close_item.connect_activate(move |_| browser.close_tab(&target));
        menu.append(&pin_item);
        menu.append(&close_item);
        menu.show_all();
        menu.popup_easy(event.button(), event.time());
    }

    // Close a tab. Closing the last one closes the window.
    fn close_tab(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else { return };
        if self.tabs.borrow().len() <= 1 {
            self.window.close();
            return;
        }
        // The list must not be borrowed while GTK is running handlers
        let closed = self.tabs.borrow_mut().remove(index);

        // If the visible tab is closed, show its neighbor
        if self.stack.visible_child().as_ref() == Some(page) {
            let next = {
                let tabs = self.tabs.borrow();
                tabs[index.min(tabs.len() - 1)].page.clone()
            };
            self.stack.set_visible_child(&next);
        }

        let tab_box = if closed.pinned { &self.pinned_box } else { &self.normal_box };
        tab_box.remove(&closed.button);
        self.stack.remove(page);
    }
}

// Turn what the user typed into an address that can be opened
fn normalize_url(text: &str, search: &str) -> String {
    let text = text.trim();
    if text.contains("://") || text == "about:blank" {
        text.to_string()
    } else if text.contains('.') && !text.contains(' ') {
        format!("https://{text}")
    } else {
        let query = text
            .replace('%', "%25")
            .replace('&', "%26")
            .replace('#', "%23")
            .replace('+', "%2B")
            .replace(' ', "+");
        format!("{search}{query}")
    }
}

fn bookmark_file() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".browser-mini-bookmark.txt")
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Menu);
    button.set_tooltip_text(Some(tooltip));
    button
}

// Dark only for the empty page; websites stay white so their text is readable
fn page_color(url: &str) -> gtk::gdk::RGBA {
    let v = if url == "about:blank" { 61.0 / 255.0 } else { 1.0 };
    gtk::gdk::RGBA::new(v, v, v, 1.0)
}

struct SearchEngine {
    name: &'static str,
    url: &'static str,
    icon: &'static [u8],
}

macro_rules! search_engine {
    ($name:literal, $url:literal, $domain:literal) => {
        SearchEngine { name: $name, url: $url, icon: include_bytes!(concat!("../assets/", $domain, ".png")) }
    };
}

const ENGINES: [SearchEngine; 7] = [
    search_engine!("Brave", "https://search.brave.com/search?q=", "brave.com"),
    search_engine!("Google", "https://www.google.com/search?q=", "google.com"),
    search_engine!("DuckDuckGo", "https://duckduckgo.com/?q=", "duckduckgo.com"),
    search_engine!("Qwant", "https://www.qwant.com/?q=", "qwant.com"),
    search_engine!("Bing", "https://www.bing.com/search?q=", "bing.com"),
    search_engine!("Startpage", "https://www.startpage.com/sp/search?query=", "startpage.com"),
    search_engine!("Ecosia", "https://www.ecosia.org/search?q=", "ecosia.org"),
];

fn engine_file() -> PathBuf {
    bookmark_file().with_file_name(".browser-mini-engine.txt")
}

fn engine_icon(engine: &SearchEngine) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(engine.icon).ok()?;
    loader.close().ok()?;
    loader.pixbuf()?.scale_simple(16, 16, gtk::gdk_pixbuf::InterpType::Bilinear)
}

fn show_engine(entry: &gtk::Entry, engine: &SearchEngine) {
    entry.set_icon_from_pixbuf(gtk::EntryIconPosition::Primary, engine_icon(engine).as_ref());
    entry.set_placeholder_text(Some(&format!("Search {} or type a URL", engine.name)));
}

// The empty parts of this widget can be used to move the window
fn draggable(widget: &impl IsA<gtk::Widget>, window: &gtk::ApplicationWindow) -> gtk::EventBox {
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Browser Mini")
        .with_decorations(false) // we draw our own title bar with the tabs in it
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 720.0))
        .build(&event_loop)?;
    let vbox = window.default_vbox().ok_or("tidak ada vbox")?;

    let css = gtk::CssProvider::new();
    css.load_from_data(STYLE.as_bytes())?;
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    // Toolbar layout
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    toolbar.set_widget_name("toolbar");
    let back_button = icon_button("go-previous-symbolic", "Kembali");
    let forward_button = icon_button("go-next-symbolic", "Maju");
    let reload_button = icon_button("view-refresh-symbolic", "Muat ulang");
    let bookmark_button = icon_button("user-bookmarks-symbolic", "Simpan bookmark");
    let address_bar = gtk::Entry::new();
    let menu_button = gtk::MenuButton::new();
    menu_button.add(&gtk::Image::from_icon_name(Some("open-menu-symbolic"), gtk::IconSize::Menu));
    menu_button.set_tooltip_text(Some("Daftar bookmark"));

    toolbar.pack_start(&back_button, false, false, 0);
    toolbar.pack_start(&forward_button, false, false, 0);
    toolbar.pack_start(&reload_button, false, false, 0);
    toolbar.pack_start(&bookmark_button, false, false, 24);
    toolbar.pack_start(&address_bar, true, true, 0);
    toolbar.pack_end(&menu_button, false, false, 0);

    // Title bar: pinned tabs, normal tabs, "+" button, and the window buttons.
    // HeaderBar puts close/minimize/maximize where the system theme wants them,
    // and dragging its empty area moves the window.
    let titlebar = gtk::HeaderBar::new();
    titlebar.set_widget_name("titlebar");
    titlebar.set_show_close_button(true);

    let tab_strip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    tab_strip.set_hexpand(true);
    let pinned_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let normal_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let new_tab_button = icon_button("list-add-symbolic", "Tab baru (Ctrl+T)");
    new_tab_button.set_widget_name("new-tab");
    new_tab_button.set_valign(gtk::Align::Center);
    tab_strip.pack_start(&pinned_box, false, false, 0);
    tab_strip.pack_start(&normal_box, false, false, 0);
    tab_strip.pack_start(&new_tab_button, false, false, 0);
    titlebar.set_custom_title(Some(&tab_strip));

    let stack = gtk::Stack::new();

    let title_area = draggable(&titlebar, window.gtk_window());
    title_area.set_widget_name("drag-top");
    let toolbar_area = draggable(&toolbar, window.gtk_window());
    vbox.pack_start(&title_area, false, false, 0);
    vbox.pack_start(&toolbar_area, false, false, 0);
    vbox.pack_start(&stack, true, true, 0);
    titlebar.show_all();
    toolbar.show_all();
    stack.show();

    let browser = Browser {
        window: window.gtk_window().clone(),
        stack: stack.clone(),
        pinned_box,
        normal_box,
        tabs: Rc::new(RefCell::new(Vec::new())),
        context: Rc::new(RefCell::new(WebContext::new(None))),
        address_bar: address_bar.clone(),
        back_button: back_button.clone(),
        forward_button: forward_button.clone(),
    };

    // Saved search engine; Google by default
    let saved = fs::read_to_string(engine_file()).unwrap_or_default();
    let selected = Rc::new(std::cell::Cell::new(
        ENGINES.iter().position(|e| e.name == saved.trim()).unwrap_or(1),
    ));
    show_engine(&address_bar, &ENGINES[selected.get()]);

    let engine_menu = gtk::Menu::new();
    for (index, engine) in ENGINES.iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.pack_start(&gtk::Image::from_pixbuf(engine_icon(engine).as_ref()), false, false, 0);
        row.pack_start(&gtk::Label::new(Some(engine.name)), false, false, 0);
        let item = gtk::MenuItem::new();
        item.add(&row);
        let (entry, selected) = (address_bar.clone(), selected.clone());
        item.connect_activate(move |_| {
            selected.set(index);
            show_engine(&entry, &ENGINES[index]);
            if let Err(e) = fs::write(engine_file(), ENGINES[index].name) {
                eprintln!("Gagal menyimpan search engine: {e}");
            }
        });
        engine_menu.append(&item);
    }
    engine_menu.show_all();
    address_bar.connect_icon_press(move |_, position, event| {
        if position == gtk::EntryIconPosition::Primary {
            engine_menu.popup_at_pointer(Some(event));
        }
    });

    // Switching tabs updates the highlight and the toolbar
    let b = browser.clone();
    stack.connect_visible_child_notify(move |_| b.on_tab_switched());

    let b = browser.clone();
    new_tab_button.connect_clicked(move |_| {
        if let Err(e) = b.open_tab(None) {
            eprintln!("Gagal membuka tab: {e}");
        }
    });

    // Toolbar buttons always act on the visible tab
    let b = browser.clone();
    back_button.connect_clicked(move |_| {
        if let Some(engine) = b.current_engine() {
            engine.go_back();
        }
    });
    let b = browser.clone();
    forward_button.connect_clicked(move |_| {
        if let Some(engine) = b.current_engine() {
            engine.go_forward();
        }
    });
    let b = browser.clone();
    reload_button.connect_clicked(move |_| {
        if let Some(engine) = b.current_engine() {
            engine.reload();
        }
    });

    let b = browser.clone();
    let current = selected.clone();
    address_bar.connect_activate(move |entry| {
        let text = entry.text();
        if text.trim().is_empty() {
            return;
        }
        if let Some(engine) = b.current_engine() {
            engine.load_uri(&normalize_url(&text, ENGINES[current.get()].url));
            engine.grab_focus();
        }
    });

    // Save a bookmark, one address per line
    let b = browser.clone();
    bookmark_button.connect_clicked(move |_| {
        let Some(url) = b.current_engine().and_then(|engine| engine.uri()) else { return };
        if url == "about:blank" {
            return;
        }
        let mut content = fs::read_to_string(bookmark_file()).unwrap_or_default();
        if !content.lines().any(|line| line == url.as_str()) {
            content.push_str(&format!("{url}\n"));
            if let Err(e) = fs::write(bookmark_file(), content) {
                eprintln!("Gagal menyimpan bookmark: {e}");
            }
        }
    });

    // The menu is rebuilt every time it is opened
    let bookmark_menu = gtk::Menu::new();
    menu_button.set_popup(Some(&bookmark_menu));
    let b = browser.clone();
    bookmark_menu.connect_show(move |menu| {
        for child in menu.children() {
            menu.remove(&child);
        }
        let content = fs::read_to_string(bookmark_file()).unwrap_or_default();
        for url in content.lines() {
            let item = gtk::MenuItem::with_label(url);
            let (b, url) = (b.clone(), url.to_string());
            item.connect_activate(move |_| {
                if let Some(engine) = b.current_engine() {
                    engine.load_uri(&url);
                }
            });
            menu.append(&item);
        }
        if content.is_empty() {
            let item = gtk::MenuItem::with_label("Belum ada bookmark");
            item.set_sensitive(false);
            menu.append(&item);
        }
        menu.show_all();
    });

    // Shortcuts: Ctrl+T new tab, Ctrl+W close tab, Ctrl+L focus address bar
    let b = browser.clone();
    window.gtk_window().connect_key_press_event(move |_, key| {
        if !key.state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            return gtk::glib::Propagation::Proceed; // let the page/entry handle it
        }
        match key.keyval().to_lower() {
            gtk::gdk::keys::constants::t => {
                if let Err(e) = b.open_tab(None) {
                    eprintln!("Gagal membuka tab: {e}");
                }
            }
            gtk::gdk::keys::constants::w => {
                if let Some(page) = b.stack.visible_child() {
                    b.close_tab(&page);
                }
            }
            gtk::gdk::keys::constants::l => b.address_bar.grab_focus(),
            _ => return gtk::glib::Propagation::Proceed,
        }
        gtk::glib::Propagation::Stop
    });

    // First tab: use the command line argument if there is one
    let search = ENGINES[selected.get()].url;
    browser.open_tab(std::env::args().nth(1).map(|arg| normalize_url(&arg, search)))?;

    event_loop.run(move |event, _, control_flow| {
        let _keep_alive = &browser; // keeps all webviews alive
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *control_flow = ControlFlow::Exit;
        }
    });
}