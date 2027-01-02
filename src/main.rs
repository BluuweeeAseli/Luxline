mod app;
mod assets;
mod background;
mod browser;
mod data;
mod dns;
mod logger;
mod navigation;
mod search;
mod ui;
mod update;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Sandbox web pages. Set before GTK/WebKit start, while there is only one thread.
    // To turn it off for debugging: WEBKIT_FORCE_SANDBOX=0
    if std::env::var_os("WEBKIT_FORCE_SANDBOX").is_none() {
        // SAFETY: no other thread exists yet
        unsafe { std::env::set_var("WEBKIT_FORCE_SANDBOX", "1") };
    }
    // Use the desktop's own file dialog. Must be set before GTK starts.
    #[allow(unused_unsafe)]
    unsafe {
        std::env::set_var("GTK_USE_PORTAL", "1");
    }
    logger::init();
    app::run()
}
