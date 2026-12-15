# mnext

旧字旧仮名と丸谷式で書くための IME。第一の対象は Linux の Fcitx5。

丸谷式は、作家・丸谷才一の記法に敬意を表した独自の実装である。既存の実装を原典とするものではなく、そのデータもコードも含まない。特定の作者や関係者による公認ではない。

## ビルド

```
build/fetch.sh      # mozc の OSS 辞書と連接行列を data/mozc に取る
python3 build/build.py   # data/forms.bin と data/connection.bin を作る
cargo build
```

`forms.bin` は 79 MiB、`connection.bin` は 14 MiB。リポジトリには含めない。ビルドには 1.5 GiB ほどのメモリを使う（実測）。

## 使い方

```
./target/debug/mnext conv souiubenkaihairanai
./target/debug/mnext -p maruya conv souiubenkaihairanai
./target/debug/mnext -p gendai conv souiubenkaihairanai
./target/debug/mnext cand iru
./target/debug/mnext --plain conv kyouhatoukyoudekaigigaaru
```

```
$ ./target/debug/mnext conv souiubenkaihairanai
さういふ辯解は要らない
  そういう → さういふ  (そういう / そう言う / そういう / そう云う / そう言う / …)
  弁解 → 辯解  (弁解 / 弁開)
  は → は  (は / 葉 / 派 / 波 / …)
  要らない → 要らない  (要らない / 要らない / 入らない / …)
```

`--plain` は連接コストを切る。`文節`の分割がどれだけ行列に依存しているかを見るため。

```
$ ./target/debug/mnext conv kyouhatoukyoudekaigigaaru
けふは東京で會議がある
$ ./target/debug/mnext --plain conv kyouhatoukyoudekaigigaaru
きょうは東京でかい技がある
```

## 辞書にない語

経路が一本も引けない読みは未知語として確定する。かなはカタカナにし、ASCII と記号はそのまま通す。

```
$ ./target/debug/mnext conv vuvu
ヴヴ
  ゔゔ → ヴヴ  (辞書にない)
$ ./target/debug/mnext conv zzz
つつz
  っ → つ  (っ / っ / っ / ッ)
  っ → つ  (っ / っ / っ / ッ)
  z → z  (辞書にない)
```

未知語ノードは既知語が始まらない位置にだけ足す。辞書にある語だけで経路が引けるなら足さないので、`ずずず` のような読みは今まで通り `ず` + `ず` + `ず` のまま。

文節の候補には、辞書の候補のあとに読みそのままのひらがなとカタカナを並べる。現代表記が同じ候補がすでにあれば足さない。辞書に当たらない文節はカタカナを先頭にし、その次にひらがなを並べる。たとえば `にゃんご` を 1 文節にすると、候補は `ニャンゴ`、`にゃんご` の順になる。旧字旧仮名と丸谷式のひらがなは `word add` と同じ規則で導き、`にゃんご` は `にやんご` になる。カタカナはどの表記でもそのまま。数字と記号だけの文節には足さない。

読みそのままの候補で確定した文節のうち、読みが 2 字以上の仮名だけで、同じ読みと表記の語が `forms.bin` にも `words.tsv` にも無いものは、`learning.tsv` に記録されて語彙に加わり、次回から辞書の語と同じように変換に出る。品詞は名詞一般、コストは 8,000。学習の割引（1 回 1,200、上限 3 回）も辞書の語と同じように効く。確定直後の次の変換からエンジンを読み直さずに効く。たとえば `にゃんご` を `ニャンゴ` で 1 回確定すると、次から `nyango` は `ニャンゴ` になる。間違えて `きょうは` を `キョウハ` で確定しても、コストは 6,800 なので `kyouha` は `けふは` のまま。辞書に同じ読みと表記の語があるときは語彙には加わらない。辞書にある語を選んだときも、その読みと表記は学習として記録され、次回の候補で優先される（`にゃんこ` を `ニャンコ` で 3 回確定すると `ニャンコ` が先頭になる）。

## `nn` の読み

`nn` のあとに母音か `y` が続く綴りは、`ん` の次をな行にするか、母音にするかで 2 通りに読める。`onna` は おんな、`hannei` は はんえい になる。

