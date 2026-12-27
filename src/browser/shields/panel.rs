use super::{cookie_setting, host_of};
use crate::browser::Browser;
use crate::{
    navigation::is_private,
    settings,
    storage::{config_file, write},
};
use gtk::{glib, prelude::*};
use std::fs;
use webkit2gtk::{
    UserContentInjectedFrames, UserContentManagerExt, UserScript, UserScriptInjectionTime,
    WebViewExt,
};

// Basic protection: blurs the values that sites use to recognise a computer
const FINGERPRINT: &str = r#"
(() => {
  Object.defineProperty(Navigator.prototype, "hardwareConcurrency", { get: () => 4 });
  const read = CanvasRenderingContext2D.prototype.getImageData;
  CanvasRenderingContext2D.prototype.getImageData = function (...args) {
    const image = read.apply(this, args);
    for (let i = 0; i < image.data.length; i += 997 * 4) image.data[i] ^= 1;
    return image;
  };
  const get = WebGLRenderingContext.prototype.getParameter;
  WebGLRenderingContext.prototype.getParameter = function (name) {
    return name === 37445 || name === 37446 ? "Generic" : get.call(this, name);
  };
})();
"#;

thread_local! {
    static SCRIPT: UserScript = UserScript::new(
        FINGERPRINT,
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    );
}

// Per-site choices, one "host<TAB>0|1" per line
fn fingerprint_sites() -> Vec<String> {
    let text = fs::read_to_string(config_file("fingerprint-sites")).unwrap_or_default();
    text.lines().map(String::from).collect()
}

fn fingerprint_on(host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    fingerprint_sites()
        .iter()
        .find_map(|l| {
            l.split_once('\t')
                .filter(|(h, _)| *h == host)
                .map(|(_, v)| v == "1")
        })
        .unwrap_or_else(|| settings::get("fingerprint", "off") == "on")
}

fn combo(items: &[(&str, &str)], active: &str) -> gtk::ComboBoxText {
    let combo = gtk::ComboBoxText::new();
    for (id, text) in items {
        combo.append(Some(id), text);
    }
    combo.set_active_id(Some(active));
    combo
}

fn switch_row(text: &str, switch: &gtk::Switch) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    switch.set_valign(gtk::Align::Center);
    row.pack_start(&label, true, true, 0);
    row.pack_end(switch, false, false, 0);
    row
}

impl Browser {
    pub(super) fn apply_fingerprint(
        &self,
        manager: &webkit2gtk::UserContentManager,
        up: bool,
        host: &str,
    ) {
        SCRIPT.with(|script| {
            manager.remove_script(script);
            if up && fingerprint_on(host) {
                manager.add_script(script);
            }
        });
    }

    pub fn show_shields(&self) {
        let Some(engine) = self.current_engine() else {
            return;
        };
        let host = host_of(&Self::url_of(&engine));
        if host.is_empty() {
            return;
        }
        let site = self.site(&host);
        let refresh = {
            let (browser, engine) = (self.clone(), engine.clone());
            move || {
                browser.apply_shields(&engine);
                engine.reload();
            }
        };

        // Header: favicon, site name, status and main switch
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let favicon = engine
            .favicon()
            .and_then(|s| gtk::cairo::ImageSurface::try_from(s).ok())
            .and_then(|s| gtk::gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height()))
            .and_then(|p| p.scale_simple(32, 32, gtk::gdk_pixbuf::InterpType::Bilinear));
        header.add(&gtk::Image::from_pixbuf(favicon.as_ref()));
        let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let title = gtk::Label::new(None);
        title.set_markup(&format!(
            "<b><big>{}</big></b>",
            glib::markup_escape_text(&host)
        ));
        title.set_xalign(0.0);
        let state = |up: bool| {
            format!(
                "Shields <b>{}</b> for this site",
                if up { "up" } else { "down" }
            )
        };
        let status = gtk::Label::new(None);
        status.set_markup(&state(site.up));
        status.set_xalign(0.0);
        names.add(&title);
        names.add(&status);
        header.pack_start(&names, true, true, 0);
        let up = gtk::Switch::new();
        up.set_active(site.up);
        up.set_valign(gtk::Align::Center);
        header.pack_end(&up, false, false, 0);
        let (b, h, r) = (self.clone(), host.clone(), refresh.clone());
        up.connect_active_notify(move |s| {
            status.set_markup(&state(s.is_active()));
            b.set_site(&h, |site| site.up = s.is_active());
            r();
        });

