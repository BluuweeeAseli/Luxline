// What Shields should do on a site. No GTK here, so all of it can be unit tested
use std::collections::HashMap;

#[derive(Clone)]
pub(super) struct Site {
    pub up: bool,
    pub mode: String, // "standard", "aggressive" or "allow"
    pub scripts_blocked: bool,
}

impl Site {
    // Trackers and ads are blocked on this site
    pub fn blocking(&self) -> bool {
        self.up && self.mode != "allow"
    }

    // An empty host is one of Luxline's own pages, where scripts always run
    pub fn blocks_scripts(&self, host: &str) -> bool {
        !host.is_empty() && self.up && self.scripts_blocked
    }

    // Whether a compiled filter list is used here
    pub fn uses_list(&self, name: &str, enabled: bool) -> bool {
        self.blocking() && (enabled || (name == "annoyance" && self.mode == "aggressive"))
    }
}

// shields.tsv: host, up, mode, block scripts; one site per line
pub(super) fn parse_sites(text: &str) -> HashMap<String, Site> {
    text.lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            let [host, up, mode, scripts] = p[..] else {
                return None;
            };
            let site = Site {
                up: up == "1",
                mode: mode.into(),
                scripts_blocked: scripts == "1",
            };
            Some((host.to_string(), site))
        })
        .collect()
}

pub(super) fn format_sites(sites: &HashMap<String, Site>) -> String {
    sites
        .iter()
        .map(|(h, s)| {
            format!(
                "{h}\t{}\t{}\t{}\n",
                s.up as u8, s.mode, s.scripts_blocked as u8
            )
        })
        .collect()
}

// fingerprint-sites: host and 0 or 1. Returns None for a site without a choice
pub(super) fn fingerprint_choice(text: &str, host: &str) -> Option<bool> {
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(h, _)| *h == host)
        .map(|(_, on)| on == "1")
}

pub(super) fn with_fingerprint_choice(text: &str, host: &str, on: bool) -> String {
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|line| line.split('\t').next() != Some(host))
        .collect();
    let new = format!("{host}\t{}", on as u8);
    lines.push(&new);
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(up: bool, mode: &str, scripts_blocked: bool) -> Site {
        Site {
            up,
            mode: mode.into(),
            scripts_blocked,
        }
    }

    #[test]
    fn shields_down_turns_blocking_off() {
        let off = site(false, "aggressive", true);
        assert!(!off.blocking() && !off.blocks_scripts("a.test"));
        assert!(!off.uses_list("ads", true));
    }

    #[test]
    fn modes_choose_the_lists() {
        assert!(!site(true, "allow", false).uses_list("ads", true));
        assert!(site(true, "standard", false).uses_list("ads", true));
        assert!(!site(true, "standard", false).uses_list("annoyance", false));
        assert!(site(true, "aggressive", false).uses_list("annoyance", false));
    }

    #[test]
    fn internal_pages_keep_scripts() {
        let strict = site(true, "standard", true);
        assert!(strict.blocks_scripts("a.test"));
        assert!(!strict.blocks_scripts(""));
    }

    #[test]
    fn sites_survive_saving() {
        let sites = parse_sites("a.test\t0\tallow\t1\nbroken line\n");
        assert_eq!(sites.len(), 1);
        assert_eq!(format_sites(&sites), "a.test\t0\tallow\t1\n");
    }

    #[test]
    fn fingerprint_choice_is_replaced() {
        let text = with_fingerprint_choice("a.test\t1\nb.test\t0", "a.test", false);
        assert_eq!(fingerprint_choice(&text, "a.test"), Some(false));
        assert_eq!(fingerprint_choice(&text, "b.test"), Some(false));
        assert_eq!(fingerprint_choice(&text, "c.test"), None);
        assert_eq!(text.lines().count(), 2);
    }
}
