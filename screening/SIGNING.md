# 上映バイナリの署名と起動前検証

SSH と HTTPS は同じ Linux バイナリを使う。両方でロック作成・同期後に動的ユーザーで署名を確認する。失敗すると上映を開始せず、異常停止時のロックと通知の対象になる。VPS は GNU stat と /usr/bin/ssh-keygen の -Y verify が必要。検証時は動的ユーザーの名前解決のためローカル UNIX ソケットへの接続を許可し、配信本体は接続受理前に seccomp で新規接続を禁止する。通知ツールは別の署名名前空間を使用し、両者の署名は交換できない。手動でバイナリを直接起動すると検証を経由しない。

## 初回だけ行う鍵の固定

開発機で専用の Ed25519 鍵を作り、強いパスフレーズを設定する。署名用秘密鍵は開発機で管理し、VPS には公開鍵だけを渡す。

```sh
ssh-keygen -t ed25519 -f ~/.ssh/screening_release
ssh-keygen -lf ~/.ssh/screening_release.pub
```

VPS の root で転送した screening_release.pub の指紋を `ssh-keygen -lf screening_release.pub` で表示し、信頼できる別経路で開発機の SHA256 指紋と照合する。一致を確認してから、公開鍵の種類と本体だけで許可リストを作る。既存の許可リストはリリース更新時に置き換えない。

```sh
set -eu
install -d -o root -g root -m 0755 /etc/screening-trust
trust=/etc/screening-trust/allowed_signers
test ! -e "$trust"
awk 'NR == 1 && $1 == "ssh-ed25519" && NF >= 2 {
    print "screening-release namespaces=\"screening-release-v1,screening-notify-v1\"", $1, $2
    ok=1
} END { if (!ok || NR != 1) exit 1 }' screening_release.pub > allowed_signers
install -o root -g root -m 0644 allowed_signers "$trust"
```

## ビルドごとの作業

README の Linux 向けビルド後、開発機で実行する。既存の .sig がある場合は新しい出力先を使う。

```sh
sh deploy/sign-release.sh ~/.ssh/screening_release ./screening
```

管理経路で screening、screening.sig、deploy/ を転送する。検証スクリプトと unit は信頼済みの構成として別途内容を照合する。更新時は稼働中の両サービスと対応する socket を先に停止する。VPS の root で専用の作業ディレクトリから以下を実行する。

```sh
set -eu
install -d -o root -g root -m 0755 /usr/local/libexec
install -o root -g root -m 0755 deploy/verify-screening /usr/local/libexec/
install -o root -g root -m 0644 screening.sig /usr/local/libexec/
install -o root -g root -m 0755 screening /usr/local/libexec/
/usr/local/libexec/verify-screening
```

検証成功後に README の unit 設置・起動へ進む。検証対象の親ディレクトリは / を含め root:root の 0755、実行ファイルは 0755、署名と許可リストは 0644 が必要。シンボリックリンクは拒否する。既存の OS の設定が異なる場合は原因を確認し、共有ディレクトリの権限を一括変更しない。

## 確認と限界

`sh deploy/test-signing.sh` は一時ディレクトリで所有者と検査パスをテスト用に置き換え、一時鍵で正常系、改変、署名欠落、危険な権限、リンクを試す。隔離した Linux 検証機では、署名を退避した状態で各 unit の起動が失敗し、ロックが残り待受が閉じることも確認する。復旧は README に従う。

署名はバイナリ全体を対象とする。過去の正規版への差し戻し、起動後のメモリ変更、root や署名鍵の侵害、設定ファイルの改変は検出対象外。検証から起動までの間も管理者が配備ファイルを変更しない前提で運用する。
