#!/bin/sh
set -eu

if fcitx5-remote --check >/dev/null 2>&1; then
    fcitx5-remote -s mozc || true
fi

sudo rm -f \
    /usr/lib/fcitx5/fcitx5-mnext.so \
    /usr/share/fcitx5/addon/mnext.conf \
    /usr/share/fcitx5/inputmethod/mnext-im.conf

echo "mnext のファイルを外しました。"
echo "入力メソッドの一覧に mnext が残っていれば fcitx5-configtool で削除してください。"
echo "そのあと fcitx5 を再起動します。"
echo "  fcitx5 -d --replace"
