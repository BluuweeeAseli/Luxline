// What a tab's web page is connected to: settings, filters and its events
use crate::browser::{Browser, downloads, history_page, tab_icon::TabIcon};
use crate::ui::theme::page_color;
use crate::{background, data::history};
use gtk::prelude::*;
use webkit2gtk::{
    LoadEvent, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt,
    URIRequestExt, WebContextExt, WebViewExt,
};
use wry::WebViewExtUnix;

impl Browser {
    pub(super) fn prepare_page(
        &self,
        page: &gtk::Box,
        engine: &webkit2gtk::WebView,
        start_url: &str,
        opened_by_page: bool,
    ) {
        self.connect_context_menu(engine);
        self.connect_proxy_password(engine);
        self.connect_https_only(engine);
        // A related view shares its context, which is already being watched
        if !opened_by_page {
            history_page::register(engine, &self.downloads_popup);
        }
        // window.close() from a page that a script opened
        let (browser, closing) = (self.clone(), page.clone());
        engine.connect_close(move |_| {
            let (browser, closing) = (browser.clone(), closing.clone());
            gtk::glib::idle_add_local_once(move || {
                browser.owner(&closing).close_tab(closing.upcast_ref())
            });
        });
        // Lets a popup that only served a download close itself afterwards
        if opened_by_page {
            downloads::mark_popup(engine);
        }
        downloads::allow(engine);
        self.apply_shields(engine);
        engine.set_background_color(&page_color(start_url, self.dark.get()));
        // Favicons are only available after the favicon database is enabled
        if let Some(context) = engine.context() {
            context.set_favicon_database_directory(None);
        }
    }

    // Keep the tab button, the toolbar and the filters in step with the page
    pub(super) fn connect_page_events(
        &self,
        engine: &webkit2gtk::WebView,
        title: &gtk::Label,
        button: &gtk::EventBox,
    ) {
        let (tab_title, tab_button) = (title.clone(), button.clone());
        engine.connect_title_notify(move |engine| {
            // Ending the page process must not rename a sleeping tab
            if tab_button.style_context().has_class("sleeping") {
                return;
            }
            let text = engine.title().map(|t| t.to_string()).unwrap_or_default();
            let text = if text.is_empty() { "New Tab" } else { &text };
            tab_title.set_text(text);
            tab_button.set_tooltip_text(Some(text)); // pinned tabs only show the icon
        });

        // Only the visible tab may change the toolbar
        let browser = self.clone();
        engine.connect_uri_notify(move |engine| {
            let browser = browser.owner(engine);
            let url = engine.uri();
            let color = page_color(url.as_deref().unwrap_or(""), browser.dark.get());
            engine.set_background_color(&color);
            if browser.is_current(engine) {
                browser.refresh_toolbar(engine);
            }
            browser.save_pinned(); // a pinned tab may have moved to another page
        });

        // The server has answered but the document is not parsed yet: the last
        // moment to set this site's rules (load events arrive too late for that)
        let browser = self.clone();
        engine.connect_decide_policy(move |engine, decision, kind| {
            let url = decision
                .downcast_ref::<ResponsePolicyDecision>()
                .filter(|_| kind == PolicyDecisionType::Response)
                .filter(|response| response.is_main_frame_main_resource()) // skip frames
                .and_then(|response| response.request())
                .and_then(|request| request.uri());
            if let Some(url) = url {
                browser.owner(engine).apply_page_rules(engine, &url);
            }
            false
        });

        let browser = self.clone();
        engine.connect_load_changed(move |engine, event| {
            let browser = browser.owner(engine);
            if event == LoadEvent::Started {
                browser.reset_blocked(engine);
            }
            // Content filters also cover requests made while loading
            if matches!(event, LoadEvent::Started | LoadEvent::Redirected) {
                let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
                browser.apply_page_rules(engine, &url);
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
    }

    // Keep the tab icon in sync with the page
    pub(super) fn connect_icon(&self, engine: &webkit2gtk::WebView, icon: &TabIcon) {
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_favicon_notify(move |e| i.update(e, dark.get()));
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_is_loading_notify(move |e| i.update(e, dark.get()));
        let (i, dark) = (icon.clone(), self.dark.clone());
        engine.connect_uri_notify(move |e| i.update(e, dark.get()));
    }

    // Apply the chosen background to an empty page
    fn paint_blank(&self, engine: &webkit2gtk::WebView) {
        // A script would start the page process of a tab that is not loaded
        let unloaded = self
            .tabs
            .borrow()
            .iter()
            .any(|t| t.sleeping && &t.webview.webview() == engine);
        if unloaded {
            return;
        }
        if engine.uri().is_some_and(|u| u != "about:blank") {
            return;
        }
        if let Some(tab) = self
            .tabs
            .borrow()
            .iter()
            .find(|t| &t.webview.webview() == engine)
            && let Err(e) = tab.webview.evaluate_script(&background::script())
        {
            log::warn!("Failed to set background: {e}");
        }
    }

    pub fn refresh_backgrounds(&self) {
        for browser in Self::all() {
            let engines: Vec<_> = browser
                .tabs
                .borrow()
                .iter()
                .map(|t| t.webview.webview())
                .collect();
            for engine in engines {
                browser.paint_blank(&engine);
            }
        }
    }
}
