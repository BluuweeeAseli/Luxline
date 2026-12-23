**English** | [Bahasa Indonesia](README.id.md)

# Luxline

A simple hobby web browser written in Rust, built with GTK and WebKitGTK (via `wry` and `tao`).

## Features

- Multiple tabs
- Switchable search engine
- Simple bookmarks with a bookmark list
- Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl` + `T` | New tab |
| `Ctrl` + `W` | Close tab |

## Installation

Download a package from the [Releases page](https://github.com/BluuweeeAseli/Luxline/releases), then run the command for your distro:

```bash
# Debian / Ubuntu
sudo apt install ./luxline_0.1.0-1_amd64.deb

# Fedora
sudo dnf install ./luxline-0.1.0-1.x86_64.rpm

# Arch Linux
sudo pacman -U luxline-0.1.0-x86_64.tar.zst

# AppImage
chmod +x Luxline-x86_64.AppImage
./Luxline-x86_64.AppImage
```

## Build from source

Install [Rust](https://rustup.rs) and the required libraries:

```bash
# Arch Linux
sudo pacman -S --needed base-devel gtk3 webkit2gtk-4.1

# Debian / Ubuntu
sudo apt install build-essential libgtk-3-dev libwebkit2gtk-4.1-dev

# Fedora
sudo dnf install gcc gtk3-devel webkit2gtk4.1-devel
```

Then clone and run:

```bash
git clone https://github.com/BluuweeeAseli/Luxline.git
cd Luxline
cargo run --release
```

## Status

This is an early hobby project, so expect bugs. Issues and feedback are welcome.