mnext は最初にすべてを `ん` + な行 とし、左から 1 か所ずつもう一方の読みに変えて、最良の経路のコストが下がるときだけ変える。組み合わせを全部は試さない。`nn` がいくつあっても、文の中で 1 か所ずつ決める。

```
$ ./target/debug/mnext conv konnahannei
こんな反映
$ ./target/debug/mnext conv sonnahanni
そんな範圍
$ ./target/debug/mnext conv onnanohannei
女の反映
$ ./target/debug/mnext conv minnanoikenwohanneisuru
みんなの意見を反映する
$ ./target/debug/mnext conv hannei
反映
$ ./target/debug/mnext conv manninn
萬人
$ ./target/debug/mnext conv itimannenn
1萬年
```

どちらの読みの語も文節の候補に並ぶ。`manninn` の 1 つ目の文節は `万`、`満員`、`henni` は `変`、`変異`、`itimannenn` は 1 つ目が `1`、`一万円`、3 つ目が `年`、`円` になる。候補の先頭は必ずいまの読みの語で、いまの読みの語が無ければ仮名になる。もう一方の読みの語は 2 番目以降に入る。もう一方の読みを選ぶとその文節の読みが変わり、後ろを解析し直す。`manninn` で `満員` を選ぶと 1 文節の `満員` になり、候補を進めて `万` に戻すと `萬人` の 2 文節に戻る。後ろの文節で選んだ読みは、前の文節の候補を選び直しても残る。`itimannenn` で 3 つ目の `円` を選んでから 1 つ目を `一` にしても `一万円` のままになる。

読みを選ぶときに効く学習は 2 つある。`ん` をまたいで続く語（`満員`・`反映`・`三人` など）は、覚えた語の割引がそのまま効く。`ん` の所で文節が切れるときは、前後の文節の読みを組で覚える。`zibunnokane` を `自分`・`の`・`金` で確定すると `learning.tsv` に `じぶん|の` が加わり、次からは、この組で切れる経路のコストが 1 回 1,200、上限 3 回で下がる。割引は、読みを選ぶとき、文節の切れ目を決めるとき、候補を選んだあとに後ろを解析し直すときのすべてに同じように効く。

`ん` の次から始まる語や `ん` で終わる語は、それだけを覚えていても読みを変えない。`お話` を何度確定しても `zibunnohanasi` は `自分の話` のまま。`nn` の無い入力にはどちらの割引も入らないので、これまでと同じ動きのまま。

確定した読みは、次から選ばれやすくなる。`満員` を確定したあとの `manninn` は `満員`、`変異` を確定したあとの `henni` は `変異` になる。`itimannenn` で `1`・`万`・`円` を確定すると、次からは `1万円` になる。もう一方の読みとのコストの差が大きいときは、2、3 回の確定が要る。

`n'` で区切れば、辞書に関係なく必ず `ん` + 母音 になる。

```
$ ./target/debug/mnext conv han'ei
反映
```

このときの読みは はんえい になる。`n'` を入れた箇所は辞書で変わらない。`hannei` のような曖昧な綴りだけが、辞書によって はんえい にも はんねい にもなる。

## 数字と記号

数字の連続は、変換すると表記の候補を出す。既定は半角で、全角と漢数字が続く。

```
$ ./target/debug/mnext cand 123
123
  123
  １２３
  一二三
  百二十三
```

記号キー（`!` `?` `(` `)` `[` `]` `{` `}` `,` `.` `:` `;` `~`）もバッファに積み、変換すると全角と半角の候補を出す。既定は今までと同じ全角で、Enter だけなら全角で確定する。

```
$ ./target/debug/mnext cand ,
,
  ，
  ,
```

`!?` のように続けて押した記号は、1 つずつ文節になる。

記号の名前を変換すると、その語の候補のあとに記号が並ぶ。名前と記号の対応は `data/symbols.tsv` のタブ区切りで持つ。1 列目が読み、2 列目以降が候補。

| 読み | 候補 |
| --- | --- |
| `かっこ` | `（` `）` `(` `)` |
| `かぎ` | `「` `」` `『` `』` |
| `やじるし` | `→` `←` `↑` `↓` |
| `まる` | `○` `●` `◯` |
| `さんかく` | `△` `▲` `▽` `▼` |
| `ほし` | `☆` `★` |

