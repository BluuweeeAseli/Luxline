mod app;
mod assets;
mod background;
mod bookmarks;
mod browser;
mod navigation;
mod search;
mod storage;
mod ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}