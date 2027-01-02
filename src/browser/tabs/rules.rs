// Decisions about tabs. No GTK here, so all of it can be unit tested

pub const TAB_HEIGHT: i32 = 32; // a pinned tab is this wide too, so it is square
pub const ICON_GAP: i32 = 10; // left edge and icon to title
pub const TAB_SPACING: i32 = 4;
// Space above and under a tab. The active one fills the space below it, to join
// the toolbar. `#titlebar` in base.css is TAB_HEIGHT + 2 * TAB_GAP high
pub const TAB_GAP: i32 = 6;
const MAX_TAB_WIDTH: i32 = 190;
const STRIP_RESERVE: i32 = 40; // room for the New Tab button
pub const SLEEP_AFTER_SECS: u64 = 10 * 60;

// Width of a pinned tab and of a normal tab
pub fn tab_widths(strip_width: i32, pinned: usize, normal: usize) -> (i32, i32) {
    let free = strip_width - STRIP_RESERVE - pinned as i32 * (TAB_HEIGHT + TAB_SPACING);
    let normal_width = free / (normal as i32).max(1) - TAB_SPACING;
    (TAB_HEIGHT, normal_width.clamp(TAB_HEIGHT, MAX_TAB_WIDTH))
}

// What is shown inside a tab of a given width
#[derive(Debug, PartialEq)]
pub struct TabLayout {
    pub centered: bool,
    pub title: bool,
    pub close_button: bool,
    pub icon: bool,
    pub margins: (i32, i32), // left, right
}

pub fn tab_layout(width: i32, pinned: bool, active: bool) -> TabLayout {
    let compact = width < 80;
    TabLayout {
        centered: compact,
        title: !compact,
        close_button: !pinned && (!compact || active),
        // A very narrow active tab only has room for the close button
        icon: pinned || !(active && width < 64),
        margins: match (compact, pinned) {
            (true, true) => (0, 0),
            (true, false) => (4, 4),
            (false, _) => (ICON_GAP, 8),
        },
    }
}

// Tabs that are gone for good when the window closes. Pinned tabs come back
// when this window is the one that saves them
pub fn tabs_lost(total: usize, pinned: usize, pinned_saved: bool) -> usize {
    if pinned_saved { total - pinned } else { total }
}

// Place in a group for a dragged tab whose left edge is at `left`. It takes a
// neighbour's place once it covers more than half of it. All tabs of a group are
// equally wide, so `pitch` is one tab with its space
pub fn drag_slot(left: f64, pitch: f64, count: usize) -> usize {
    let slot = (left.max(0.0) / pitch.max(1.0)).round();
    (slot as usize).min(count.saturating_sub(1))
}

// Tab to show after the one at `index` was closed; `remaining` must not be 0
pub fn next_after_close(index: usize, remaining: usize) -> usize {
    index.min(remaining - 1)
}

// Address to save for a pinned tab. `restored` is used until the page has loaded
pub fn pinned_address(current: Option<String>, restored: Option<&str>) -> Option<String> {
    current
        .filter(|url| !url.is_empty() && url != "about:blank")
        .or_else(|| restored.map(String::from))
}

// Websites must not open Luxline's own pages
pub fn page_may_open(url: &str, opener_url: &str) -> bool {
    !url.starts_with("luxline:") || opener_url.starts_with("luxline:")
}

pub struct SleepState {
    pub group: usize, // tabs that may share one page process
    pub sleeping: bool,
    pub current: bool,
    pub pinned: bool, // pinned tabs are often chats and players
    pub web_page: bool,
    pub loading: bool,
    pub playing_audio: bool,
    pub idle_secs: u64,
}

impl SleepState {
    fn can_sleep(&self) -> bool {
        self.sleeping
            || (!self.current
                && !self.pinned
                && self.web_page
                && !self.loading
                && !self.playing_audio
                && self.idle_secs >= SLEEP_AFTER_SECS)
    }
}

