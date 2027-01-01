use super::{panel, widgets::icon_button};
use crate::{data::storage::data_file, navigation::is_private};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    rc::Rc,
};
use webkit2gtk::DownloadExt;

const MAX_ROWS: usize = 8;
const OPEN_CLASS: &str = "downloads-open";
const HIDE_AFTER_SECS: u32 = 10 * 60; // hide the button after this long without downloads

#[derive(Clone)]
pub struct DownloadsPopup {
    pub button: gtk::Button,
    content: gtk::Box, // shown in the shared panel
    list: gtk::Box,
    active: Rc<Cell<u32>>,
    generation: Rc<Cell<u32>>,
}

#[derive(Clone)]
struct Row {
    name: gtk::Label,
    status: gtk::Label,
    progress: gtk::ProgressBar,
    cancel: gtk::Button,
    actions: gtk::Box,
    path: Rc<RefCell<PathBuf>>,
}

fn local_path(target: &str) -> PathBuf {
    glib::filename_from_uri(target).map_or_else(|_| PathBuf::from(target), |p| p.0)
}

fn open(path: Option<PathBuf>) {
    if let Some(uri) = path.and_then(|p| glib::filename_to_uri(p, None).ok())
        && let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
    {
        log::error!("Failed to open: {e}");
    }
}

impl Row {
    fn set_path(&self, path: PathBuf) {
        if let Some(name) = path.file_name() {
            self.name.set_text(&name.to_string_lossy());
        }
        *self.path.borrow_mut() = path;
    }

    fn done(&self) {
        let size = fs::metadata(&*self.path.borrow()).map(|m| m.len());
        match size {
            Ok(size) => {
                self.status
                    .set_text(&format!("{} • Done", glib::format_size(size)));
                self.actions.show();
            }
            Err(_) => self.status.set_text("Deleted"),
        }
        self.progress.hide();
        self.cancel.hide();
    }
}

impl DownloadsPopup {
    pub fn new() -> Self {
        let button = icon_button("folder-download-symbolic", "Downloads");
        button.show_all();
        button.hide();
        button.set_no_show_all(true);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let scroller = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_propagate_natural_height(true);
        scroller.set_max_content_height(360);
        scroller.set_size_request(320, -1);
        scroller.add(&list);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_widget_name("downloads-popup");
        content.add(&scroller);
        content.show_all();

        let popup = DownloadsPopup {
            button,
            content,
            list,
            active: Rc::default(),
            generation: Rc::default(),
        };
        let this = popup.clone();
        popup.button.connect_clicked(move |_| this.show());
        let this = popup.clone();
        popup.content.connect_unmap(move |_| this.schedule_hide());

        // Show earlier downloads too (not in private windows)
        if !is_private() {
            let saved = fs::read_to_string(data_file("downloads.tsv")).unwrap_or_default();
            let lines: Vec<&str> = saved.lines().collect();
            for line in lines.iter().skip(lines.len().saturating_sub(MAX_ROWS)) {
                if let Some(path) = line.splitn(3, '\t').nth(2) {
                    let row = popup.add_row();
                    row.set_path(path.into());
                    row.done();
                }
            }
        }
        popup
    }

    // Open the panel, or close it when it is already open
    fn show(&self) {
        // A row must not stay highlighted from the last time
        for row in self.list.children() {
            row.style_context().remove_class("hover");
        }
        panel::open(&self.button, &self.content, true, OPEN_CLASS);
    }

