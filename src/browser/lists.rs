use crate::{
    data::settings,
    data::storage::{data_file, write},
};
use std::{fs, time::Duration};
use webkit2gtk::{UserContentInjectedFrames, UserScript, UserScriptInjectionTime};

const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);

// (name, update address, copy built into the app; empty = downloaded when enabled)
pub(super) const LISTS: [(&str, &str, &str); 9] = [
    (
        "uprivacy",
        "https://ublockorigin.github.io/uAssets/filters/privacy.txt",
        "",
    ),
    (
        "peterlowe",
        "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&mimetype=plaintext",
        "",
    ),
    (
        "easylist",
        "https://easylist.to/easylist/easylist.txt",
        include_str!("../../assets/filters/easylist.txt"),
    ),
    (
        "easyprivacy",
        "https://easylist.to/easylist/easyprivacy.txt",
        include_str!("../../assets/filters/easyprivacy.txt"),
    ),
    (
        "ublock",
        "https://ublockorigin.github.io/uAssets/filters/filters.txt",
        include_str!("../../assets/filters/ublock.txt"),
    ),
    (
        "abpindo",
        "https://raw.githubusercontent.com/ABPindo/indonesianadblockrules/master/subscriptions/abpindo.txt",
        include_str!("../../assets/filters/abpindo.txt"),
    ),
    (
        "annoyance",
        "https://secure.fanboy.co.nz/fanboy-annoyance.txt",
        include_str!("../../assets/filters/annoyance.txt"),
    ),
    (
        "cookie",
        "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
        "",
    ),
    (
        "social",
        "https://easylist.to/easylist/fanboy-social.txt",
        "",
    ),
];

// (name, title, enabled by default)
pub(super) const TITLES: [(&str, &str, bool); 9] = [
    ("uprivacy", "uBlock Origin privacy filters", true),
    ("peterlowe", "Ad and tracking servers (Peter Lowe)", true),
    ("easylist", "Ad blocker (EasyList)", true),
    ("easyprivacy", "Tracker blocker (EasyPrivacy)", true),
    ("ublock", "uBlock Origin filters", true),
    ("abpindo", "Indonesian sites (ABPindo)", true),
    ("annoyance", "Annoying distractions blocker (Fanboy)", false),
    ("cookie", "Cookie notice blocker (Fanboy)", false),
    ("social", "Social media blocker (Fanboy)", false),
];

pub(super) fn enabled(name: &str) -> bool {
    let default = TITLES.iter().any(|t| t.0 == name && t.2);
    let default = if default { "on" } else { "off" };
    settings::get(&format!("list_{name}"), default) == "on"
}

// The downloaded copy if there is one, otherwise the built-in copy
pub(super) fn text(name: &str, built_in: &str) -> String {
    fs::read_to_string(data_file(&format!("list-{name}.txt"))).unwrap_or_else(|_| built_in.into())
}

pub(super) fn download(name: &str, url: &str) -> bool {
    let body = ureq::get(url)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_to_string().ok());
    // Do not accept error pages
    match body {
        Some(body) if body.starts_with('!') || body.starts_with('[') => {
            write(&data_file(&format!("list-{name}.txt")), body).is_ok()
        }
        _ => {
            log::warn!("Failed to update filter list: {name}");
            false
        }
    }
}

// New versions are used the next time Luxline starts
pub(super) fn update_in_background() {
    std::thread::spawn(|| {
        for (name, url, built_in) in LISTS {
            let fresh = fs::metadata(data_file(&format!("list-{name}.txt")))
                .and_then(|m| m.modified())
                .is_ok_and(|time| time.elapsed().is_ok_and(|age| age < MAX_AGE));
            if !fresh && (enabled(name) || !built_in.is_empty()) {
                download(name, url);
            }
        }
    });
}

const YOUTUBE: &str = r#"
(() => {
  const KEYS = ["adPlacements", "adSlots", "playerAds", "adBreakHeartbeatParams"];
  const prune = data => {
    if (data && typeof data === "object") {
      for (const target of [data, data.playerResponse]) {
        if (target) for (const key of KEYS) delete target[key];
      }
    }
    return data;
  };
  const parse = JSON.parse;
  JSON.parse = function (...args) { return prune(parse.apply(this, args)); };
  const json = Response.prototype.json;
  Response.prototype.json = function () { return json.call(this).then(prune); };
  let initial;
  Object.defineProperty(window, "ytInitialPlayerResponse", {
    configurable: true,
    get: () => initial,
    set: value => { initial = prune(value); }
  });
  // Fallback: hurry through an ad that still plays
  let hurried = null;
  setInterval(() => {
    const video = document.querySelector(".ad-showing video");
    if (video) {
      hurried = hurried || { video, muted: video.muted };
      video.muted = true;
      video.playbackRate = 16;
      if (isFinite(video.duration)) video.currentTime = video.duration;
    } else if (hurried) {
      hurried.video.muted = hurried.muted;
      hurried.video.playbackRate = 1;
      hurried = null;
    }
    document.querySelector(
      ".ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern")?.click();
  }, 100);
})();
"#;

pub(super) fn youtube_script() -> UserScript {
    UserScript::new(
        YOUTUBE,
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::Start,
        &["*://*.youtube.com/*"],
        &[],
    )
}
