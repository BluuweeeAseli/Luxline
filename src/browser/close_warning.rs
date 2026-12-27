use super::Browser;
use crate::storage::{config_file, write};
use gtk::prelude::*;

impl Browser {
    // True when the window may close
    pub fn confirm_close(&self) -> bool {
        let count = self.tabs.borrow().len();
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
        dialog.set_secondary_text(Some(&format!("{count} tabs will be closed.")));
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
        if accepted && check.is_active() {
            if let Err(e) = write(&config_file("no-close-warning"), "") {
                eprintln!("Failed to save setting: {e}");
            }
        }
        dialog.close();
        accepted
    }
}
