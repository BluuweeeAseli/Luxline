// A tab pulled out of the title bar is carried by a drag-and-drop. It gets its
// own window at once, and can be dropped on the title bar of any window of this
// program. (A window cannot follow the pointer: Wayland does not allow it)
use super::rules::TAB_SPACING;
use crate::browser::Browser;
use gtk::{gdk, glib, prelude::*};
use std::cell::RefCell;

const TAB_TARGET: &str = "application/x-luxline-tab";

// The tab being carried, and its picture
struct Carried {
    page: gtk::Widget,
    picture: Option<gtk::cairo::ImageSurface>,
}

thread_local! {
    static CARRIED: RefCell<Option<Carried>> = const { RefCell::new(None) };
}

fn targets() -> [gtk::TargetEntry; 1] {
    [gtk::TargetEntry::new(
        TAB_TARGET,
        gtk::TargetFlags::SAME_APP,
        0,
    )]
}

fn snapshot(widget: &gtk::Widget) -> Option<gtk::cairo::ImageSurface> {
    let surface = gtk::cairo::ImageSurface::create(
        gtk::cairo::Format::ARgb32,
        widget.allocated_width(),
        widget.allocated_height(),
    )
    .ok()?;
    let cr = gtk::cairo::Context::new(&surface).ok()?;
    widget.draw(&cr);
    drop(cr);
    Some(surface)
}

impl Browser {
    // Start and end of a carried tab, and dropping one on this window
    pub(in crate::browser) fn connect_tab_carry(&self, titlebar: &gtk::HeaderBar) {
        self.strip.connect_drag_begin(|_, context| {
            CARRIED.with(|c| {
                if let Some(picture) = c.borrow().as_ref().and_then(|c| c.picture.as_ref()) {
                    context.drag_set_icon_surface(picture);
                }
            });
        });
        // Dropped nowhere: the tab simply stays in its new window
        self.strip
            .connect_drag_failed(|_, _, _| glib::Propagation::Stop);
        self.strip.connect_drag_end(|_, _| {
            CARRIED.with(|c| c.take());
            glib::idle_add_local_once(Browser::close_empty_windows);
        });

        titlebar.drag_dest_set(gtk::DestDefaults::MOTION, &targets(), gdk::DragAction::MOVE);
        let window = self.window.clone();
        titlebar.connect_drag_drop(move |titlebar, context, x, y, time| {
            let page = CARRIED.with(|c| c.borrow().as_ref().map(|c| c.page.clone()));
            let target = Browser::all().into_iter().find(|b| b.window == window);
            let (Some(page), Some(target)) = (page, target) else {
                return false;
            };
            let source = target.owner(&page);
            let slot = target.drop_slot_at(titlebar.upcast_ref(), x, y, &page);
            source.move_tab(&page, &target, slot);
            context.drag_finish(true, false, time);
            true
        });
    }

    // Place in the group for a tab dropped at this point of the title bar
    fn drop_slot_at(&self, titlebar: &gtk::Widget, x: i32, y: i32, page: &gtk::Widget) -> usize {
        let source = self.owner(page);
        let pinned = source
            .index_of(page)
            .is_some_and(|i| source.tabs.borrow()[i].pinned);
        let (pinned_width, normal_width) = self.tab_widths();
        let (group, width) = if pinned {
            (&self.pinned_box, pinned_width)
        } else {
            (&self.normal_box, normal_width)
        };
        let from_left = titlebar
            .translate_coordinates(group, x, y)
            .map_or(0, |(x, _)| x);
        (from_left.max(0) as f64 / (width + TAB_SPACING) as f64).round() as usize
    }

    // Pick the tab up. `event` is the pointer movement that pulled it out
    pub(super) fn carry_tab(
        &self,
        page: &gtk::Widget,
        tab: &gtk::Widget,
        event: &gdk::Event,
        pointer: (f64, f64),
    ) {
        CARRIED.with(|c| {
            *c.borrow_mut() = Some(Carried {
                page: page.clone(),
                picture: snapshot(tab),
            })
        });
        let list = gtk::TargetList::new(&targets());
        let started = self.strip.drag_begin_with_coordinates(
            &list,
            gdk::DragAction::MOVE,
            1,
            Some(event),
            -1,
            -1,
        );
        if started.is_none() {
            CARRIED.with(|c| c.take());
        }
        // Once the event is handled, as this takes the tab out of the window
        let (browser, page) = (self.clone(), page.clone());
        glib::idle_add_local_once(move || {
            browser.move_to_new_window(&page);
            // Only X11 lets a program place its window; Wayland ignores this
            let target = browser.owner(&page);
            if target.window != browser.window {
                target
                    .window
                    .move_(pointer.0 as i32 - 120, pointer.1 as i32 - 20);
            }
        });
    }
}
