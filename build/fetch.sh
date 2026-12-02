#!/bin/sh
set -eu
base='https://raw.githubusercontent.com/google/mozc/master/src/data/dictionary_oss'
directory="$(dirname "$0")/../data/mozc"
mkdir -p "$directory"
for index in 0 1 2 3 4 5 6 7 8 9; do
    curl -fsSL "$base/dictionary0$index.txt" -o "$directory/dictionary0$index.txt"
done
curl -fsSL "$base/id.def" -o "$directory/id.def"
curl -fsSL "$base/connection_single_column.txt" -o "$directory/connection.txt"
