#!/bin/sh
set -e
apt-get update
apt-get install -y build-essential pkg-config curl wget ca-certificates file zstd \
  libgtk-3-dev libwebkit2gtk-4.1-dev
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
. "$HOME/.cargo/env"
cargo install cargo-deb cargo-generate-rpm

# salin project tanpa hasil build dari Arch
mkdir /build
tar -C /src --exclude=./target --exclude=./dist -cf - . | tar -C /build -xf -
cd /build
sed -i 's/^depends = .*/depends = "$auto"/' Cargo.toml

cargo build --release
cargo deb
cargo generate-rpm
mkdir -p /src/dist
cp target/debian/*.deb target/generate-rpm/*.rpm /src/dist/
sh package.sh

mkdir -p /src/dist
cp dist/*.tar.zst dist/*.AppImage /src/dist/