表はビルド時に読み込む。変えたらビルドし直す。

候補の選択と確定はほかの語と同じで、選んだ候補は学習にも記録される。

## 予測

バッファに 1 文字以上あり、まだ変換していないとき、入力パネルに読みの先頭一致の候補を最大 9 件出す。読みの索引を二分探索し、その範囲の語をコスト順に並べる。プリエディットは仮名のまま。

候補をクリックするか `1`〜`9` を押すと、その表記で確定する。確定した語は学習に記録され、次回の予測で上位に来る。Space は今まで通り変換を始める。変換中の候補一覧と予測は同時には出ない。予測の表記は今の表記プロファイルに従う。

## 辞書にない語を登録する

人名、専門語、固有名詞は `word` で登録する。ファイルを手で編集しなくてよい。

```
./target/debug/mnext word add こうたろう 幸太郎
./target/debug/mnext conv koutarou
./target/debug/mnext word list
./target/debug/mnext word remove こうたろう 幸太郎
```

登録は `data/words.tsv`（`MNNEXT_DATA` を設定していればその下）に追記する。同じ読みと表記をもう一度登録すると上書きする。`MNNEXT_DATA` は変換と同じ場所を使う。

```
$ ./target/debug/mnext word add こうたろう 幸太郎
追加: こうたろう → 幸太郎
  旧字旧仮名: 幸太郞
  丸谷式: 幸太郎
$ ./target/debug/mnext conv koutarou
幸太郞
```

登録語は辞書語より低いコストで変換に加わる。品詞は名詞一般（連接 ID 1851）。旧字旧仮名と丸谷式はビルドと同じ規則（`data/ortho.tsv` の語の表記と `data/chars.tsv` の字表、促音・拗音の大書き）で登録時に導く。規則で導けない字は現代表記のまま残す。

Fcitx5 は次に入力メソッドを `activate` したとき、`forms.bin`、`connection.bin`、`words.tsv`、`learning.tsv`、`config.tsv`、`markedness.tsv`、`chars.tsv`、`local/markedness.tsv` の mtime とサイズを見る。変わっていればエンジンを読み直すので、登録したあと入力を離れて戻れば、再起動せずに次の変換から効く。

## 書いている語を相談する

`mnext ask` は、いま書いている語を外部のコマンドに渡し、返答が語単位なら `data/words.tsv` に反映する。規則の話なら自動適用せず、提案として残す。

入力と mnext の出力は、設定したコマンドの標準入力に渡る。外部に送るコマンドを設定すると、その内容は外部に出る。道具を持つ agent を使うコマンドは、リポジトリの他のファイルを読み得る。相談だけなら、道具を持たないコマンドにする。

```
./target/debug/mnext ask --text yosasau --command 'llm-cli'
```

コマンドは `sh -c` で実行し、標準入力にプロンプトを流す。標準出力を回答として読む。`--command` を省くと `data/config.tsv` の `ask.command` を使う。

```
./target/debug/mnext config set ask.command 'llm-cli --model ...'
```

入力は次の順で決める。

1. `--text`。ローマ字でもかなでもよい
2. `--state <path>` があればその状態ファイル。なければ `$XDG_RUNTIME_DIR/mnext/state.tsv`。直近 600 秒に書かれたものだけ
3. `wl-paste --primary`

端末を開くと元のアプリがフォーカスを失い、Fcitx5 の reset で `state.tsv` が消えることがある。フォーカスが移る前にコピーしておき、`--state` で渡す。

```
state="$XDG_RUNTIME_DIR/mnext/state.tsv"
cp "$state" /tmp/mnext-state.tsv
./target/debug/mnext ask --state /tmp/mnext-state.tsv --command 'llm-cli'
```

状態ファイルは Fcitx5 のアドオンが変換のたびに書く。`buffer`、`reading`、現在の変換結果、文節ごとの 3 表記が入る。`XDG_RUNTIME_DIR` がないときは書かない。

回答は行頭のキーで読む。`判定` は `OK`、`修正`、`保留` のいずれか。`修正` で `種類` が `語` か `語句` なら、内容を表示して `y/n` を聞き、`y` で `words.tsv` に足す。同じ読みと現代の表記があれば置き換える。足したあと、読み直した変換結果を 1 行表示する。

