// Dragging a tab: it follows the pointer and its neighbours slide out of the
// way. Pulled out of the title bar, it is handed to `carry`. Pinned and normal
// tabs stay in their own group
use super::rules::{self, TAB_SPACING};
use crate::browser::Browser;
use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

const START_DISTANCE: f64 = 8.0; // a smaller movement is still a click
const OUTSIDE: f64 = 10.0; // this far above or below a tab is out of the title bar
const FRAME: Duration = Duration::from_millis(15);

// How far each tab is drawn from its real place
#[derive(Default)]
pub(in crate::browser) struct Slide {
    offsets: RefCell<HashMap<usize, f64>>, // by the address of the tab widget
    held: Cell<Option<usize>>,             // the tab under the pointer
    ticking: Cell<bool>,
}

impl Slide {
    // A tab that left the window
    pub(super) fn forget(&self, tab: &gtk::Revealer) {
        self.offsets.borrow_mut().remove(&key(tab));
        self.held.set(None);
    }
}

fn key(widget: &impl IsA<gtk::Widget>) -> usize {
    widget.upcast_ref::<gtk::Widget>().as_ptr() as usize
}

// Where one drag started
#[derive(Clone, Copy)]
struct Drag {
    pointer: (f64, f64),
    slot: usize,
    moving: bool,
}

// Position of the pointer on screen, as the tab itself moves while dragged
fn pointer_of(gesture: &gtk::GestureDrag) -> Option<(f64, f64)> {
    gesture
        .last_event(gesture.current_sequence().as_ref())
        .and_then(|event| event.root_coords())
}

impl Browser {
    // Draw the tabs of this group where the drag wants them
    pub(in crate::browser) fn connect_slide(&self, group: &gtk::Box) {
        let slide = self.slide.clone();
        group.connect_size_allocate(move |group, _| {
            let offsets = slide.offsets.borrow();
            for child in group.children() {
                if let Some(offset) = offsets.get(&key(&child)) {
                    let place = child.allocation();
                    let x = place.x() + offset.round() as i32;
                    let moved = gtk::Allocation::new(x, place.y(), place.width(), place.height());
                    child.size_allocate(&moved);
                }
            }
        });
    }

    fn redraw_tabs(&self) {
        self.pinned_box.queue_resize();
        self.normal_box.queue_resize();
    }

    // Let every tab that is not held glide back to its real place
    fn settle(&self) {
        if self.slide.ticking.replace(true) {
            return;
        }
        let browser = self.clone();
        glib::timeout_add_local(FRAME, move || {
            let slide = &browser.slide;
            let moving = {
                let mut offsets = slide.offsets.borrow_mut();
                let held = slide.held.get();
                for (tab, offset) in offsets.iter_mut() {
                    if Some(*tab) != held {
                        *offset *= 0.72;
                    }
                }
                offsets.retain(|tab, offset| Some(*tab) == held || offset.abs() >= 1.0);
                offsets.keys().any(|tab| Some(*tab) != held)
            };
            browser.redraw_tabs();
            if moving {
                return glib::ControlFlow::Continue;
            }
            slide.ticking.set(false);
            glib::ControlFlow::Break
        });
    }