// Positions of the tabs to put to sleep now. Ending a shared process would also
// empty the other tabs of its group, so a group sleeps only when all of it can
pub fn tabs_to_sleep(tabs: &[SleepState]) -> Vec<usize> {
    let busy: std::collections::HashSet<usize> = tabs
        .iter()
        .filter(|tab| !tab.can_sleep())
        .map(|tab| tab.group)
        .collect();
    (0..tabs.len())
        .filter(|&i| !tabs[i].sleeping && !busy.contains(&tabs[i].group))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle(group: usize) -> SleepState {
        SleepState {
            group,
            sleeping: false,
            current: false,
            pinned: false,
            web_page: true,
            loading: false,
            playing_audio: false,
            idle_secs: SLEEP_AFTER_SECS,
        }
    }

    #[test]
    fn tabs_share_the_strip_within_limits() {
        assert_eq!(tab_widths(1000, 0, 1), (32, 190));
        assert_eq!(tab_widths(1000, 1, 10), (32, 88));
        assert_eq!(tab_widths(200, 0, 30), (32, 32));
    }

    #[test]
    fn narrow_tabs_hide_their_parts() {
        let wide = tab_layout(190, false, false);
        assert!(wide.title && wide.close_button && wide.icon);
        let narrow = tab_layout(40, false, true);
        assert!(!narrow.title && narrow.close_button && !narrow.icon);
        let pinned = tab_layout(TAB_HEIGHT, true, true);
        assert!(!pinned.close_button && pinned.icon);
        assert_eq!(pinned.margins, (0, 0));
    }

    #[test]
    fn saved_pinned_tabs_are_not_lost() {
        assert_eq!(tabs_lost(5, 2, true), 3);
        assert_eq!(tabs_lost(5, 2, false), 5);
    }

    #[test]
    fn a_dragged_tab_moves_past_the_half_of_its_neighbour() {
        assert_eq!(drag_slot(17.0, 36.0, 3), 0);
        assert_eq!(drag_slot(19.0, 36.0, 3), 1);
        assert_eq!(drag_slot(-50.0, 36.0, 3), 0);
        assert_eq!(drag_slot(900.0, 36.0, 3), 2);
    }

    #[test]
    fn closing_picks_the_neighbour() {
        assert_eq!(next_after_close(0, 2), 0);
        assert_eq!(next_after_close(2, 2), 1);
    }

    #[test]
    fn pinned_address_prefers_the_loaded_page() {
        let url = |u: &str| Some(u.to_string());
        assert_eq!(
            pinned_address(url("https://a/"), Some("x")),
            url("https://a/")
        );
        assert_eq!(pinned_address(url("about:blank"), Some("x")), url("x"));
        assert_eq!(pinned_address(None, None), None);
    }

    #[test]
    fn websites_cannot_open_internal_pages() {
        assert!(!page_may_open("luxline://history", "https://a/"));
        assert!(page_may_open("luxline://history", "luxline://settings"));
        assert!(page_may_open("https://b/", "https://a/"));
    }

    #[test]
    fn only_idle_background_tabs_sleep() {
        let tabs = [
            SleepState {
                current: true,
                ..idle(1)
            },
            SleepState {
                pinned: true,
                ..idle(2)
            },
            SleepState {
                playing_audio: true,
                ..idle(3)
            },
            SleepState {
                idle_secs: 5,
                ..idle(4)
            },
            SleepState {
                web_page: false,
                ..idle(5)
            },
            SleepState {
                loading: true,
                ..idle(6)
            },
            SleepState {
                sleeping: true,
                ..idle(7)
            },
            idle(8),
        ];
        assert_eq!(tabs_to_sleep(&tabs), vec![7]);
    }

    #[test]
    fn a_shared_process_sleeps_as_a_whole() {
        let active = SleepState {
            current: true,
            ..idle(1)
        };
        assert!(tabs_to_sleep(&[active, idle(1)]).is_empty());
        assert_eq!(tabs_to_sleep(&[idle(2), idle(2)]), vec![0, 1]);
    }
}