`種類` が `規則` なら `local/proposals/<timestamp>.md` に入力、出力、回答、日時を保存する。`OK` なら「そのまま」、`保留` なら「保留」と表示して終わる。

静的な前置きは `data/ask-prompt.txt` にある。丸谷式の原則、mnext の仕組み、回答の形式を書いてある。手元で変えてよい。


## 設定

句読点、既定の表記プロファイル、漢字の方針、有標性の方針、和欧スペース、ask のコマンドは `data/config.tsv`（`MNNEXT_DATA` を設定していればその下）に保存する。`key<TAB>value` の 2 列で、キーは `ask.command`、`kanji`、`markedness`、`punctuation`、`profile`、`spacing`。

| キー | 値 | 既定 |
| --- | --- | --- |
| `ask.command` | `sh -c` に渡すコマンド | 空（未設定） |
| `kanji` | `modern` / `balanced` / `traditional` | 空（未設定） |
| `markedness` | `ignore` / `avoidHigh` / `avoid` | `ignore`（空と同じ） |
| `punctuation` | `comma_period`（`，` `．`）/ `japanese`（`、` `。`） | `comma_period` |
| `profile` | `gendai` / `kyu` / `maruya` | `kyu` |
| `spacing` | `on` / `off` | `on` |

```
./target/debug/mnext config set punctuation japanese
./target/debug/mnext config get punctuation
./target/debug/mnext config list
```

`config set` は値を検証してから書く。知らないキーや値は受け付けない。`config get` と `config list` はファイルが無ければ既定を返す。

句読点の設定は、仮名のバッファをそのまま確定するとき（Enter）に `,` `.` を全角へ写す対応に効く。`japanese` なら `、` `。`、`comma_period` なら `，` `．`。変換（Space）の候補は今まで通り `，` `．` と半角を出す。

既定プロファイルは CLI と Fcitx5 の起動時に読む。CLI では `--profile` が優先。Fcitx5 は次に `activate` したとき、設定ファイルが変わっていれば読み直す。

### 漢字の有標性

`kanji` は仮名遣いを変えずに漢字の側だけを選ぶ。`kanji` が空で `markedness` が `ignore` のときは、これまでと同じ表記になる。空なら `profile` のまま。`modern` は新字、`traditional` は旧字、`balanced` は丸谷式の surface を基にして、`low` と評価した字だけ旧字へ昇格する。未評価の字と `high` `medium` の字は新字のまま。`profile` が `gendai` のときは `kanji` を無視する。

`markedness` は旧字のうち有標な字を新字へ戻す。`avoidHigh` は `high`、`avoid` は `high` と `medium` を戻す。`ignore` は何もしない。戻す・昇格するのは `data/markedness.tsv` に載った字だけで、`kind=word` の行があればその語の評価が字の評価より優先する。`words.tsv` に登録した語は利用者の明示指定なので触らない。

有標性は候補から表記を削除しない。候補の順位とコストにも影響しない。表示と確定の文字列だけを変える。戻した表記は、プロファイルや `kanji` を切り替えればそのまま見られる。

配布する表は `data/markedness.tsv`、手元の上書きは `local/markedness.tsv` に同じ形式で置く。上書きは `(kind, surface)` 単位で効く。形式はタブ区切りで、ヘッダは `# kind	surface	level	associations	status	note`。`kind` は `char` か `word`、`char` の `surface` は旧字、`word` の `surface` は現代の見出し、`level` は `low` `medium` `high`。未定義は「未評価」で、低いことではない。

Ctrl+Alt+1/2/3 の一時的な切り替えは今まで通りで、設定ファイルは書き換えない。`data/config.tsv` は `config set` が作るので版管理しない。


## 和欧スペース

確定するとき、確定する文字列とカーソルの前後のテキストが和文と半角英数字の境目になっていれば、半角スペースを 1 つ入れる。`この`、`IME`、`は` の順に確定すると `この IME は` になる。和文とはかなと漢字を指す。

文頭と文末、句読点や括弧の隣、すでに空白がある場所には入れない。`IME` のあとに `．` が続くときは `IME．` のままで、`（` のあとに `IME` が続くときも `（IME` のまま。周辺テキストを取得できないアプリでは何もしない。

```
./target/debug/mnext config set spacing off
./target/debug/mnext config set spacing on
```

