use super::counter;
use super::downloads;
use super::{Browser, history_page, tab_icon::TabIcon};
use crate::navigation::is_private;
use crate::ui::{theme::page_color, widgets::icon_button};
use crate::{background, history};
use gtk::prelude::*;
use std::time::Duration;
use webkit2gtk::{LoadEvent, WebContextExt, WebViewExt};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

const BLANK_PAGE: &str = "<html><body></body></html>";
const ANIMATION_MS: u32 = 180;
const ICON_GAP: i32 = 10; // left edge, icon to title, and both sides of a pinned tab

// One tab = one GTK container holding one webview
pub(super) struct Tab {
    pub(super) page: gtk::Box,
    pub(super) webview: WebView, // must be stored, dropping it destroys the web page
    pub(super) button: gtk::EventBox, // the tab in the title bar
    pub(super) icon: TabIcon,
    pub(super) revealer: gtk::Revealer, // animates open and close
    content: gtk::Box,
    title: gtk::Label,
    close_button: gtk::Button,
    pub(super) pinned: bool,
    // Address bar state of this tab
    pub(super) draft: Option<String>,
    pub(super) address_focused: bool,
    pub(super) selection: (i32, i32),
    pub(super) search: Option<usize>, // search engine locked to this tab
    anim: Option<i32>,                // current width while pinning or unpinning
    pub(super) blocked: std::collections::HashSet<String>,
}

impl Browser {
    pub fn new_tab(&self) {
        if let Err(e) = self.open_tab(None) {
            eprintln!("Failed to open tab: {e}");
        }
    }

