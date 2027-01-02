// The rounded feet of the active tab, curving out into the toolbar. They lie
// outside the tab itself, which CSS cannot do, so the title bar draws them
use super::titlebar::TitleBar;
use gtk::{cairo, glib, prelude::*};
use std::f64::consts::{FRAC_PI_2, PI};

const RADIUS: f64 = 10.0; // same as the top corners in base.css

// The active tab button, if there is one
fn active_tab(groups: &[gtk::Box]) -> Option<gtk::Widget> {
    groups
        .iter()
        .flat_map(|group| group.children())
        .filter_map(|revealer| revealer.downcast::<gtk::Bin>().ok()?.child())
        .find(|tab| tab.style_context().has_class("active"))
}

// `x` is the side of the tab, `out` points away from it: -1 left, 1 right
fn foot(cr: &cairo::Context, x: f64, bottom: f64, out: f64) {
    let center = (x + out * RADIUS, bottom - RADIUS);
    cr.move_to(x, bottom - RADIUS);
    cr.line_to(x, bottom);
    cr.line_to(center.0, bottom);
    if out < 0.0 {
        cr.arc_negative(center.0, center.1, RADIUS, FRAC_PI_2, 0.0);
    } else {
        cr.arc(center.0, center.1, RADIUS, FRAC_PI_2, PI);
    }
    cr.close_path();
}

pub fn attach(titlebar: &TitleBar) {
    let groups = [titlebar.pinned_box.clone(), titlebar.normal_box.clone()];
    let scroller = titlebar.scroller.clone();
    titlebar.root.connect_local("draw", true, move |values| {
        let root = values[0].get::<gtk::Widget>().ok()?;
        let cr = values[1].get::<cairo::Context>().ok()?;
        let color = root.style_context().lookup_color("toolbar_bg");
        if let (Some(tab), Some(color)) = (active_tab(&groups), color)
            && let Some((x, y)) = tab.translate_coordinates(&root, 0, 0)
            && let Some((seen, _)) = tab.translate_coordinates(&scroller, 0, 0)
        {
            let width = tab.allocated_width();
            let bottom = (y + tab.allocated_height()) as f64;
            let _ = cr.save();
            cr.set_source_rgba(color.red(), color.green(), color.blue(), color.alpha());
            cr.new_path();
            // A side that is scrolled out of sight gets no foot
            if seen >= 0 {
                foot(&cr, x as f64, bottom, -1.0);
            }
            if seen + width <= scroller.allocated_width() {
                foot(&cr, (x + width) as f64, bottom, 1.0);
            }
            let _ = cr.fill();
            let _ = cr.restore();
        }
        Some(glib::value::ToValue::to_value(&false))
    });

    // The feet reach outside the tab, so the whole bar is redrawn when it moves
    for group in [&titlebar.pinned_box, &titlebar.normal_box] {
        let root = titlebar.root.clone();
        group.connect_size_allocate(move |_, _| root.queue_draw());
    }
    let root = titlebar.root.clone();
    titlebar
        .scroller
        .hadjustment()
        .connect_value_changed(move |_| root.queue_draw());
}
