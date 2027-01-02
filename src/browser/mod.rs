mod close_warning;
mod context_menu;
mod counter;
mod dns;
mod downloads;
mod history_page;
mod https;
mod lists;
mod pinned;
mod settings_page;
mod shields;
mod sleep;
mod tab_icon;
mod tab_menu;
mod tabs;
mod windows;

use crate::data::bookmarks;
use crate::data::storage::data_file;
use crate::navigation::{display_url, normalize_url};
use crate::search::ENGINES;
use crate::ui::downloads_popup::DownloadsPopup;
use crate::ui::{search_menu, site_info, theme::page_color, titlebar::TitleBar, toolbar::Toolbar};
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use tabs::Tab;
use webkit2gtk::WebViewExt;
use wry::{WebContext, WebViewExtUnix};

// Everything the event handlers need. Cloning is cheap: it only copies references.
#[derive(Clone)]
pub struct Browser {
    window: gtk::ApplicationWindow,
    strip: gtk::Box,
    scroller: gtk::ScrolledWindow,
    stack: gtk::Stack,
    pinned_box: gtk::Box,
    normal_box: gtk::Box,
    tabs: Rc<RefCell<Vec<Tab>>>,
    context: Rc<RefCell<WebContext>>,
    address_bar: gtk::Entry,
    back_button: gtk::Button,
    forward_button: gtk::Button,
    bookmark_button: gtk::Button,
    bookmark_icon: gtk::DrawingArea,
    bookmarked: Rc<Cell<bool>>,
    gear: gtk::Button,         // only shown on the New Tab page
    selected: Rc<Cell<usize>>, // search engine for new searches
    dark: Rc<Cell<bool>>,
    syncing: Rc<Cell<bool>>, // true while the code itself changes the address bar
    closed: Rc<RefCell<Vec<String>>>,
    downloads_popup: DownloadsPopup,
    shields: Rc<shields::Shields>,
    https: Rc<https::Https>,
    counter: Rc<RefCell<Option<std::sync::mpsc::Sender<counter::Check>>>>,
    kept_pinned: Rc<RefCell<Vec<String>>>, // pinned tabs of closed windows
    slide: Rc<tabs::Slide>,                // tabs being dragged
    menu_icon: gtk::DrawingArea,
}

impl Browser {
    // `first` is an already open window, which shares its engine data
    pub fn new(
        window: gtk::ApplicationWindow,
        stack: gtk::Stack,
        titlebar: &TitleBar,
        toolbar: &Toolbar,
        gear: gtk::Button,
        selected: Rc<Cell<usize>>,
        first: Option<&Browser>,
    ) -> Self {
        let context = match first {
            Some(first) => first.context.clone(),
            None => {
                let folder = data_file("webdata"); // cookies and site data
                if let Err(e) = std::fs::create_dir_all(&folder) {
                    log::error!("Failed to create web data folder: {e}");
                }
                Rc::new(RefCell::new(WebContext::new(Some(folder))))
            }
        };
        let browser = Browser {
            context,
            counter: first.map(|f| f.counter.clone()).unwrap_or_default(),
            shields: first.map(|f| f.shields.clone()).unwrap_or_default(),
            https: first.map(|f| f.https.clone()).unwrap_or_default(),
            closed: first.map(|f| f.closed.clone()).unwrap_or_default(),
            kept_pinned: first.map(|f| f.kept_pinned.clone()).unwrap_or_default(),
            dark: first.map(|f| f.dark.clone()).unwrap_or_default(),
            slide: Rc::default(),
            downloads_popup: toolbar.downloads.clone(),
            window,
            strip: titlebar.strip.clone(),
            scroller: titlebar.scroller.clone(),
            stack,
            pinned_box: titlebar.pinned_box.clone(),
            normal_box: titlebar.normal_box.clone(),
            tabs: Rc::new(RefCell::new(Vec::new())),
            address_bar: toolbar.address_bar.clone(),
            back_button: toolbar.back_button.clone(),
            forward_button: toolbar.forward_button.clone(),
            bookmark_button: toolbar.bookmark_button.clone(),
            bookmark_icon: toolbar.bookmark_icon.clone(),
            bookmarked: toolbar.bookmarked.clone(),
            menu_icon: toolbar.menu_icon.clone(),
            gear,
            selected,
            syncing: Rc::new(Cell::new(false)),
        };
        browser.connect_slide(&browser.pinned_box);
        browser.connect_slide(&browser.normal_box);
        browser.connect_tab_carry(&titlebar.root);
        browser.register();
        browser
    }