    // Open a new tab. `url = None` means an empty tab.
    pub fn open_tab(&self, url: Option<String>) -> wry::Result<()> {
        self.save_address_state();
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let is_empty = url.is_none();
        let start_url = url.clone().unwrap_or_else(|| "about:blank".into());

        let webview = {
            let mut context = self.context.borrow_mut();
            let (browser, source) = (self.clone(), page.clone());
            let builder = WebViewBuilder::new_with_web_context(&mut context)
                .with_focused(false)
                .with_incognito(is_private())
                .with_initialization_script(counter::SCRIPT)
                .with_ipc_handler(move |request| browser.on_page_message(&source, request.body()));
            let builder = match url {
                Some(url) => builder.with_url(url),
                None => builder.with_html(BLANK_PAGE),
            };
            builder.build_gtk(&page)?
        };
        let engine = webview.webview();
        self.connect_context_menu(&engine);
        self.connect_https_only(&engine);
        history_page::register(&engine, &self.downloads_popup);
        downloads::allow(&engine);
        self.apply_shields(&engine);
        engine.set_background_color(&page_color(&start_url, self.dark.get()));
        // Favicons are only available after the favicon database is enabled
        if let Some(context) = engine.context() {
            context.set_favicon_database_directory(None);
        }

        // Tab: icon + title + close button
        let button = gtk::EventBox::new(); // EventBox lets a plain box receive clicks
        button.style_context().add_class("tab");
        button.set_size_request(32, 32);
        button.set_valign(gtk::Align::Center);
        button.set_margin_top(4);
        button.set_margin_bottom(4);
        button.set_margin_end(4); // space between tabs

        // The "hover" class is set by hand so it works reliably on an EventBox
        button.add_events(
            gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK,
        );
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

        let content = gtk::Box::new(gtk::Orientation::Horizontal, ICON_GAP);
        let icon = TabIcon::new();
        icon.update(&engine, self.dark.get());
        let title = gtk::Label::new(Some("New Tab"));
        title.set_max_width_chars(1); // the tab width decides how much is shown
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let close_button = icon_button("window-close-symbolic", "Close tab (Ctrl+W)");
        close_button.set_valign(gtk::Align::Center);
        content.pack_start(&icon.area, false, false, 0);
        content.pack_start(&title, true, true, 0);
        content.pack_start(&close_button, false, false, 0);
        button.add(&content);

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        revealer.set_transition_duration(ANIMATION_MS);
        revealer.add(&button);
        revealer.show_all();

        let browser = self.clone();
        let closing_page = page.clone();
        close_button.connect_clicked(move |_| browser.close_tab(closing_page.upcast_ref()));

        // Left click = open, middle click = close, right click = menu
        let browser = self.clone();
        let clicked_page = page.clone();
        button.connect_button_press_event(move |_, event| {
            let page: &gtk::Widget = clicked_page.upcast_ref();
            match event.button() {
                1 => browser.switch_to(page),
                2 => browser.close_tab(page),
                3 => browser.show_tab_menu(page, event),
                _ => {}
            }
            gtk::glib::Propagation::Stop
        });

        // Keep the tab icon in sync with the page
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_favicon_notify(move |e| i.update(e, dark.get()));
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_is_loading_notify(move |e| i.update(e, dark.get()));
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_uri_notify(move |e| i.update(e, dark.get()));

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
            let color = page_color(url.as_deref().unwrap_or(""), browser.dark.get());
            engine.set_background_color(&color);
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
        });

        let browser = self.clone();
        engine.connect_load_changed(move |engine, event| {
            if event == LoadEvent::Started {
                browser.reset_blocked(engine);
            }
            if event == LoadEvent::Finished {
                browser.apply_shields(engine);
                let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
                let title = engine.title().map(|t| t.to_string()).unwrap_or_default();
                history::add(&url, &title);
                browser.paint_blank(engine);
            }
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
        });

        // Register the tab BEFORE showing it, so the switch handler can find it
        self.normal_box.pack_start(&revealer, false, false, 0);
        self.tabs.borrow_mut().push(Tab {
            blocked: Default::default(),
            page: page.clone(),
            webview,
            button,
            icon,
            revealer: revealer.clone(),
            content,
            title,
            close_button,
            pinned: false,
            draft: None,
            address_focused: is_empty, // empty tab: ready to type right away
            selection: (0, 0),
            search: None,
            anim: None,
        });
        self.stack.add(&page);
        page.show_all();
        self.stack.set_visible_child(&page);
        revealer.set_reveal_child(true);
        self.schedule_resize();
        Ok(())
    }

    // Wait for GTK to finish its layout before changing sizes
    pub fn schedule_resize(&self) {
        let browser = self.clone();
        gtk::glib::idle_add_local_once(move || browser.resize_tabs());
    }

    // Width of a pinned tab and of a normal tab
    fn tab_widths(&self) -> (i32, i32) {
        let tabs = self.tabs.borrow();
        let pinned = tabs.iter().filter(|t| t.pinned).count() as i32;
        let normal = tabs.len() as i32 - pinned;
        let pinned_size = 18 + 2 * ICON_GAP; // 18 = icon width
        let free = self.strip.allocated_width() - 40 - pinned * (pinned_size + 4);
        (pinned_size, (free / normal.max(1) - 4).clamp(32, 190))
    }

    // Share the free space between the tabs
    fn resize_tabs(&self) {
        let (pinned_size, width) = self.tab_widths();
        let current = self.stack.visible_child();
        let mut x = 0;
        for tab in self.tabs.borrow().iter() {
            let active = current.as_ref() == Some(tab.page.upcast_ref());
            let size = tab
                .anim
                .unwrap_or(if tab.pinned { pinned_size } else { width });
            // Layout follows the width on screen, so it changes smoothly
            let compact = size < 80;
            if tab.button.width_request() != size {
                tab.button.set_size_request(size, 32);
            }
            tab.title.set_visible(!compact);
            tab.close_button
                .set_visible(!tab.pinned && (!compact || active));
            tab.icon
                .area
                .set_visible(tab.pinned || !(active && size < 64));
            tab.content.set_halign(if compact {
                gtk::Align::Center
            } else {
                gtk::Align::Fill
            });
            let (start, end) = match (compact, tab.pinned) {
                (true, true) => (0, 0), // centered, so both sides are ICON_GAP
                (true, false) => (4, 4),
                (false, _) => (ICON_GAP, 8),
            };
            tab.content.set_margin_start(start);
            tab.content.set_margin_end(end);
            if active {
                self.scroller
                    .hadjustment()
                    .clamp_page(x as f64, (x + size) as f64);
            }
            x += size + 4;
        }
    }

    // Apply the chosen background to an empty page
    fn paint_blank(&self, engine: &webkit2gtk::WebView) {
        if engine.uri().is_some_and(|u| u != "about:blank") {
            return;
        }
        if let Some(tab) = self
            .tabs
            .borrow()
            .iter()
            .find(|t| &t.webview.webview() == engine)
        {
            if let Err(e) = tab.webview.evaluate_script(&background::script()) {
                eprintln!("Failed to set background: {e}");
            }
        }
    }

    pub fn refresh_backgrounds(&self) {
        let engines: Vec<_> = self
            .tabs
            .borrow()
            .iter()
            .map(|t| t.webview.webview())
            .collect();
        for engine in engines {
            self.paint_blank(&engine);
        }
    }

    pub(super) fn switch_to(&self, page: &gtk::Widget) {
        self.save_address_state();
        self.stack.set_visible_child(page);
    }

    // Position of a page in the tab list
    pub(super) fn index_of(&self, page: &gtk::Widget) -> Option<usize> {
        self.tabs
            .borrow()
            .iter()
            .position(|tab| tab.page.upcast_ref::<gtk::Widget>() == page)
    }

    // Move the tab to the other group, then animate its width
    pub(super) fn toggle_pin(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        let from_width = {
            let mut tabs = self.tabs.borrow_mut();
            if tabs[index].anim.is_some() {
                return; // already animating
            }
            let mut tab = tabs.remove(index);
            let from_width = tab.button.allocated_width();
            tab.anim = Some(from_width);
            tab.pinned = !tab.pinned;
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
            from.remove(&tab.revealer);
            to.pack_start(&tab.revealer, false, false, 0);
            if !tab.pinned {
                to.reorder_child(&tab.revealer, 0);
            }
            let pinned_count = tabs.iter().filter(|t| t.pinned).count();
            tabs.insert(pinned_count, tab);
            from_width
        };
        self.resize_tabs();
        self.animate_width(page.clone(), from_width);
    }

    fn animate_width(&self, page: gtk::Widget, from: i32) {
        let browser = self.clone();
        let start = gtk::glib::monotonic_time(); // microseconds
        gtk::glib::timeout_add_local(Duration::from_millis(15), move || {
            let Some(index) = browser.index_of(&page) else {
                return gtk::glib::ControlFlow::Break; // tab was closed
            };
            let elapsed = (gtk::glib::monotonic_time() - start) as f64;
            let t = (elapsed / (ANIMATION_MS as f64 * 1000.0)).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3); // fast start, soft stop
            let (pinned_size, width) = browser.tab_widths();
            let done = t >= 1.0;
            {
                let mut tabs = browser.tabs.borrow_mut();
                let tab = &mut tabs[index];
                let to = if tab.pinned { pinned_size } else { width };
                let now = from as f64 + (to - from) as f64 * eased;
                tab.anim = (!done).then_some(now.round() as i32);
            }
            browser.resize_tabs();
            if done {
                gtk::glib::ControlFlow::Break
            } else {
                gtk::glib::ControlFlow::Continue
            }
        });
    }

    // Right click menu of a tab
    pub fn close_current_tab(&self) {
        if let Some(page) = self.stack.visible_child() {
            self.close_tab(&page);
        }
    }

    // Close a tab. Closing the last one closes the window.
    pub(super) fn close_tab(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        if self.tabs.borrow().len() <= 1 {
            self.window.close();
            return;
        }
        // The list must not be borrowed while GTK is running handlers
        let closed = self.tabs.borrow_mut().remove(index);

        if let Some(url) = closed
            .webview
            .webview()
            .uri()
            .filter(|u| u != "about:blank")
        {
            self.closed.borrow_mut().push(url.into());
        }

        if self.stack.visible_child().as_ref() == Some(page) {
            let next = {
                let tabs = self.tabs.borrow();
                tabs[index.min(tabs.len() - 1)].page.clone()
            };
            self.stack.set_visible_child(&next);
        }
        self.stack.remove(page);

        // Shrink first, then remove the tab from the title bar
        closed.revealer.set_reveal_child(false);
        let tab_box = if closed.pinned {
            self.pinned_box.clone()
        } else {
            self.normal_box.clone()
        };
        let revealer = closed.revealer.clone();
        let browser = self.clone();
        let delay = Duration::from_millis(ANIMATION_MS as u64);
        gtk::glib::timeout_add_local_once(delay, move || {
            tab_box.remove(&revealer);
            browser.schedule_resize();
        });
    }
}
