#!/bin/sh
set -e
mkdir -p dist
rm -rf dist/AppDir
A=dist/AppDir

install -Dm755 target/release/luxline $A/usr/bin/luxline
install -Dm644 assets/luxline.desktop $A/usr/share/applications/luxline.desktop
for s in 32 48 256; do
  install -Dm644 assets/icon-$s.png $A/usr/share/icons/hicolor/${s}x${s}/apps/luxline.png
done

tar --zstd -cf dist/luxline-0.2.0-x86_64.tar.zst -C $A usr

cp assets/luxline.desktop $A/
cp assets/icon-256.png $A/luxline.png
ln -s usr/bin/luxline $A/AppRun

T=dist/appimagetool
[ -x $T ] || { wget -O $T https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage; chmod +x $T; }
ARCH=x86_64 $T --appimage-extract-and-run $A dist/Luxline-x86_64.AppImage
