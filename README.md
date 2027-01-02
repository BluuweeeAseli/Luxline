<p align="center">
  <img src="assets/icon.svg" width="128" alt="Luxline icon">
</p>

<h1 align="center">Luxline</h1>

<p align="center">A lightweight web browser for Linux, built with Rust.</p>

<p align="center"><b>English</b> | <a href="README.id.md">Bahasa Indonesia</a></p>

| Light | Dark |
| :---: | :---: |
| <img src="screenshots/luxline-light.png" alt="Luxline in the light theme"> | <img src="screenshots/luxline-dark.png" alt="Luxline in the dark theme"> |

## Features

- **Tabs**: drag to reorder, pull a tab out into its own window without reloading it and drag it back, pin (pinned tabs come back after a restart), duplicate, mute, reopen closed tabs
- **Performance** (both off by default): sleep tabs not used for 10 minutes to free memory, and load pinned tabs only when opened
- **Address bar**: suggestions from bookmarks and history, 7 search engines, with a separate choice for private windows
- **Shields**: ad and tracker blocking with per-site controls, filter lists, and canvas fingerprinting protection
- **HTTPS-only mode** (on by default): warns before opening an insecure site, and never continues past a bad certificate
- **Secure DNS** (DNS-over-HTTPS): Cloudflare, Google, CleanBrowsing, NextDNS, OpenDNS, or a custom provider
- **Sandboxed web pages**
- **History, bookmarks, and downloads** with download progress, and an option to show downloads when they are done
- **Private window** that keeps no history
- **Site information**: connection and certificate details, delete cookies and site data, and site settings
- **Main menu** with side submenus, and a narrow layout for small windows
- **Update reminder**: a red dot on the menu when a newer release is on GitHub. Nothing is downloaded or installed
- **Personalization**: light and dark theme, rounded corners that follow your GTK theme, custom New Tab background
- **Settings page** for Shields, privacy and security, search engines, performance, and downloads

Shields is basic: some ads, including video ads, may still appear.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| <kbd>Ctrl</kbd> + <kbd>T</kbd> | New tab |
| <kbd>Ctrl</kbd> + <kbd>W</kbd> | Close tab |
| <kbd>Ctrl</kbd> + <kbd>L</kbd> | Focus address bar |
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Bookmark this page |
| <kbd>Ctrl</kbd> + <kbd>N</kbd> | New window |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>N</kbd> | New private window |
| <kbd>Ctrl</kbd> + <kbd>H</kbd> | History |
| <kbd>Ctrl</kbd> + <kbd>J</kbd> | Downloads |
| <kbd>Esc</kbd> | Restore the current URL |

## Installation

Download a package from [Releases](https://github.com/BluuweeeAseli/Luxline/releases).
All packages, including the AppImage, need GTK 3 and WebKitGTK 4.1 (version 2.40 or newer) on your system.

```bash
# Debian, Ubuntu
sudo apt install ./luxline_*.deb

# Fedora
sudo dnf install ./luxline-*.rpm

# Arch and others
sudo tar --zstd -xf luxline-*.tar.zst -C / --no-same-owner

# AppImage
chmod +x Luxline-x86_64.AppImage
./Luxline-x86_64.AppImage
```

## Build from source

You need a recent Rust toolchain and the GTK 3 and WebKitGTK 4.1 (2.40 or newer) development packages.

```bash
git clone https://github.com/BluuweeeAseli/Luxline.git
cd Luxline
cargo run --release
```

## Privacy

To show the update reminder, Luxline asks the GitHub API for the latest release, at most once a day. GitHub sees your IP address, as with any website. Private windows do not check.

## Troubleshooting

Errors are written to `~/.local/share/luxline/luxline.log`. For more detail, start Luxline with `LUXLINE_LOG=debug luxline`. Private windows write nothing to this file.

## Filter lists

Luxline uses EasyList, EasyPrivacy, and Fanboy's lists (https://easylist.to),
uBlock Origin filters (https://github.com/uBlockOrigin/uAssets), and
ABPindo (https://github.com/ABPindo/indonesianadblockrules), and
Peter Lowe's ad and tracking server list (https://pgl.yoyo.org/adservers/).
They remain under their own licenses.
