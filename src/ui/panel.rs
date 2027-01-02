// The one popup under the toolbar: Shields, site information and downloads
use gtk::{glib, prelude::*};
use std::cell::{Cell, RefCell};

const DOWNLOADS: &str = "downloads-open";

// What each window needs: where to draw, and its click watcher
struct Host {
    window: gtk::Window,
    overlay: gtk::Overlay,
    _clicks: gtk::GestureMultiPress, // stops working when dropped
}

thread_local! {
    static HOSTS: RefCell<Vec<Host>> = const { RefCell::new(Vec::new()) };
    static OPEN: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static MENU: RefCell<Option<gtk::Menu>> = const { RefCell::new(None) };
    // Panel closed by a click, and the time of that click
    static DISMISSED: Cell<(&'static str, u32)> = const { Cell::new(("", 0)) };
}

struct Panel {
    class: &'static str, // also added to the widget that opened the panel
    anchor: gtk::Widget,
    backdrop: gtk::EventBox,
    card: gtk::Box,
    side: gtk::Box, // holds the card of a submenu
}

pub fn init(window: &gtk::ApplicationWindow, overlay: &gtk::Overlay) {
    // Capture phase: sees every click in the window before the widgets do,
    // including clicks on the title bar and the toolbar
    let clicks = gtk::GestureMultiPress::new(window);
    clicks.set_button(0); // any mouse button
    clicks.set_propagation_phase(gtk::PropagationPhase::Capture);
    clicks.connect_pressed(|gesture, _, _, _| {
        let sequence = gesture.current_sequence();
        let target = gesture
            .last_event(sequence.as_ref())
            .and_then(|mut event| gtk::event_widget(&mut event));
        close_menu();
        if let Some(target) = target {
            blur_page(gesture, &target);
            clicked(&target);
        }
    });
    HOSTS.with(|h| {
        h.borrow_mut().push(Host {
            window: window.clone().upcast(),
            overlay: overlay.clone(),
            _clicks: clicks,
        })
    });
    window.connect_destroy(|closed| {
        close();
        let closed: &gtk::Window = closed.upcast_ref();
        // Dropped after the list is free again
        let _gone = HOSTS.with(|h| {
            let mut hosts = h.borrow_mut();
            let index = hosts.iter().position(|host| &host.window == closed);
            index.map(|i| hosts.remove(i))
        });
    });

    // Another window took the focus
    // An open menu (or drop-down) also takes the focus and holds a grab:
    // that is not the user leaving the window
    window.connect_is_active_notify(|window| {
        if !window.is_active() && gtk::grab_get_current().is_none() {
            close();
        }
    });
}

// Clicks on the toolbar do not move the focus by themselves. Without this a
// drop-down inside the page (as in Settings) stays open under a toolbar popup
fn blur_page(gesture: &gtk::GestureMultiPress, target: &gtk::Widget) {
    let Some(window) = gesture
        .widget()
        .and_then(|w| w.downcast::<gtk::Window>().ok())
    else {
        return;
    };
    let page_focused = window
        .focused_widget()
        .is_some_and(|w| w.is::<webkit2gtk::WebView>());
    if page_focused && !target.is::<webkit2gtk::WebView>() {
        window.set_focus(None::<&gtk::Widget>);
    }
}

fn inside(widget: &gtk::Widget, area: &gtk::Widget) -> bool {
    widget == area || widget.is_ancestor(area)
}

fn clicked(target: &gtk::Widget) {
    let dismissed = OPEN.with(|o| {
        let open = o.borrow();
        let panel = open.as_ref()?;
        // The backdrop handles its own clicks. A button that opened the panel
        // closes it itself; the address bar has other things to click
        let own_button = panel.anchor.is::<gtk::Button>() && inside(target, &panel.anchor);
        let backdrop = inside(target, panel.backdrop.upcast_ref());
        (!own_button && !backdrop).then_some(panel.class)
    });
    if let Some(class) = dismissed {
        DISMISSED.with(|d| d.set((class, gtk::current_event_time())));
        close();
    }
}

// Menus close the same way, even where the system gives them no grab
pub fn track_menu(menu: &gtk::Menu) {
    close();
    MENU.with(|m| *m.borrow_mut() = Some(menu.clone()));
}

fn close_menu() {
    if let Some(menu) = MENU.with(|m| m.borrow_mut().take()) {
        menu.popdown();
    }
}

pub fn close() {
    let Some(panel) = OPEN.with(|o| o.borrow_mut().take()) else {
        return;
    };
    // The download list is reused, so take it out before destroying the panel
    for child in panel.card.children() {
        if child.widget_name() == "downloads-popup" {
            panel.card.remove(&child);
        }
    }
    unsafe { panel.backdrop.destroy() }
}

// A new page makes page information outdated, but downloads stay visible
pub fn close_for_tab_switch() {
    if !is_open(DOWNLOADS) {
        close();
    }
}

pub fn is_open(class: &str) -> bool {
    OPEN.with(|o| o.borrow().as_ref().is_some_and(|p| p.class == class))
}

// Panel below the toolbar, aligned with the left or right edge of `anchor`
pub fn open(anchor: &impl IsA<gtk::Widget>, content: &gtk::Box, right: bool, class: &'static str) {
    // A second click on the icon closes the panel. If the click that closed it
    // is the one opening it again, leave it closed
    let same = is_open(class)
        || DISMISSED.with(|d| d.get()) == (class, gtk::current_event_time())
            && gtk::current_event_time() != 0;
    close();
    close_menu();
    if same {
        return;
    }
    let anchor = anchor.clone().upcast::<gtk::Widget>();
    let top = anchor.toplevel();
    let overlay = HOSTS.with(|h| {
        h.borrow()
            .iter()
            .find(|host| top.as_ref() == Some(host.window.upcast_ref()))
            .map(|host| host.overlay.clone())
    });
    let Some(overlay) = overlay else {
        return;
    };

    let (panel, card) = card_of(content);
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.set_valign(gtk::Align::Start);
    // The panel and, to its left, room for a submenu. The row itself takes no
    // clicks, so the empty parts still close the panel
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.set_valign(gtk::Align::Start);
    row.pack_start(&side, false, false, 0);
    row.pack_start(&panel, false, false, 0);

    let (x, _) = anchor
        .translate_coordinates(&overlay, 0, 0)
        .unwrap_or((0, 0));
    if right {
        row.set_halign(gtk::Align::End);
        let end = overlay.allocated_width() - x - anchor.allocated_width();
        row.set_margin_end(end.max(0));
    } else {
        row.set_halign(gtk::Align::Start);
        row.set_margin_start(x);
    }

    // Invisible layer: a click outside the panel closes it
    let backdrop = gtk::EventBox::new();
    backdrop.set_visible_window(false);
    backdrop.add(&row);
    backdrop.connect_button_press_event(|_, _| {
        glib::idle_add_local_once(close);
        glib::Propagation::Stop
    });

    let window = anchor.toplevel();
    let escape = window.as_ref().map(|window| {
        window.connect_local("key-press-event", false, |values| {
            let event = values[1].get::<gtk::gdk::Event>().ok();
            let pressed = event.and_then(|e| e.keyval());
            let handled = pressed == Some(*gtk::gdk::keys::constants::Escape);
            if handled {
                glib::idle_add_local_once(close);
            }
            Some(handled.to_value())
        })
    });
    let escape = RefCell::new(escape);
    let owner = anchor.clone();
    owner.style_context().add_class(class);
    backdrop.connect_destroy(move |_| {
        owner.style_context().remove_class(class);
        if let (Some(window), Some(id)) = (window.as_ref(), escape.borrow_mut().take()) {
            window.disconnect(id);
        }
    });

    overlay.add_overlay(&backdrop);
    backdrop.show_all();
    OPEN.with(|o| {
        *o.borrow_mut() = Some(Panel {
            class,
            anchor,
            backdrop,
            card,
            side,
        })
    });
}

// A panel-styled card around `content`, which takes the clicks made on it
fn card_of(content: &gtk::Box) -> (gtk::EventBox, gtk::Box) {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.set_widget_name("site-info");
    card.add(content);
    let holder = gtk::EventBox::new();
    holder.set_valign(gtk::Align::Start);
    holder.add(&card);
    holder.connect_button_press_event(|_, _| glib::Propagation::Stop);
    // Pages of a panel differ in size: redraw, or the old outline stays behind
    card.connect_size_allocate(|card, _| {
        if let Some(window) = card.toplevel() {
            window.queue_draw();
        }
    });
    (holder, card)
}

// Show `content` beside the open panel, `top` pixels down; None removes it
pub fn show_side(content: Option<&gtk::Box>, top: i32) {
    let Some(side) = OPEN.with(|o| o.borrow().as_ref().map(|p| p.side.clone())) else {
        return;
    };
    for child in side.children() {
        // SAFETY: nothing else holds on to the old submenu
        unsafe { child.destroy() }
    }
    if let Some(content) = content {
        let (holder, _) = card_of(content);
        side.add(&holder);
        holder.show_all();
        // A long submenu moves up to stay inside the window
        let room = side
            .ancestor(gtk::EventBox::static_type())
            .map_or(0, |backdrop| backdrop.allocated_height());
        let (_, height) = holder.preferred_height();
        side.set_margin_top(top.min(room - height).max(0));
        side.show();
    }
}