    pub fn selected_engine(&self) -> Rc<Cell<usize>> {
        self.selected.clone()
    }

    pub fn redraw_menu_icon(&self) {
        self.menu_icon.queue_draw();
    }

    fn engine_of(&self, page: &gtk::Widget) -> Option<webkit2gtk::WebView> {
        let index = self.index_of(page)?;
        Some(self.tabs.borrow()[index].webview.webview())
    }

    fn current_index(&self) -> Option<usize> {
        let page = self.stack.visible_child()?;
        self.index_of(&page)
    }

    fn current_engine(&self) -> Option<webkit2gtk::WebView> {
        let page = self.stack.visible_child()?;
        self.engine_of(&page)
    }

    fn is_current(&self, engine: &webkit2gtk::WebView) -> bool {
        self.current_engine().as_ref() == Some(engine)
    }

    // Address of a page; empty for the New Tab page
    fn url_of(engine: &webkit2gtk::WebView) -> String {
        let url = engine.uri().map(|u| u.to_string()).unwrap_or_default();
        if url == "about:blank" {
            String::new()
        } else {
            url
        }
    }

    pub fn has_page(&self) -> bool {
        self.current_engine()
            .is_some_and(|e| !Self::url_of(&e).is_empty())
    }

    pub fn show_site_info(&self) {
        if let Some(engine) = self.current_engine() {
            let browser = self.clone();
            site_info::show(&self.address_bar, &engine, move || browser.show_shields());
        }
    }

    // Full address while editing, short address otherwise
    fn set_address(&self, url: &str, full: bool) {
        // Text that is still being typed wins over the page address
        let draft = self
            .current_index()
            .and_then(|i| self.tabs.borrow()[i].draft.clone());
        let shown = if full { url } else { display_url(url) };
        let text = draft.as_deref().unwrap_or(shown);
        if self.address_bar.text().as_str() != text {
            self.syncing.set(true);
            self.address_bar.set_text(text);
            self.syncing.set(false);
        }
    }

    pub fn on_address_focus(&self, focused: bool) {
        // Switching to another window must not change the address bar
        if !focused && !self.window.is_active() {
            return;
        }
        if let Some(engine) = self.current_engine() {
            self.set_address(&Self::url_of(&engine), focused);
        }
    }

    fn refresh_toolbar(&self, engine: &webkit2gtk::WebView) {
        let url = Self::url_of(engine);
        self.set_address(&url, self.address_bar.is_focus());
        if url.is_empty() {
            search_menu::show_engine(&self.address_bar, &ENGINES[self.selected.get()]);
        } else {
            let bad_certificate = self.certificate_failed(engine, &url);
            site_info::show_icon(&self.address_bar, &url, self.dark.get(), bad_certificate);
        }
        self.back_button.set_sensitive(engine.can_go_back());
        self.forward_button.set_sensitive(engine.can_go_forward());
        self.gear.set_visible(url.is_empty());
        self.show_bookmark_state(&url);
        self.show_shield(&url);
    }

    fn show_bookmark_state(&self, url: &str) {
        let active = !url.is_empty() && bookmarks::contains(url);
        self.bookmarked.set(active);
        self.bookmark_button.set_sensitive(!url.is_empty());
        self.bookmark_button.set_tooltip_text(Some(if active {
            "Remove bookmark"
        } else {
            "Bookmark this page"
        }));
        self.bookmark_icon.queue_draw();
    }

