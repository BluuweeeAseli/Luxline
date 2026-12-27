<p align="center">
  <img src="assets/icon.svg" width="128" alt="Ikon Luxline">
</p>

<h1 align="center">Luxline</h1>

<p align="center">Web browser ringan untuk Linux, dibuat dengan Rust.</p>

<p align="center"><a href="README.md">English</a> | <b>Bahasa Indonesia</b></p>

## Fitur

- **Tab**: pin, duplikat, bisukan, buka lagi tab yang ditutup, pindah ke window baru
- **Input URL**: saran dari bookmark dan history, 7 search engine
- **Shields**: blokir iklan dan pelacak, dengan pengaturan per situs dan daftar filter
- **History, bookmark, dan download** lengkap dengan progress
- **Private window** tanpa menyimpan history
- **Informasi situs** beserta detail sertifikat
- **Personalisasi**: tema terang dan gelap, background New Tab
- **Halaman Settings** untuk Shields, privasi, dan download

Shields masih dasar: sebagian iklan, termasuk iklan video, mungkin masih muncul.

## Shortcut

| Shortcut | Fungsi |
| --- | --- |
| <kbd>Ctrl</kbd> + <kbd>T</kbd> | Tab baru |
| <kbd>Ctrl</kbd> + <kbd>W</kbd> | Tutup tab |
| <kbd>Ctrl</kbd> + <kbd>L</kbd> | Fokus ke input URL |
| <kbd>Ctrl</kbd> + <kbd>N</kbd> | Window baru |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>N</kbd> | Private window baru |
| <kbd>Ctrl</kbd> + <kbd>H</kbd> | History |
| <kbd>Ctrl</kbd> + <kbd>J</kbd> | Downloads |
| <kbd>Esc</kbd> | Kembalikan URL halaman |

## Instalasi

Unduh paket dari [Releases](https://github.com/BluuweeeAseli/Luxline/releases).
Semua paket, termasuk AppImage, membutuhkan GTK 3 dan WebKitGTK 4.1 di sistemmu.

```bash
# Debian, Ubuntu
sudo apt install ./luxline_*.deb

# Fedora
sudo dnf install ./luxline-*.rpm

# Arch dan lainnya
sudo tar --zstd -xf luxline-*.tar.zst -C / --no-same-owner

# AppImage
chmod +x Luxline-x86_64.AppImage
./Luxline-x86_64.AppImage
```

## Build dari source

Kamu membutuhkan Rust versi terbaru serta paket development GTK 3 dan WebKitGTK 4.1.

```bash
git clone https://github.com/BluuweeeAseli/Luxline.git
cd Luxline
cargo run --release
```

## Daftar filter

Luxline memakai EasyList, EasyPrivacy, dan daftar Fanboy (https://easylist.to),
filter uBlock Origin (https://github.com/uBlockOrigin/uAssets), serta
ABPindo (https://github.com/ABPindo/indonesianadblockrules).
Semuanya tetap mengikuti lisensi masing-masing.
