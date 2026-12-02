#!/bin/sh
set -eu
root="$(dirname "$0")/.."
cd "$root"

cargo build --release
cmake -S fcitx5 -B fcitx5/build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build fcitx5/build
sudo cmake --install fcitx5/build

echo "fcitx5 を再起動して、入力メソッドに mnext を追加してください"
echo "  fcitx5-remote -r"
