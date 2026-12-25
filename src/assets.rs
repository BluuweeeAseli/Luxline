use gtk::prelude::*;

const TAB_ICON_DARK: &[u8] = include_bytes!("../assets/icons/tab/TabIconDark.png");
const TAB_ICON_LIGHT: &[u8] = include_bytes!("../assets/icons/tab/TabIconLight.png");

pub fn tab_icon(dark: bool) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    pixbuf(if dark { TAB_ICON_DARK } else { TAB_ICON_LIGHT })
}

// Decode an embedded image and resize it to 16x16
pub fn pixbuf(bytes: &[u8]) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader
        .pixbuf()?
        .scale_simple(16, 16, gtk::gdk_pixbuf::InterpType::Bilinear)
}
