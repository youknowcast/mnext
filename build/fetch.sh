#!/bin/sh
set -eu
commit='2b9916deb8204f121a91e6ddad7bf88f0567d706'
base="https://raw.githubusercontent.com/google/mozc/$commit/src/data/dictionary_oss"
root="$(cd "$(dirname "$0")/.." && pwd)"
directory="$root/data/mozc"
mkdir -p "$directory"
for index in 0 1 2 3 4 5 6 7 8 9; do
    curl -fsSL "$base/dictionary0$index.txt" -o "$directory/dictionary0$index.txt"
done
curl -fsSL "$base/id.def" -o "$directory/id.def"
curl -fsSL "$base/connection_single_column.txt" -o "$directory/connection.txt"
if ! (cd "$root" && sha256sum -c build/mozc.sha256); then
    echo "mozc の辞書の sha256 が build/mozc.sha256 と一致しない。取得元とハッシュを確認すること。" >&2
    exit 1
fi
