<p align="center">
  <img src="assets/icon-256.png" alt="Luxline icon" width="128">
</p>

<h1 align="center">Luxline</h1>

<p align="center">
  <a href="README.md">English</a> | <b>Bahasa Indonesia</b>
</p>

Browser web sederhana hasil proyek iseng, ditulis dengan Rust menggunakan GTK dan WebKitGTK (lewat `wry` dan `tao`).

## Fitur

- Multi-tab
- Mesin pencari bisa diganti
- Bookmark sederhana beserta daftar bookmark
- Pintasan keyboard

| Pintasan | Aksi |
|---|---|
| `Ctrl` + `T` | Tab baru |
| `Ctrl` + `W` | Tutup tab |

## Instalasi

Unduh paket dari [halaman Releases](https://github.com/BluuweeeAseli/Luxline/releases), lalu jalankan perintah sesuai distro:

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

## Build dari source

Pasang [Rust](https://rustup.rs) dan library yang dibutuhkan:

```bash
# Arch Linux
sudo pacman -S --needed base-devel gtk3 webkit2gtk-4.1

# Debian / Ubuntu
sudo apt install build-essential libgtk-3-dev libwebkit2gtk-4.1-dev

# Fedora
sudo dnf install gcc gtk3-devel webkit2gtk4.1-devel
```

Lalu clone dan jalankan:

```bash
git clone https://github.com/BluuweeeAseli/Luxline.git
cd Luxline
cargo run --release
```

## Status

Ini proyek iseng yang masih tahap awal, jadi mungkin masih ada bug. Issue dan masukan sangat diterima.