    fn set_draft(&self, draft: Option<String>) {
        if let Some(index) = self.current_index() {
            self.tabs.borrow_mut()[index].draft = draft;
        }
    }

    pub fn is_syncing(&self) -> bool {
        self.syncing.get()
    }

    pub fn on_address_edited(&self) {
        if !self.syncing.get() {
            self.set_draft(Some(self.address_bar.text().to_string()));
        }
    }

    fn save_address_state(&self) {
        let Some(index) = self.current_index() else {
            return;
        };
        let focused = self.address_bar.is_focus();
        let selection = self.address_bar.selection_bounds().unwrap_or_else(|| {
            let cursor = self.address_bar.position();
            (cursor, cursor)
        });
        let mut tabs = self.tabs.borrow_mut();
        tabs[index].address_focused = focused;
        tabs[index].selection = selection;
    }

    pub fn on_tab_switched(&self) {
        crate::ui::panel::close_for_tab_switch();
        let Some(current) = self.stack.visible_child() else {
            return;
        };
        for tab in self.tabs.borrow_mut().iter_mut() {
            let style = tab.button.style_context();
            // Inactivity is counted from the moment a tab is left
            if style.has_class("active") {
                tab.last_active = std::time::Instant::now();
            }
            if tab.page.upcast_ref::<gtk::Widget>() == &current {
                style.add_class("active");
            } else {
                style.remove_class("active");
            }
        }
        let Some(index) = self.index_of(&current) else {
            return;
        };
        self.wake(index);
        let (engine, focused, (start, end)) = {
            let tabs = self.tabs.borrow();
            let tab = &tabs[index];
            (tab.webview.webview(), tab.address_focused, tab.selection)
        };
        self.refresh_toolbar(&engine);
        if focused {
            self.address_bar.grab_focus_without_selecting();
            self.address_bar.select_region(start, end);
        } else {
            engine.grab_focus();
        }
    }

    pub fn navigate(&self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let (Some(index), Some(engine)) = (self.current_index(), self.current_engine()) else {
            return;
        };
        let blank = Self::url_of(&engine).is_empty();
        let search = {
            let mut tabs = self.tabs.borrow_mut();
            let tab = &mut tabs[index];
            // A tab keeps its search engine until it is on the New Tab page again
            let search = match tab.search {
                Some(search) if !blank => search,
                _ => self.selected.get(),
            };
            tab.search = Some(search);
            tab.draft = None;
            search
        };
        engine.load_uri(&self.upgrade_url(normalize_url(text, ENGINES[search].url)));
        engine.grab_focus();
    }

    pub fn reset_address(&self) {
        self.set_draft(None);
        if let Some(engine) = self.current_engine() {
            self.refresh_toolbar(&engine);
            self.address_bar.select_region(0, -1);
        }
    }

    pub fn focus_address_bar(&self) {
        self.address_bar.grab_focus();
    }

    pub fn go_back(&self) {
        if let Some(engine) = self.current_engine() {
            engine.go_back();
        }
    }

    pub fn go_forward(&self) {
        if let Some(engine) = self.current_engine() {
            engine.go_forward();
        }
    }

    pub fn reload(&self) {
        if let Some(engine) = self.current_engine() {
            engine.reload();
        }
    }

    pub fn toggle_bookmark(&self) {
        let Some(url) = self.current_engine().and_then(|engine| engine.uri()) else {
            return;
        };
        if url == "about:blank" {
            return;
        }
        if let Err(e) = bookmarks::toggle(&url) {
            log::error!("Failed to save bookmark: {e}");
        }
        self.show_bookmark_state(&url);
    }

    pub fn apply_theme(&self, dark: bool) {
        self.dark.set(dark);
        for tab in self.tabs.borrow().iter() {
            let engine = tab.webview.webview();
            tab.icon.update(&engine, dark);
            let url = engine.uri();
            engine.set_background_color(&page_color(url.as_deref().unwrap_or(""), dark));
        }
        self.bookmark_icon.queue_draw();

        if let Some(engine) = self.current_engine() {
            self.refresh_toolbar(&engine);
        }
    }
}