    pub(super) fn connect_tab_drag(
        &self,
        button: &gtk::EventBox,
        close_button: &gtk::Button,
        page: &gtk::Box,
    ) {
        // A gesture, not plain signals: only a claimed gesture stops the title
        // bar from moving the whole window
        let gesture = gtk::GestureDrag::new(button);
        gesture.set_button(1);
        gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
        let state: Rc<Cell<Option<Drag>>> = Rc::default();

        let close = close_button.clone();
        let (first, held_page, drag) = (self.clone(), page.clone(), state.clone());
        gesture.connect_drag_begin(move |gesture, x, y| {
            drag.set(None);
            let on_close = gesture.widget().is_some_and(|tab| {
                let point = tab.translate_coordinates(&close, x as i32, y as i32);
                close.is_visible()
                    && point.is_some_and(|(x, y)| {
                        (0..close.allocated_width()).contains(&x)
                            && (0..close.allocated_height()).contains(&y)
                    })
            });
            // The close button keeps its own click
            if on_close {
                gesture.set_state(gtk::EventSequenceState::Denied);
                return;
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            let browser = first.owner(&held_page);
            // A claimed press no longer reaches the click handler
            browser.switch_to(held_page.upcast_ref());
            let slot = browser.slot_of(held_page.upcast_ref());
            if let (Some(pointer), Some(slot)) = (pointer_of(gesture), slot) {
                drag.set(Some(Drag {
                    pointer,
                    slot,
                    moving: false,
                }));
            }
        });

        let (first, held_page, drag) = (self.clone(), page.clone(), state.clone());
        gesture.connect_drag_update(move |gesture, _, offset_y| {
            let (Some(mut now), Some((x, y))) = (drag.get(), pointer_of(gesture)) else {
                return;
            };
            let (dx, dy) = (x - now.pointer.0, y - now.pointer.1);
            if !now.moving && dx.abs().max(dy.abs()) < START_DISTANCE {
                return;
            }
            now.moving = true;
            drag.set(Some(now));
            let (Some(tab), Some((_, start_y))) = (gesture.widget(), gesture.start_point()) else {
                return;
            };
            let browser = first.owner(&held_page);
            // Tabs never move up or down, so this is the height within the tab
            let height = start_y + offset_y;
            let outside = height < -OUTSIDE || height > tab.allocated_height() as f64 + OUTSIDE;
            let event = gesture.last_event(gesture.current_sequence().as_ref());
            if let Some(event) = event.filter(|_| outside) {
                drag.set(None);
                tab.style_context().remove_class("dragging");
                browser.slide.held.set(None);
                browser.settle();
                browser.carry_tab(held_page.upcast_ref(), &tab, &event, (x, y));
                gesture.set_state(gtk::EventSequenceState::Denied);
                return;
            }
            tab.style_context().add_class("dragging");
            browser.drag_tab(held_page.upcast_ref(), now.slot, dx);
        });

        let (first, held_page) = (self.clone(), page.clone());
        gesture.connect_drag_end(move |gesture, _, _| {
            state.set(None);
            if let Some(tab) = gesture.widget() {
                tab.style_context().remove_class("dragging");
            }
            let browser = first.owner(&held_page);
            browser.slide.held.set(None);
            browser.settle();
        });

        // The gesture lives as long as the tab
        unsafe { button.set_data("tab-drag", gesture) };
    }

    // Place of a tab inside its group
    fn slot_of(&self, page: &gtk::Widget) -> Option<usize> {
        let index = self.index_of(page)?;
        let tabs = self.tabs.borrow();
        let before = if tabs[index].pinned {
            0
        } else {
            tabs.iter().filter(|t| t.pinned).count()
        };
        Some(index - before)
    }

    // Move the held tab `dx` away from where it started. A neighbour gives way
    // as soon as the held tab covers more than half of it
    fn drag_tab(&self, page: &gtk::Widget, start: usize, dx: f64) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        let (pinned_width, normal_width) = self.tab_widths();
        let pinned_moved = {
            let mut tabs = self.tabs.borrow_mut();
            let pinned = tabs[index].pinned;
            let pinned_count = tabs.iter().filter(|t| t.pinned).count();
            let (first, count, width, group) = if pinned {
                (0, pinned_count, pinned_width, &self.pinned_box)
            } else {
                let count = tabs.len() - pinned_count;
                (pinned_count, count, normal_width, &self.normal_box)
            };
            let pitch = (width + TAB_SPACING) as f64;
            let last = count.saturating_sub(1) as f64;
            let left = (start as f64 * pitch + dx).clamp(0.0, last * pitch);
            let slot = rules::drag_slot(left, pitch, count);
            let target = first + slot;
            let held = key(&tabs[index].revealer);
            let moved = target != index;
            if moved {
                // The tabs that are passed jump one place; draw them where they
                // were and let them glide
                let mut offsets = self.slide.offsets.borrow_mut();
                let (range, jump) = if target > index {
                    (index + 1..target + 1, pitch)
                } else {
                    (target..index, -pitch)
                };
                for passed in range {
                    *offsets.entry(key(&tabs[passed].revealer)).or_default() += jump;
                }
                let tab = tabs.remove(index);
                group.reorder_child(&tab.revealer, slot as i32);
                tabs.insert(target, tab);
            }
            self.slide.held.set(Some(held));
            let offset = left - slot as f64 * pitch;
            self.slide.offsets.borrow_mut().insert(held, offset);
            // Drawn above the tabs it passes over
            if let Some(window) = tabs[target].revealer.window() {
                window.raise();
            }
            moved && pinned
        };
        if pinned_moved {
            self.save_pinned(); // the saved order follows the screen
        }
        self.redraw_tabs();
        self.settle();
    }
}
