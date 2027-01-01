// The one popup under the toolbar: Shields, site information and downloads
use gtk::{glib, prelude::*};
use std::cell::{Cell, RefCell};

const DOWNLOADS: &str = "downloads-open";

thread_local! {
    static OVERLAY: RefCell<Option<gtk::Overlay>> = const { RefCell::new(None) };
    static OPEN: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static MENU: RefCell<Option<gtk::Menu>> = const { RefCell::new(None) };
    static CLICKS: RefCell<Option<gtk::GestureMultiPress>> = const { RefCell::new(None) };
    // Panel closed by a click, and the time of that click
    static DISMISSED: Cell<(&'static str, u32)> = const { Cell::new(("", 0)) };
}

struct Panel {
    class: &'static str, // also added to the widget that opened the panel
    anchor: gtk::Widget,
    backdrop: gtk::EventBox,
    card: gtk::Box,
}

pub fn init(window: &gtk::ApplicationWindow, overlay: &gtk::Overlay) {
    OVERLAY.with(|o| *o.borrow_mut() = Some(overlay.clone()));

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
    CLICKS.with(|c| *c.borrow_mut() = Some(clicks));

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
    let Some(overlay) = OVERLAY.with(|o| o.borrow().clone()) else {
        return;
    };
    let anchor = anchor.clone().upcast::<gtk::Widget>();

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.set_widget_name("site-info");
    card.add(content);
    let panel = gtk::EventBox::new();
    panel.add(&card);
    panel.set_valign(gtk::Align::Start);
    panel.connect_button_press_event(|_, _| glib::Propagation::Stop);

    let (x, _) = anchor
        .translate_coordinates(&overlay, 0, 0)
        .unwrap_or((0, 0));
    if right {
        panel.set_halign(gtk::Align::End);
        let end = overlay.allocated_width() - x - anchor.allocated_width();
        panel.set_margin_end(end.max(0));
    } else {
        panel.set_halign(gtk::Align::Start);
        panel.set_margin_start(x);
    }

    // Invisible layer: a click outside the panel closes it
    let backdrop = gtk::EventBox::new();
    backdrop.set_visible_window(false);
    backdrop.add(&panel);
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

    // Pages of a panel differ in size: redraw, or the old outline stays behind
    let page_area = overlay.clone();
    card.connect_size_allocate(move |_, _| page_area.queue_draw());

    overlay.add_overlay(&backdrop);
    backdrop.show_all();
    OPEN.with(|o| {
        *o.borrow_mut() = Some(Panel {
            class,
            anchor,
            backdrop,
            card,
        })
    });
}