`spacing` が `off` なら何も入れない。Fcitx5 は次に `activate` したときに設定を読み直す。


## Fcitx5

```
fcitx5/install.sh      # sudo を聞かれる。/usr/lib/fcitx5 に入る
fcitx5 -d --replace    # アドオンを読み直す
```

入力メソッドの一覧に「mnext」（ラベル 旧）が出る。追加して切り替える。内部名は設定ファイル名から `mnext-im` になる。直接切り替えるときはこちら。

```
fcitx5-remote -s mnext-im
```

アドオンのライブラリは `/usr/lib/fcitx5` しか探されない。`~/.local` への導入は効かない（実測）。

## 戻す

入力がおかしくなったら、まず Mozc に切り替える。ファイルは触らない。

```
fcitx5-remote -s mozc
```

完全に外す。

```
fcitx5/uninstall.sh
```

入力メソッドの一覧に mnext が残っていれば `fcitx5-configtool` で消す。`~/.config/fcitx5/profile` の `Name=mnext` の項目がそれ。そのあと `fcitx5 -d --replace`。

切り替えが効かないほど固まったら、アドオンを消して fcitx5 を落とす。

```
sudo rm /usr/lib/fcitx5/fcitx5-mnext.so
fcitx5-remote -e
fcitx5 -d
```

消えるのは `/usr` の 3 ファイルだけ。プロジェクトと辞書は残る。

| キー | 動作 |
| --- | --- |
| 英字（日本語モード） | バッファに積み、仮名をプリエディットに出す |
| Space | 変換。変換中は今の文節の候補を次へ |
| F6 | ひらがなに切り替える。変換前はプリエディット全体を 1 文節にしてひらがなの候補を選び、変換中は今の文節をひらがなの候補にする |
| F7 | カタカナに切り替える。変換前はプリエディット全体を 1 文節にしてカタカナの候補を選び、変換中は今の文節をカタカナの候補にする |
| `↑` `↓` | 候補を移動 |
| `←` `→` / Tab / Shift+Tab | 文節を移動 |
| Shift+`←` | 今の文節を左へ縮める。1 字を次の文節へ渡す |
| Shift+`→` | 今の文節を右へ伸ばす。次の文節の最後の 1 字まで取り込んだら、次の文節を消して 1 つにまとめる |
| `1`〜`9` | 変換中は候補を選ぶ。予測表示中はその表記で確定する |
| 候補をクリック | 変換中はその候補を今の文節に選ぶ（確定は Enter）。予測表示中はその表記で確定する |
| Enter | 確定。選んだ語を学習する |
| Ctrl+Enter | 今の文節までを確定し、残りを変換し続ける |
| Ctrl+Backspace | 直前に確定した文節を同じ読みで変換し直す（周辺テキストを取得できるアプリのみ） |
| Backspace | 1 字消す |
| Esc | 取り消す |
| 英数 / Ctrl+Alt+E | 英数モードを切り替える |
| 英数モード中の文字・数字・記号・Space | ローマ字変換せず、そのまま確定する |
| `,` `.` `!` `?` `:` `;` `(` `)` `[` `]` `{` `}` `~` | バッファに積む。Space で全角と半角の候補、Enter だけなら全角で確定する |
| Ctrl+Alt+1 | 現代表記 |
| Ctrl+Alt+2 | 丸谷式 |
| Ctrl+Alt+3 | 旧字旧仮名 |

英数モードは 英数 キー（`Eisu_toggle`）で入り、同じキーで戻る。fcitx5 の全体設定がこのキーを入力メソッドの切り替えに使っていると mnext まで届かないので、その場合は Ctrl+Alt+E を使う。入力パネルの aux には、いまの表記プロファイルを `現`（現代表記）/ `旧`（旧字旧仮名）/ `丸`（丸谷式）の 1 字で常に出す。英数モード中は「英数」も並ぶ（例: `旧 英数`）。未確定のバッファがあるときに切り替えると、そのバッファは切り替え前のモードの文字で確定する。

辞書の場所は `MNNEXT_DATA` で変えられる。既定はビルド時の `data`。

選んだ語は `data/learning.tsv` に記録され、次回の変換で優先される。辞書にない語も読みそのままの候補で確定すると記録されて語彙に加わり、次からは変換の候補に出る。

