# 異常終了の HTTPS 通知（任意）

既定では外部送信しない。配信サービスの OnFailure で起動する root の screening-alarm@ に下記の drop-in を導入すると、ロック・ローカル通知処理の終了後に、別の動的ユーザーが HTTPS POST を試みる。Wants と After のみで連携するので、通知の失敗やタイムアウトはロックを解除せず、ロック処理も待たせない。ロック処理自体が失敗しても通知を試みるため、通知だけでロックの成否を判断しない。

本文は次のいずれかで、Content-Type は application/json。アクセス情報、障害の詳細、ログは含めない。通知先には送信元 IP が見える。正常終了、予算警告、電源断は対象外。永続キューはなく、不達や重複があり得る。

```json
{"event":"screening_failed","service":"screening"}
```
```json
{"event":"screening_failed","service":"screening-web"}
```

## 導入

README の配備後、専用の受信先と OS の信頼する TLS 証明書を用意する。配信機からの DNS 解決と受信先への HTTPS 通信が必要。通知先は TLS 1.3 と HTTP/1.1 に対応し、URL は ASCII で指定する。ユーザー情報やフラグメントは使えない。配備先と同じ CPU・互換のシステムライブラリを持つ Linux ビルド機の `screening/` で実行する。

```sh
set -eu
cargo test --locked --bin screening-notify
cargo build --release --locked --bin screening-notify --target-dir ../target
install -m755 ../target/release/screening-notify ./screening-notify
sh deploy/sign-release.sh ~/.ssh/screening_release ./screening-notify
```

[署名手順](SIGNING.md) の公開鍵と検証ツールを設置し、screening-notify と screening-notify.sig を転送する。配備先で root として実行する。URL は秘密情報として扱う。秘密管理ツールで /etc/screening-notify/webhook に HTTPS URL だけを1行で配置する。所有者は root、モードは 0600。引数、環境変数、シェル履歴、リポジトリに URL を置かない。専用の送信権限のみを持つ URL を使う。

```sh
install -d -m700 /etc/screening-notify
install -Dm755 screening-notify /usr/local/libexec/screening-notify
install -m644 screening-notify.sig /usr/local/libexec/
/usr/local/libexec/verify-screening screening-notify
install -m644 deploy/screening-notify@.service /etc/systemd/system/
# ここまでに上記の秘密ファイルを配置する
test -s /etc/screening-notify/webhook || exit 1
install -Dm644 deploy/notify.conf /etc/systemd/system/screening-alarm@.service.d/notify.conf
systemctl daemon-reload
systemd-analyze verify screening-alarm@screening.service screening-notify@screening.service screening-alarm@screening-web.service screening-notify@screening-web.service
systemctl show screening-alarm@screening.service screening-alarm@screening-web.service -p Wants
```

通知 unit のみが LoadCredential で URL を読み取る。プロキシ環境変数を使わず、リダイレクトは追わない。1回5秒、通信エラー・429・5xx は1秒後、さらに2秒後に再試行し、合計最大3回。起動の制限時間は22秒。2xx のみ成功。応答本文や URL を含む可能性のあるエラーは記録しない。結果は管理側で確認する。

```sh
journalctl -u 'screening-notify@*.service'
```

無効化する場合は追加した notify.conf を外し、systemctl daemon-reload を実行する。すでに開始した通知は完了する場合がある。不要となった URL は受信側で失効させる。
