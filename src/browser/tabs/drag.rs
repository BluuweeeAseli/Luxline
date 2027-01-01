// Dragging a tab to a new place. Pinned and normal tabs stay in their own group
use super::rules::{self, TAB_SPACING};
use crate::browser::Browser;
use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};

impl Browser {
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
        let dragging = Rc::new(Cell::new(false));

        let close = close_button.clone();
        let (clicker, clicked) = (self.clone(), page.clone());
        gesture.connect_drag_begin(move |gesture, x, y| {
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
            // A claimed press no longer reaches the click handler
            clicker.switch_to(clicked.upcast_ref());
        });

        let (browser, state, page) = (self.clone(), dragging.clone(), page.clone());
        gesture.connect_drag_update(move |gesture, offset_x, _| {
            // A small movement is still a click
            if !state.get() && offset_x.abs() < 8.0 {
                return;
            }
            state.set(true);
            // The position on screen, as the tab itself moves while dragged
            let pointer = gesture
                .last_event(gesture.current_sequence().as_ref())
                .and_then(|event| event.root_coords());
            if let (Some(tab), Some((x, _))) = (gesture.widget(), pointer) {
                tab.style_context().add_class("dragging");
                browser.drag_tab(page.upcast_ref(), x);
            }
        });

        gesture.connect_drag_end(move |gesture, _, _| {
            dragging.set(false);
            if let Some(tab) = gesture.widget() {
                tab.style_context().remove_class("dragging");
            }
        });

        // The gesture lives as long as the tab
        unsafe { button.set_data("tab-drag", gesture) };
    }

    // Move the tab to the place under the pointer, inside its own group
    fn drag_tab(&self, page: &gtk::Widget, pointer_x: f64) {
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
            let Some(window) = group.window() else {
                return;
            };
            let left = window.origin().1 + group.allocation().x();
            let x = pointer_x as i32 - left;
            let slot = rules::drop_slot(x, width + TAB_SPACING, count);
            let target = first + slot;
            if target == index {
                return;
            }
            let tab = tabs.remove(index);
            group.reorder_child(&tab.revealer, slot as i32);
            tabs.insert(target, tab);
            pinned
        };
        if pinned_moved {
            self.save_pinned(); // the saved order follows the screen
        }
        self.schedule_resize();
    }
}
