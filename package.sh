#!/bin/sh
set -e

# Packaging tools are pinned: a changed download stops the build
TOOL_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
TOOL_SHA=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
RUNTIME_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

verified() { echo "$2  $1" | sha256sum -c - >/dev/null 2>&1; }

# fetch FILE URL SHA256: keeps a file that is already correct
fetch() {
  verified "$1" "$3" && return 0
  rm -f "$1"
  wget -O "$1.part" "$2"
  if ! verified "$1.part" "$3"; then
    rm -f "$1.part"
    echo "Checksum does not match: $2" >&2
    exit 1
  fi
  mv "$1.part" "$1"
}

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
mkdir -p dist
rm -rf dist/AppDir
A=dist/AppDir

install -Dm755 target/release/luxline $A/usr/bin/luxline
install -Dm644 assets/luxline.desktop $A/usr/share/applications/luxline.desktop
for s in 32 48 256; do
  install -Dm644 assets/icon-$s.png $A/usr/share/icons/hicolor/${s}x${s}/apps/luxline.png
done

tar --zstd -cf "dist/luxline-$VERSION-x86_64.tar.zst" -C $A usr

cp assets/luxline.desktop $A/
cp assets/icon-256.png $A/luxline.png
ln -s usr/bin/luxline $A/AppRun

T=dist/appimagetool
R=dist/appimage-runtime
fetch $T $TOOL_URL $TOOL_SHA
fetch $R $RUNTIME_URL $RUNTIME_SHA
chmod +x $T
ARCH=x86_64 $T --appimage-extract-and-run --runtime-file $R $A dist/Luxline-x86_64.AppImage
