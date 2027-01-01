# First Dream 2027

[推奨環境・セキュリティ設定・検証結果](VIEWING.md)

大晦日のターミナルで、留守を任されたAIが「年越し」まで仕事だと思い込む年賀状です。80×30セル、12fps、71秒。

## 再生

[Web版](https://newyear.gapul.net/2027) は公開期限なしでご利用いただけます。SSH と curl は2027年1月8日0時（日本時間）までの予定です。SSH は `ssh sheep@2027.gapul.net` から接続でき、詳細は [ホスト鍵の照合とcurlの手順](VIEWING.md) をご参照ください。

正本は [Forgejo](https://git.gapul.net/gapul/nenga-2027) で、[GitHub](https://github.com/gapul/nenga-2027) は自動ミラーです。

```sh
cargo build --release --locked
./target/release/nenga            # ターミナル版（80×30以上、ビルド後は単体で動作）
./target/release/nenga --loop     # 繰り返し
./target/release/nenga --start 45 # 45秒から
open first-dream-2027.html        # ブラウザ版
```

| 操作 | ターミナル | ブラウザ |
|---|---|---|
| 一時停止・再開 | Space | 画面クリック / Space |
| 2秒移動 | ← → | ← → / シークバー |
| 章移動 | [ ] | 章名 / [ ] |
| 終了 | q / Ctrl-C | |

`nenga` は1ファイルだけで動きます。画面内のコマンドはすべて絵で、実行はしません。`first-dream-2027.html#t=45` で静止画として開けます。

## 端末の表示

ローカル版は80×30以上で再生します。TrueColor・256色では明るいテーマでも作品の背景を暗く保ちます。色が読みづらい場合は `NO_COLOR=1 ./target/release/nenga` で端末の既定色を使えます。モノクロでは点の密度で国旗の赤を表します。`TERM=dumb` と `TERM=unknown` は静止画です。

ローカル・SSH・curl では、絵を80列の原寸で中央に配置し、会話欄を左下に配置します。SSH と curl は80×24以上が必要です。SSH はリサイズに追従します。curl は起動時のヘッダー `X-Terminal-Size` で行数と列数を指定でき、省略時は80×24になります。点字や日本語が表示できない端末ではユーザー名 `ascii`、カーソル移動・行消去が使えない場合は `plain` を選べます。

## 編集と検証

`assets/script.json` に端末の台詞・操作とタイミング、`assets/score.json` に表示情報を収録しています。
`assets/pictures.gz` は160×80点×852フレームのドット素材です。各点1バイトで下位7ビットはパレット番号、最上位ビットは漢字の線を示します。
動きは素材に焼き込み済みです。
Rustの `src/score.rs` と `src/composite.rs` で文字・色・ドットを合成し、`src/export.rs` で各版を書き出します。
素材はビルド時に読み込むので、変更後はルートで以下を実行します。

```sh
cargo run --locked -- export
cargo test --locked
cargo build --release --locked
sh screening/verify-local.sh --playback
```

ローカル再生、SSH配信、書き出し、障害通知にはRustを使用し、Webでの再生とWorkersからのcurl配信にはJavaScriptを使用しています。
結合試験と劇中コマンドのリハーサルにはPythonが必要です。リハーサルは開発用で、再生中には動きません。
公開判定は別途 `sh screening/verify-local.sh --release` で行います。
[配信設定と検証手順](screening/README.md)
