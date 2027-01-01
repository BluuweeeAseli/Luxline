use crate::data::storage::{config_file, data_file, write};
use std::{fs, io, path::Path};

pub fn set_color(hex: &str) -> io::Result<()> {
    write(&config_file("background"), hex)
}

pub fn set_image(source: &Path) -> io::Result<()> {
    write(&data_file("background-image"), fs::read(source)?)?;
    write(&config_file("background"), "image")
}

pub fn reset() -> io::Result<()> {
    write(&config_file("background"), "")
}

// Script that paints the empty page. An empty style means "follow the theme".
pub fn script() -> String {
    let saved = fs::read_to_string(config_file("background")).unwrap_or_default();
    let style = if saved.starts_with('#') {
        format!("height:100%;background:{}", saved.trim())
    } else if saved == "image" {
        match fs::read(data_file("background-image")) {
            Ok(bytes) => format!(
                "height:100%;background:url(data:image/png;base64,{}) center/cover no-repeat",
                gtk::glib::base64_encode(&bytes)
            ),
            Err(_) => String::new(),
        }
    } else {
        String::new()
    };
    format!("document.documentElement.style.cssText='{style}';")
}