    // New row at the top of the list
    fn add_row(&self) -> Row {
        let name = gtk::Label::new(Some("Downloading…"));
        name.set_xalign(0.0);
        name.set_max_width_chars(24);
        name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        status.style_context().add_class("dim-label");
        let progress = gtk::ProgressBar::new();

        let info = gtk::Box::new(gtk::Orientation::Vertical, 2);
        info.add(&name);
        info.add(&status);
        info.add(&progress);

        let cancel = icon_button("process-stop-symbolic", "Cancel");
        cancel.set_valign(gtk::Align::Center);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        actions.set_valign(gtk::Align::Center);
        actions.style_context().add_class("actions");
        let path: Rc<RefCell<PathBuf>> = Rc::default();

        let folder = icon_button("folder-symbolic", "Show in folder");
        let p = path.clone();
        folder.connect_clicked(move |_| open(p.borrow().parent().map(PathBuf::from)));
        let launch = icon_button("document-open-symbolic", "Open file");
        let p = path.clone();
        launch.connect_clicked(move |_| open(Some(p.borrow().clone())));
        let trash = icon_button("user-trash-symbolic", "Move to trash");
        let (p, s) = (path.clone(), status.clone());
        trash.connect_clicked(move |_| {
            match gio::File::for_path(&*p.borrow()).trash(gio::Cancellable::NONE) {
                Ok(()) => s.set_text("Deleted"),
                Err(e) => log::error!("Failed to delete: {e}"),
            }
        });
        for button in [&folder, &launch, &trash] {
            actions.add(button);
        }

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        content.pack_start(
            &gtk::Image::from_icon_name(Some("text-x-generic-symbolic"), gtk::IconSize::Dnd),
            false,
            false,
            0,
        );
        content.pack_start(&info, true, true, 0);
        content.pack_end(&actions, false, false, 0);
        content.pack_end(&cancel, false, false, 0);

        // Hover is tracked per row: it stays right when a new row moves the others
        let root = gtk::EventBox::new();
        root.style_context().add_class("download-row");
        root.add_events(
            gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK,
        );
        root.connect_enter_notify_event(|row, _| {
            row.style_context().add_class("hover");
            glib::Propagation::Proceed
        });
        root.connect_leave_notify_event(|row, event| {
            // Inferior = the pointer moved onto a button inside the row
            if event.detail() != gtk::gdk::NotifyType::Inferior {
                row.style_context().remove_class("hover");
            }
            glib::Propagation::Proceed
        });
        content.set_border_width(6);
        root.add(&content);
        root.show_all();
        actions.hide();
        // Opening the panel calls show_all(): it must not bring these back
        progress.set_no_show_all(true);
        cancel.set_no_show_all(true);
        actions.set_no_show_all(true);
        self.list.add(&root);
        self.list.reorder_child(&root, 0);
        if let Some(oldest) = self.list.children().get(MAX_ROWS) {
            self.list.remove(oldest);
        }
        Row {
            name,
            status,
            progress,
            cancel,
            actions,
            path,
        }
    }

    pub fn track(&self, download: &webkit2gtk::Download) {
        let row = self.add_row();
        self.active.set(self.active.get() + 1);
        self.generation.set(self.generation.get() + 1); // cancels a pending hide
        self.button.show();
        let d = download.clone();
        row.cancel.connect_clicked(move |_| d.cancel());

        let r = row.clone();
        download.connect_received_data(move |d, _| {
            if let Some(target) = d.destination() {
                r.set_path(local_path(&target));
            }
            let fraction = d.estimated_progress();
            r.progress.set_fraction(fraction);
            r.status.set_text(&format!(
                "{} • {:.0}%",
                glib::format_size(d.received_data_length()),
                fraction * 100.0
            ));
        });

        let failed = Rc::new(Cell::new(false));
        let (r, flag) = (row.clone(), failed.clone());
        let canceled = Rc::new(Cell::new(false));
        let by_user = canceled.clone();
        download.connect_failed(move |_, error| {
            by_user.set(error.matches(webkit2gtk::DownloadError::CancelledByUser));
            flag.set(true);
            r.status.set_text("Failed or canceled");
            r.progress.hide();
            r.cancel.hide();
        });

        let this = self.clone();
        download.connect_finished(move |d| {
            if !failed.get() {
                if let Some(target) = d.destination() {
                    row.set_path(local_path(&target));
                }
                row.done();
            }
            this.active.set(this.active.get().saturating_sub(1));
            let wanted = crate::data::settings::get("show_downloads", "on") == "on";
            if wanted && !canceled.get() && !panel::is_open(OPEN_CLASS) {
                this.show();
            }
            this.schedule_hide();
        });
    }

    fn schedule_hide(&self) {
        let id = self.generation.get() + 1;
        self.generation.set(id);
        let this = self.clone();
        glib::timeout_add_seconds_local_once(HIDE_AFTER_SECS, move || {
            if this.generation.get() == id && this.active.get() == 0 && !panel::is_open(OPEN_CLASS)
            {
                this.button.hide();
            }
        });
    }
}
