// Building a new tab: its web page and its button in the title bar
use super::{
    ANIMATION_MS, Start, Tab,
    rules::{ICON_GAP, TAB_GAP, TAB_HEIGHT, TAB_SPACING},
};
use crate::browser::{Browser, counter, sleep, tab_icon::TabIcon};
use crate::navigation::is_private;
use crate::ui::widgets::icon_button;
use gtk::prelude::*;
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

const BLANK_PAGE: &str = "<html><body></body></html>";

// The widgets of one tab button
struct TabButton {
    button: gtk::EventBox,
    content: gtk::Box,
    icon: TabIcon,
    title: gtk::Label,
    close_button: gtk::Button,
    revealer: gtk::Revealer,
}

impl Browser {
    pub(super) fn create_tab(&self, start: Start) -> wry::Result<webkit2gtk::WebView> {
        self.save_address_state();
        let opener = match start {
            Start::FromPage(opener) => Some(opener),
            _ => None,
        };
        let group = opener
            .and_then(|opener| {
                let tabs = self.tabs.borrow();
                tabs.iter()
                    .find(|t| &t.webview.webview() == opener)
                    .map(|t| t.group)
            })
            .unwrap_or_else(sleep::new_group);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let is_empty = matches!(start, Start::Empty);
        let start_url = match &start {
            Start::Address(url) => url.clone(),
            _ => "about:blank".into(),
        };

        let webview = self.build_webview(&page, start)?;
        let engine = webview.webview();
        self.prepare_page(&page, &engine, &start_url, opener.is_some());
        let tab = self.build_tab_button(&page, &engine);
        self.connect_icon(&engine, &tab.icon);
        self.connect_page_events(&engine, &tab.title, &tab.button);

        // Register the tab BEFORE showing it, so the switch handler can find it
        let revealer = tab.revealer.clone();
        self.normal_box.pack_start(&revealer, false, false, 0);
        self.tabs.borrow_mut().push(Tab {
            blocked: Default::default(),
            page: page.clone(),
            webview,
            button: tab.button,
            icon: tab.icon,
            revealer: tab.revealer,
            content: tab.content,
            title: tab.title,
            close_button: tab.close_button,
            pinned: false,
            restored_url: None,
            draft: None,
            address_focused: is_empty, // empty tab: ready to type right away
            selection: (0, 0),
            search: None,
            anim: None,
            last_active: std::time::Instant::now(),
            sleeping: false,
            group,
        });
        self.stack.add(&page);
        page.show_all();
        self.stack.set_visible_child(&page);
        revealer.set_reveal_child(true);
        self.schedule_resize();
        Ok(engine)
    }

    fn build_webview(&self, page: &gtk::Box, start: Start) -> wry::Result<WebView> {
        let mut context = self.context.borrow_mut();
        let (browser, source) = (self.clone(), page.clone());
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_focused(false)
            .with_incognito(is_private())
            .with_initialization_script(counter::SCRIPT)
            .with_ipc_handler(move |request| {
                browser
                    .owner(&source)
                    .on_page_message(&source, request.body())
            });
        let browser = self.clone();
        let builder = builder.with_new_window_req_handler(move |url, features| {
            let opener = &features.opener.webview;
            browser.owner(opener).open_from_page(&url, opener)
        });
        let builder = match start {
            Start::FromPage(opener) => builder.with_related_view(opener.clone()),
            Start::Address(url) => builder.with_url(url),
            Start::Empty => builder.with_html(BLANK_PAGE),
            Start::Nothing => builder, // no page process until it is needed
        };
        builder.build_gtk(page)
    }

    fn build_tab_button(&self, page: &gtk::Box, engine: &webkit2gtk::WebView) -> TabButton {
        // Tab: icon + title + close button
        let button = gtk::EventBox::new(); // EventBox lets a plain box receive clicks
        button.style_context().add_class("tab");
        button.set_size_request(TAB_HEIGHT, TAB_HEIGHT);
        button.set_valign(gtk::Align::End); // tabs stand on the toolbar
        button.set_margin_top(TAB_GAP);
        button.set_margin_bottom(TAB_GAP);
        button.set_margin_end(TAB_SPACING); // space between tabs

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
        icon.update(engine, self.dark.get());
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
        close_button.connect_clicked(move |_| {
            browser
                .owner(&closing_page)
                .close_tab(closing_page.upcast_ref())
        });

        self.connect_tab_drag(&button, &close_button, page);

        // Left click is handled with dragging; middle click = close, right = menu
        let browser = self.clone();
        let clicked_page = page.clone();
        button.connect_button_press_event(move |_, event| {
            let browser = browser.owner(&clicked_page);
            let page: &gtk::Widget = clicked_page.upcast_ref();
            match event.button() {
                2 => browser.close_tab(page),
                3 => browser.show_tab_menu(page, event),
                _ => {}
            }
            gtk::glib::Propagation::Stop
        });

        TabButton {
            button,
            content,
            icon,
            title,
            close_button,
            revealer,
        }
    }
}
