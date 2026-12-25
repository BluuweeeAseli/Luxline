use super::Browser;
use super::tab_icon::TabIcon;
use crate::background;
use crate::ui::{theme::page_color, widgets::icon_button};
use gtk::prelude::*;
use std::time::Duration;
use webkit2gtk::{LoadEvent, WebContextExt, WebViewExt};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};
use crate::navigation::is_private;

const BLANK_PAGE: &str = "<html><body></body></html>";
const ANIMATION_MS: u32 = 180;

pub(super) struct Tab {
    pub(super) page: gtk::Box,
    pub(super) webview: WebView,
    pub(super) button: gtk::EventBox,
    pub(super) icon: TabIcon,
    revealer: gtk::Revealer, // animates open and close
    content: gtk::Box,
    title: gtk::Label,
    close_button: gtk::Button,
    pinned: bool,
    pub(super) draft: Option<String>,
    pub(super) address_focused: bool,
    pub(super) selection: (i32, i32),
    pub(super) search: Option<usize>, // search engine locked to this tab
}

impl Browser {
    pub fn new_tab(&self) {
        if let Err(e) = self.open_tab(None) {
            eprintln!("Failed to open tab: {e}");
        }
    }

    pub fn open_tab(&self, url: Option<String>) -> wry::Result<()> {
        self.save_address_state();
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let is_empty = url.is_none();
        let start_url = url.clone().unwrap_or_else(|| "about:blank".into());

        let webview = {
            let mut context = self.context.borrow_mut();
            let builder = WebViewBuilder::new_with_web_context(&mut context)
                .with_focused(false)
                .with_incognito(is_private());
            let builder = match url {
                Some(url) => builder.with_url(url),
                None => builder.with_html(BLANK_PAGE),
            };
            builder.build_gtk(&page)?
        };
        let engine = webview.webview();
        self.connect_context_menu(&engine);
        engine.set_background_color(&page_color(&start_url, self.dark.get()));
        if let Some(context) = engine.context() {
            context.set_favicon_database_directory(None);
        }

        let button = gtk::EventBox::new();
        button.style_context().add_class("tab");
        button.set_size_request(32, 32);
        button.set_valign(gtk::Align::Center);
        button.set_margin_top(4);
        button.set_margin_bottom(4);
        button.add_events(
            gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK,
        );
        button.connect_enter_notify_event(|tab, _| {
            tab.style_context().add_class("hover");
            gtk::glib::Propagation::Proceed
        });
        button.connect_leave_notify_event(|tab, event| {
            if event.detail() != gtk::gdk::NotifyType::Inferior {
                tab.style_context().remove_class("hover");
            }
            gtk::glib::Propagation::Proceed
        });

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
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
            tab_button.set_tooltip_text(Some(text));
        });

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
            if event == LoadEvent::Finished {
                browser.paint_blank(engine);
            }
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
        });

        self.normal_box.pack_start(&revealer, false, false, 0);
        self.tabs.borrow_mut().push(Tab {
            search: None,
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
            address_focused: is_empty,
            selection: (0, 0),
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

    // Share the free space between the tabs
    fn resize_tabs(&self) {
        let current = self.stack.visible_child();
        let tabs = self.tabs.borrow();
        let pinned = tabs.iter().filter(|t| t.pinned).count() as i32;
        let normal = tabs.len() as i32 - pinned;
        let free = self.strip.allocated_width() - 40 - pinned * 44;
        let width = (free / normal.max(1) - 4).clamp(32, 190);

        for (index, tab) in tabs.iter().enumerate() {
            let active = current.as_ref() == Some(tab.page.upcast_ref());
            let compact = tab.pinned || width < 80;
            let size = if tab.pinned { 40 } else { width };
            if tab.button.width_request() != size {
                tab.button.set_size_request(size, 32);
            }
            tab.title.set_visible(!compact);
            tab.close_button.set_visible(!tab.pinned && (!compact || active));
            tab.icon.area.set_visible(tab.pinned || !(active && width < 64));
            tab.content.set_halign(if compact { gtk::Align::Center } else { gtk::Align::Fill });
            let margin = if compact { 4 } else { 8 };
            tab.content.set_margin_start(margin);
            tab.content.set_margin_end(margin);
            if active {
                let x = (index as i32 * (width + 4)) as f64;
                self.scroller.hadjustment().clamp_page(x, x + size as f64);
            }
        }
    }

    // Apply the chosen background to an empty page
    fn paint_blank(&self, engine: &webkit2gtk::WebView) {
        if engine.uri().is_some_and(|u| u != "about:blank") {
            return;
        }
        if let Some(tab) = self.tabs.borrow().iter().find(|t| &t.webview.webview() == engine) {
            if let Err(e) = tab.webview.evaluate_script(&background::script()) {
                eprintln!("Failed to set background: {e}");
            }
        }
    }

    pub fn refresh_backgrounds(&self) {
        let engines: Vec<_> = self.tabs.borrow().iter().map(|t| t.webview.webview()).collect();
        for engine in engines {
            self.paint_blank(&engine);
        }
    }

    pub(super) fn switch_to(&self, page: &gtk::Widget) {
        self.save_address_state();
        self.stack.set_visible_child(page);
    }

    pub(super) fn index_of(&self, page: &gtk::Widget) -> Option<usize> {
        self.tabs
            .borrow()
            .iter()
            .position(|tab| tab.page.upcast_ref::<gtk::Widget>() == page)
    }

    fn toggle_pin(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else { return };
        {
            let mut tabs = self.tabs.borrow_mut();
            let mut tab = tabs.remove(index);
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
        }
        self.schedule_resize();
    }

    fn show_tab_menu(&self, page: &gtk::Widget, event: &gtk::gdk::EventButton) {
        let Some(index) = self.index_of(page) else { return };
        let pinned = self.tabs.borrow()[index].pinned;

        let menu = gtk::Menu::new();
        let pin_item = gtk::MenuItem::with_label(if pinned { "Unpin tab" } else { "Pin tab" });
        let close_item = gtk::MenuItem::with_label("Close tab");
        let (browser, target) = (self.clone(), page.clone());
        pin_item.connect_activate(move |_| browser.toggle_pin(&target));
        let (browser, target) = (self.clone(), page.clone());
        close_item.connect_activate(move |_| browser.close_tab(&target));
        menu.append(&pin_item);
        menu.append(&close_item);
        menu.show_all();
        menu.popup_easy(event.button(), event.time());
    }

    pub fn close_current_tab(&self) {
        if let Some(page) = self.stack.visible_child() {
            self.close_tab(&page);
        }
    }

    fn close_tab(&self, page: &gtk::Widget) {
        let Some(index) = self.index_of(page) else { return };
        if self.tabs.borrow().len() <= 1 {
            self.window.close();
            return;
        }
        let closed = self.tabs.borrow_mut().remove(index);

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
        let tab_box = if closed.pinned { self.pinned_box.clone() } else { self.normal_box.clone() };
        let revealer = closed.revealer.clone();
        let browser = self.clone();
        let delay = Duration::from_millis(ANIMATION_MS as u64);
        gtk::glib::timeout_add_local_once(delay, move || {
            tab_box.remove(&revealer);
            browser.schedule_resize();
        });
    }
}