        let count = gtk::Label::new(None);
        count.set_markup(&format!(
            "<span size='xx-large' weight='bold'>{}</span>  trackers and ads blocked",
            self.blocked_count()
        ));
        count.style_context().add_class("count-card");

        // Advanced options
        let mode = combo(
            &[
                ("standard", "Block trackers & ads"),
                ("aggressive", "Aggressively block trackers & ads"),
                ("allow", "Allow all trackers & ads"),
            ],
            &site.mode,
        );
        let (b, h, r) = (self.clone(), host.clone(), refresh.clone());
        mode.connect_changed(move |c| {
            if let Some(id) = c.active_id() {
                b.set_site(&h, |site| site.mode = id.to_string());
                r();
            }
        });

        let scripts = gtk::Switch::new();
        scripts.set_active(site.scripts_blocked);
        let (b, h, r) = (self.clone(), host.clone(), refresh.clone());
        scripts.connect_active_notify(move |s| {
            b.set_site(&h, |site| site.scripts_blocked = s.is_active());
            r();
        });

        let fingerprint = gtk::Switch::new();
        fingerprint.set_active(fingerprint_on(&host));
        let (h, r) = (host.clone(), refresh.clone());
        fingerprint.connect_active_notify(move |s| {
            let mut sites = fingerprint_sites();
            sites.retain(|l| l.split('\t').next() != Some(h.as_str()));
            sites.push(format!("{h}\t{}", s.is_active() as u8));
            if let Err(e) = write(&config_file("fingerprint-sites"), sites.join("\n")) {
                eprintln!("Failed to save setting: {e}");
            }
            r();
        });

        let cookies = combo(
            &[
                ("third", "Block third-party cookies"),
                ("none", "Block all cookies"),
                ("all", "Allow all cookies"),
            ],
            &cookie_setting(),
        );
        let r = refresh.clone();
        cookies.connect_changed(move |c| {
            if let Some(id) = c.active_id() {
                settings::set("cookies", &id);
                r();
            }
        });

        let advanced = gtk::Box::new(gtk::Orientation::Vertical, 10);
        advanced.set_margin_top(10);
        advanced.add(&mode);
        advanced.add(&switch_row("Block scripts", &scripts));
        advanced.add(&switch_row("Block fingerprinting (basic)", &fingerprint));
        advanced.add(&cookies);
        let options = gtk::Expander::new(Some("Advanced options"));
        options.add(&advanced);

        let filters = gtk::Button::with_label("Filter lists");
        let hint = gtk::Label::new(Some("If this site seems broken, try Shields down."));
        hint.style_context().add_class("dim-label");

        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.set_border_width(14);
        content.set_size_request(320, -1);
        content.add(&header);
        content.add(&count);
        content.add(&options);
        if !is_private() {
            content.add(&filters);
        }
        content.add(&hint);

        let popover = gtk::Popover::new(Some(&self.address_bar));
        popover.set_widget_name("site-info");
        popover.set_pointing_to(
            &self
                .address_bar
                .icon_area(gtk::EntryIconPosition::Secondary),
        );
        popover.set_position(gtk::PositionType::Bottom);
        popover.add(&content);
        let (b, p) = (self.clone(), popover.clone());
        filters.connect_clicked(move |_| {
            p.popdown();
            b.open_settings("filters");
        });
        // Keep the shield highlighted while the panel is open
        self.address_bar.style_context().add_class("shields-open");
        let entry = self.address_bar.clone();
        popover.connect_closed(move |popover| {
            entry.style_context().remove_class("shields-open");
            let popover = popover.clone();
            glib::idle_add_local_once(move || unsafe { popover.destroy() });
        });
        content.show_all();
        popover.popup();
    }
}
