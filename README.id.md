<p align="center">
  <img src="assets/icon.svg" width="128" alt="Ikon Luxline">
</p>

<h1 align="center">Luxline</h1>

<p align="center">Web browser ringan untuk Linux, dibuat dengan Rust.</p>

<p align="center"><a href="README.md">English</a> | <b>Bahasa Indonesia</b></p>

| Terang | Gelap |
| :---: | :---: |
| <img src="screenshots/luxline-light.png" alt="Luxline dengan tema terang"> | <img src="screenshots/luxline-dark.png" alt="Luxline dengan tema gelap"> |

## Fitur

- **Tab**: geser untuk mengatur urutan, tarik keluar menjadi window sendiri tanpa memuat ulang lalu seret kembali, pin (tab yang di-pin kembali setelah browser dibuka ulang), duplikat, bisukan, buka lagi tab yang ditutup
- **Performa** (keduanya nonaktif secara bawaan): menidurkan tab yang tidak dipakai selama 10 menit untuk melepas memori, dan memuat pinned tab hanya saat dibuka
- **Input URL**: saran dari bookmark dan history, 7 search engine, dengan pilihan terpisah untuk private window
- **Shields**: blokir iklan dan pelacak, dengan pengaturan per situs, daftar filter, dan perlindungan canvas fingerprinting
- **Mode HTTPS-only** (aktif secara bawaan): memberi peringatan sebelum membuka situs yang tidak aman, dan tidak pernah melanjutkan ke sertifikat yang rusak
- **Secure DNS** (DNS-over-HTTPS): Cloudflare, Google, CleanBrowsing, NextDNS, OpenDNS, atau provider sendiri
- **Halaman web dalam sandbox**
- **History, bookmark, dan download** lengkap dengan progress, serta opsi menampilkan download saat selesai
- **Private window** tanpa menyimpan history
- **Informasi situs**: detail koneksi dan sertifikat, hapus cookie dan data situs, serta pengaturan situs
- **Menu utama** dengan submenu di samping, dan tata letak ringkas untuk window sempit
- **Pengingat update**: titik merah di menu jika ada rilis lebih baru di GitHub. Tidak ada yang diunduh atau dipasang
- **Personalisasi**: tema terang dan gelap, sudut membulat mengikuti tema GTK, background New Tab
- **Halaman Settings** untuk Shields, privasi dan keamanan, search engine, performa, dan download

Shields masih dasar: sebagian iklan, termasuk iklan video, mungkin masih muncul.

## Shortcut

| Shortcut | Fungsi |
| --- | --- |
| <kbd>Ctrl</kbd> + <kbd>T</kbd> | Tab baru |
| <kbd>Ctrl</kbd> + <kbd>W</kbd> | Tutup tab |
| <kbd>Ctrl</kbd> + <kbd>L</kbd> | Fokus ke input URL |
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Bookmark halaman ini |
| <kbd>Ctrl</kbd> + <kbd>N</kbd> | Window baru |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>N</kbd> | Private window baru |
| <kbd>Ctrl</kbd> + <kbd>H</kbd> | History |
| <kbd>Ctrl</kbd> + <kbd>J</kbd> | Downloads |
| <kbd>Esc</kbd> | Kembalikan URL halaman |

## Instalasi

Unduh paket dari [Releases](https://github.com/BluuweeeAseli/Luxline/releases).
Semua paket, termasuk AppImage, membutuhkan GTK 3 dan WebKitGTK 4.1 (versi 2.40 atau lebih baru) di sistemmu.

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

Kamu membutuhkan Rust versi terbaru serta paket development GTK 3 dan WebKitGTK 4.1 (2.40 atau lebih baru).

```bash
git clone https://github.com/BluuweeeAseli/Luxline.git
cd Luxline
cargo run --release
```

## Privasi

Untuk menampilkan pengingat update, Luxline menanyakan rilis terbaru ke API GitHub, paling sering sekali sehari. GitHub melihat alamat IP-mu, sama seperti website pada umumnya. Private window tidak mengecek.

## Mengatasi masalah

Error dicatat di `~/.local/share/luxline/luxline.log`. Untuk detail lebih lengkap, jalankan `LUXLINE_LOG=debug luxline`. Private window tidak menulis apa pun ke file ini.

## Daftar filter

Luxline memakai EasyList, EasyPrivacy, dan daftar Fanboy (https://easylist.to),
filter uBlock Origin (https://github.com/uBlockOrigin/uAssets), serta
ABPindo (https://github.com/ABPindo/indonesianadblockrules), dan
daftar server iklan dan pelacak Peter Lowe (https://pgl.yoyo.org/adservers/).
Semuanya tetap mengikuti lisensi masing-masing.
