# Google Cloud と Workers の配備手順

既存サイトやメールのDNSを維持したまま、上映用に専用のサブドメインとGoogle Cloudプロジェクトを使用する。

| 入口 | 配信先 | 公開範囲 |
|---|---|---|
| ssh sheep@2027.gapul.net | Compute Engine の固定 IPv4、DNS only | TCP 22、上映専用 |
| https://2027.gapul.net | 同じ IPv4、DNS only | TCP 443、旧URLからWorkersへの転送のみ |
| `curl 2027.gapul.net` | 同じ IPv4（DNS only） | TCP 80 で再生コマンドの案内のみを返却（HTTP のためシェルにパイプしないこと） |
| https://newyear.gapul.net/2027 | Workers Custom Domain | ブラウザにはHTML、curlには端末ストリーム |

curl は `https://newyear.gapul.net/2027/curl` でも再生できる。Wrangler でのビルド時に `stage.sh` が `public/index.html`、`public/_headers`、および高さ24〜30行の7種類の curl 用データを `.dist` に集約する。`run_worker_first` を有効にしており、SSH と curl の期限後もWeb版用に Worker とドメインを維持する。
端末サイズの検証、期限、内部ファイルへの直接アクセス拒否は gate.mjs と stream.mjs で行う。
Google Cloud の停止・送信量制限は Workers に適用されない。

## 2027年1月の運用記録

公開用の設定例では、Google Cloud のプロジェクト ID と予算 ID をサンプル値に置き換えています。

専用プロジェクト `example-nenga-2027` の Debian 12 では、署名照合時に DynamicUser の名前を解決するため `libnss-systemd` が必要。署名検証の省略は禁止。管理用SSH は IAP 経由の 2222 のみ。上映用SSHとHTTPSは個別の動的UIDで動作する。外部Webhookは未設定。

SSH と curl の公開終了は1月8日 0時（JST）。Web版は継続する。VM と起動ディスクは同日 0:15 に削除予定。必要な匿名化済み集計は削除前に退避する。予約IPはVM削除後も残る。先に公開ルールを閉じて `2027` と `curl` の両Aレコードが当該予約IPを指すことを照合し、その2件のみを削除する。DNSのTTL経過後に予約IPを解放する。DNSを残したままIPを解放すると、再割り当て先へ接続されるおそれがある。

## Compute Engine

1. 課金先、予算通知、Compute Engine、IAP、OS Login の API、管理者の IAP トンネル接続と OS Admin Login 権限を確認。固定 IPv4、外向き通信、ログ等の費用を見込む。アプリの送信上限は請求額の上限を保証しない。
2. ローカルで `sh deploy/gcp.sh plan` を確認。承認後に専用プロジェクト ID を GCP_PROJECT に設定して `sh deploy/gcp.sh provision` を一度だけ実行。途中失敗時は作成済み資源を確認する。インスタンスにサービスアカウントは付与しない。
3. `gcloud compute ssh first-dream-2027 --project="$GCP_PROJECT" --zone=us-central1-a --tunnel-through-iap` で初回接続。既存接続を維持し、管理用 sshd の Port を 2222 に移す。ssh.socket の有効化と ListenAddress のポート指定に注意。sshd -t、sshd -T、ss -lntp で確認。別端末から同じコマンドに `--ssh-flag=-p2222` を追加して再接続し、再起動後にも管理用 22 が開いていないことを確認する。IAP 用ファイアウォールも tcp:2222 のみに絞る。
4. README と SIGNING.md の手順で linux/amd64 の署名済みバイナリ、ホスト鍵、2027.gapul.net と curl.gapul.net の SAN 証明書、通知とユニットを設置。DNS-01 用トークンは VM に置かない。VM 内で管理用 2222 と上映専用 22、443 の所有者を確認。旧URL の `https://2027.gapul.net/` はブラウザで302、curl で307、`/curl` は307を確認した。転送先の `https://newyear.gapul.net/2027` と `https://newyear.gapul.net/2027/curl` は期限内に200を確認した。
5. 公開ルールは初期状態で無効。隔離した systemd 環境で現行版の停止・再起動・通知試験を再実施し、検証記録を更新する。検証結果が HOLD の間は有効化しない。公開承認後に DNS と鍵指紋を確認し、VM に first-dream-2027-public タグを追加し、同名の公開ルールのみ有効化する。VM の再作成・修復前には必ず閉じる。
6. 緊急時と上映終了時は `sh deploy/gcp.sh close` で公開ルールを無効化。既存接続は README の手順でサービスと socket を停止。DNS を外し、必要な記録の保全後に VM、ディスク、予約 IP、ファイアウォール、サブネット、VPC を撤去する。停止だけでは予約 IP 等の費用が残る。

## Cloudflare Workers

`screening/` で `(cd .. && cargo run --locked -- export)` を実行し、公開対象を生成。専用ディレクトリには index.html と _headers だけを許可する。`cd deploy/worker` の後、Wrangler 4 で `wrangler deploy --dry-run` を確認。アカウント、ゾーン、未使用のホスト名を照合し、非公開の初回配置は `wrangler deploy`。公開承認後のみ `wrangler deploy --config wrangler.public.jsonc` で独自ドメインを有効化する。公開後は設定を切り替えるだけで非公開に戻るとは限らないため、停止時はダッシュボードで公開経路を削除して確認する。CSP、外部通信の有無、最終フレームを確認。HTML 自動変換や解析スクリプトの挿入は無効にする。

Web は VM の転送枠・アクセス記録とは独立する。両設定の `run_worker_first` を維持し、`node --test gate.test.mjs` で期限判定を確認する。

## 年賀状専用の自動停止

専用プロジェクト example-nenga-2027 の Cloud Billing 予算は、米国太平洋時間の
2026-12-31 から 2027-01-09 未満までを集計する。クレジット控除前の実績額で
200 円から標準メール通知、400 円以上で first-dream-2027 の VM 停止、
500 円以上でプロジェクトの請求先を解除する。500 円以上の通知が先に届けば
直接解除する。Cloudflare Workers は独立している。

予算通知は遅れるため上限保証はない。VM 停止後もディスクと予約 IP は課金され得る。
停止時は自動削除予定を再確認し、IP 解放前に対応する DNS を撤去する。
請求先解除でサービス停止やデータ消失の可能性がある。再開は手動で行う。

Pub/Sub → Eventarc → Workflows は us-central1 の nenga-cost-guard を使う。
guard/stop.yaml の対象と予算 ID は固定。ENFORCE=yes で実行する。
guard/check.py は ENFORCE=no の検証用リビジョンのみで実行可能。
本番トピックへ停止金額のテスト通知を送らない。
