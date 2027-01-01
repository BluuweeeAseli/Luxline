use gtk::{cairo, glib, prelude::*};
use std::f64::consts::PI;

// The web page is painted over the window's corners, so cut them out afterwards.
// The radius comes from the title bar, so it follows the user's GTK theme.
pub fn round_bottom(area: &gtk::Overlay, titlebar: &gtk::HeaderBar) {
    let titlebar = titlebar.clone();
    area.connect_local("draw", true, move |values| {
        let area = values[0].get::<gtk::Overlay>().ok()?;
        let cr = values[1].get::<cairo::Context>().ok()?;
        let radius = titlebar
            .style_context()
            .style_property_for_state("border-radius", titlebar.state_flags())
            .get::<i32>()
            .unwrap_or(0) as f64;
        if radius > 0.0 {
            let (w, h) = (
                area.allocated_width() as f64,
                area.allocated_height() as f64,
            );
            let _ = cr.save();
            cr.set_operator(cairo::Operator::Clear);
            cr.new_path();
            cr.move_to(0.0, h - radius);
            cr.line_to(0.0, h);
            cr.line_to(radius, h);
            cr.arc(radius, h - radius, radius, PI / 2.0, PI);
            cr.close_path();
            cr.move_to(w, h - radius);
            cr.line_to(w, h);
            cr.line_to(w - radius, h);
            cr.arc_negative(w - radius, h - radius, radius, PI / 2.0, 0.0);
            cr.close_path();
            let _ = cr.fill();
            let _ = cr.restore();
        }
        Some(glib::value::ToValue::to_value(&false))
    });
}
