use super::{Browser, pinned, tabs::rules};
use crate::data::storage::{config_file, write};
use gtk::prelude::*;

impl Browser {
    // True when the window may close
    pub fn confirm_close(&self) -> bool {
        let (total, pinned) = {
            let tabs = self.tabs.borrow();
            (tabs.len(), tabs.iter().filter(|t| t.pinned).count())
        };
        let saved = pinned::owns_list();
        let count = rules::tabs_lost(total, pinned, saved);
        if count < 2 || config_file("no-close-warning").exists() {
            return true;
        }
        let dialog = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Warning,
            gtk::ButtonsType::None,
            "Close all tabs?",
        );
        let kept = if saved && pinned > 0 {
            " Pinned tabs will be kept."
        } else {
            ""
        };
        dialog.set_secondary_text(Some(&format!("{count} tabs will be closed.{kept}")));
        dialog.set_size_request(420, -1); // lebar dialog
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.add_button("Close all", gtk::ResponseType::Accept);
        dialog.content_area().set_margin_top(20);
        let check = gtk::CheckButton::with_label("Don't ask me again");
        check.set_halign(gtk::Align::Center);
        dialog.content_area().add(&check);
        check.show();

        // No empty title area at the top
        dialog.set_titlebar(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));

        let accepted = dialog.run() == gtk::ResponseType::Accept;
        if accepted
            && check.is_active()
            && let Err(e) = write(&config_file("no-close-warning"), "")
        {
            log::error!("Failed to save setting: {e}");
        }
        dialog.close();
        accepted
    }
}
