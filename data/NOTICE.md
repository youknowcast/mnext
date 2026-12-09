# データの出典

## data/mozc

Google mozc の OSS 辞書。`build/fetch.sh` で取得する。リポジトリには含めない。

- mozc 本体: BSD 3-Clause
- 辞書の大部分: mecab-ipadic-2.7.0-20070801（奈良先端科学技術大学院大学）
- 一部: ICOT 自由ソフトウェア、沖縄辞書（パブリックドメイン）
- 条文: https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt

## data/chars.tsv

新字体から旧字体への対応 298 組。字形が変わらない 62 組は除いた。new-village/joyo-kanji（Apache-2.0）の `kanji.json` を逆引きし、`弁` を追加した。原典は文化庁の常用漢字表。

- https://github.com/new-village/joyo-kanji

## data/ortho.tsv, data/costs.tsv

手で書いた例外とコストの調整。丸谷君2000 は語彙の参考に留め、データは同梱していない。

## data/symbols.tsv

記号の名前と候補の対応。手で書いた小さな表。

## 生成物

`data/forms.bin` と `data/connection.bin` は `build/build.py` が作る。リポジトリには含めない。

## リポジトリに含めないデータ

`local/maruya2k.tsv` と `local/vocab.tsv` は、丸谷君2000 を種にした語彙表と、その派生ファイルである。Section 1 の使用条件が原作者に継承されていて不明なので、公開リポジトリには含めない。`local/` は `.gitignore` で除外している。

`local/` が無い場合、変換は規則と `data/ortho.tsv` の手書きの行だけで動く。受入例とテストはその状態でも通る。
