# データの出典とライセンス

このリポジトリのコードと、以下で特記のないデータは MIT ライセンス。全文は [LICENSE](../LICENSE)。第三者データにはそれぞれの条件がかかる。

## data/mozc

Google mozc の OSS 辞書と連接行列。`build/fetch.sh` で取得する。リポジトリには含めない。

- 取得元: https://github.com/google/mozc/blob/2b9916deb8204f121a91e6ddad7bf88f0567d706/src/data/dictionary_oss/README.txt
- 固定コミット: `2b9916deb8204f121a91e6ddad7bf88f0567d706`
- ライセンス: mozc 本体は BSD 3-Clause。辞書の大部分は mecab-ipadic-2.7.0-20070801（奈良先端科学技術大学院大学）。一部は ICOT 自由ソフトウェア、沖縄辞書（パブリックドメイン）。
- 条文全文: [data/LICENSE-mozc.txt](LICENSE-mozc.txt)
- 照合: `build/fetch.sh` は取得後に `build/mozc.sha256` で `sha256sum -c` する。

`forms.bin` と `connection.bin` はこの辞書から作る。`connection.bin` は、ちゃう・じゃう の連用形のつながりだけを、しまう の連用形に合わせて書き換えている。これらを配布物に含めるときは、辞書の条件を満たすため `data/LICENSE-mozc.txt` の全文を同じ配布物に同梱すること。リポジトリには `forms.bin` と `connection.bin` を含めない。

## data/chars.tsv

新字体から旧字体への対応 296 組。字形が変わらない 62 組は除いた。new-village/joyo-kanji（Apache-2.0）の `kanji.json` を逆引きし、`弁` を追加した。`拠` と `処` の 2 組は、舊字にせず新字のまま使ふ。原典は文化庁の常用漢字表。

- 出典: https://github.com/new-village/joyo-kanji
- 変更表示（Apache-2.0 §4(b)）: 上流の `kanji.json` を新字体から旧字体への対応に逆引きし、字形が変わらない組を除き、`弁` を追加した。
- 条文全文: [data/LICENSE-apache-2.0.txt](LICENSE-apache-2.0.txt)

## data/ortho.tsv, data/stems.tsv, data/lemmas.tsv, data/ichidan.tsv, data/jitai.tsv, data/costs.tsv, data/symbols.tsv

`ortho.tsv` は手で書いた例外と語の表、`stems.tsv` は語幹と語句、`lemmas.tsv` はかなだけの活用語、`ichidan.tsv` は一段動詞の語幹末、`jitai.tsv` は字体が語で決まる字、`costs.tsv` は語単位のコスト調整、`symbols.tsv` は記号の名前と候補の対応。いずれも手書きで、MIT ライセンス。

## 丸谷式について

本プログラムは既存の実装を原典とするものではなく、作家・丸谷才一の記法に敬意を表した独自の IME を目指すものである。既存の実装のデータもコードも含まない。特定の作者や関係者による公認ではない。

字音（漢字の音）のかなは、旧字旧仮名では字音仮名遣いのまま、丸谷式では現代仮名遣いの大書きにする。例外は「嬉しさう」などの さう と「花のやう」などの やう だけ。熟語の中の 相・様 は現代仮名遣いのまま（相似 は そうじ、模様 は もよう）。丸谷才一「わたしの表記法について」による。

`local/maruya2k.tsv` と `local/vocab.tsv` は手元の参考データで、リポジトリにも配布物にも含めない（`.gitignore` で除外）。既存の実装の著作権表示と条件に触れるおそれがあり、配布条件を確認できないため、これらは配布しない。`local/` が無くても、変換は規則と `data/` の手書きの表だけで動き、受入例とテストは通る。

## プロジェクトのライセンス

MIT。全文は [LICENSE](../LICENSE)。