## 検証

```
cargo test
```

受入例 33 件。ローマ字から確定文字列までを通す。`data/forms.bin` と `data/connection.bin` が要る。

旧字旧仮名と丸谷式の導出は `tests/kyukana.rs` が見る。`tests/fixtures/kyukana.tsv` の表を読み、両プロファイルの変換を確かめる。

部分確定と再変換は `tests/reconvert.rs` の 4 件で見る。

`nn` の読み、もう一方の読みの候補、候補の選択と学習、表示の読みは `tests/nn.rs` の 21 件で見る。

数字と記号は受入例の 5 件で見る。数字の 4 候補、記号の全角既定、隣り合う記号の分割、名前からの記号、学習による並び替え。

予測は `tests/prediction.rs` の 4 件で見る。先頭一致、コスト順と 9 件上限、学習による順位、選択時の確定と学習の記録。

辞書にない語の登録は `tests/words.rs` の 3 件で見る。追加 → 変換 → 削除 → 変換できない、表記規則の適用、重複登録の上書き。

英数モードの素通りは `src/eisu.rs` の単体テストで見る。和欧スペースの境界は `src/spacing.rs` の単体テストで見る。データが無くても通る。

```
cargo test --lib
```

## データ

| ファイル | 中身 | 版管理 |
| --- | --- | --- |
| `data/mozc/` | mozc の OSS 辞書と連接行列 | 含めない（`build/fetch.sh`） |
| `data/forms.bin` | ビルド後の辞書 | 含めない（`build/build.py`） |
| `data/connection.bin` | ビルド後の連接コスト | 含めない（`build/build.py`） |
| `data/ortho.tsv` | 読み、見出し、品詞、旧字旧仮名、丸谷式 | 含める |
| `data/stems.tsv` | 語幹と語句の表記 | 含める |
| `data/lemmas.tsv` | かなだけの動詞・形容詞の表記 | 含める |
| `data/ichidan.tsv` | 一段動詞の語幹末の表記 | 含める |
| `data/jitai.tsv` | 語で決まる旧字体 | 含める |
| `data/chars.tsv` | 新字体 296 組の旧字体（拠・処は新字のまま） | 含める |
| `data/markedness.tsv` | 字と語の有標性の評価 | 含める |
| `data/costs.tsv` | 語単位のコスト上書き | 含める |
| `data/symbols.tsv` | 記号の名前と候補 | 含める |
| `data/ask-prompt.txt` | ask の静的な前置き | 含める |
| `data/LICENSE-apache-2.0.txt` | `chars.tsv` の元データの Apache-2.0 条文 | 含める |
| `data/LICENSE-mozc.txt` | mozc 辞書のライセンス条文 | 含める |
| `build/mozc.sha256` | mozc 辞書の照合ハッシュ | 含める |
| `data/config.tsv` | 句読点、既定プロファイル、漢字と有標性の方針、和欧スペース | 含めない（`config set`） |
| `data/words.tsv` | 登録した語（読み、表記、旧字旧仮名、丸谷式） | 含めない（`word add`） |
| `local/vocab.tsv` | 既存の実装を種にした語彙表 | 含めない |
| `local/markedness.tsv` | 有標性の手元の上書き（`data/markedness.tsv` と同じ形式） | 含めない |
| `local/proposals/` | ask が保存した規則の提案 | 含めない |

出典と条件は [data/NOTICE.md](data/NOTICE.md)。`local/` は手元だけに置く。無くても `build/build.py` と `cargo test` は通る。

## ライセンス

コードと、特記のないデータは MIT。全文は [LICENSE](LICENSE)。第三者データの条件は [data/NOTICE.md](data/NOTICE.md) にあり、`data/chars.tsv` は Apache-2.0、mozc の辞書は [data/LICENSE-mozc.txt](data/LICENSE-mozc.txt) の条件に従う。

## 資料

- 証拠: `proto/model_probe.py`。語・字・活用型の 3 段モデルと、既存の実装の字面置換を同じ入力で比べる
- 証拠: `proto/collide.py`。活用形を展開し、読みが競合する箇所だけを出す
- 証拠: `proto/mozc_probe.py`。連接コストの有無で分割がどう変わるかを比べる
