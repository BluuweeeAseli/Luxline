mod app;
mod assets;
mod background;
mod bookmarks;
mod browser;
mod history;
mod navigation;
mod search;
mod settings;
mod storage;
mod ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use the desktop's own file dialog. Must be set before GTK starts.
    #[allow(unused_unsafe)]
    unsafe {
        std::env::set_var("GTK_USE_PORTAL", "1");
    }
    app::run()
}
