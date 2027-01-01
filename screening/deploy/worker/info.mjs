const page = `<!doctype html><html lang="ja"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>New Year 2027 利用上の注意・免責事項・プライバシーポリシー</title><style>body{margin:auto;max-width:42rem;padding:3rem 6%;font:1rem/1.9 system-ui,sans-serif;background:#10100f;color:#eee8d9;overflow-wrap:anywhere}h1{font-size:1.5rem;line-height:1.5}h2{font-size:1.2rem;margin-top:2.2rem}a,code{color:#ffc58c}a{text-underline-offset:.22em}</style>
<main>
<h1>New Year 2027 利用上の注意・免責事項・プライバシーポリシー</h1>
<p>本ページは、gapulが運営する年賀状作品「New Year 2027」の利用上の注意、免責事項、およびプライバシーポリシーをまとめたものです（2027年1月1日制定）。本ページは利用にあたっての案内であり、本作品へのアクセスや利用をもって何らかの規約への同意とみなすものではありません。</p>
<p>SSHおよびcurlによる配信は、2027年1月8日0時（JST）までの公開を予定しています。Web版はその後も継続して公開する予定です。</p>
<h2>利用上の注意</h2>
<p>作品内の画面に表示されるコマンドは演出です。SSHおよびcurlによる表示では端末制御を用いて画面を消去するため、作業中の表示が失われないよう新しいタブやウィンドウで実行し、更新済みの端末アプリをご利用ください。また、HTTP案内ページの内容やSSH・curlの出力をそのままシェルに渡して実行しないでください。端末での実行に不安がある場合は、Web版をご利用ください。</p>
<p>SSH接続時は、接続先のホスト鍵がED25519の <code>SHA256:ss2KO91Fu4xRqU6w4D2Y5+lQyg6GEs2yGejDESNVOrQ</code> であることを照合してください。鍵の不一致などの警告が表示された場合やパスワードの入力を求められた場合は、直ちに接続を中止してください。なお、SSH接続ではポート転送やエージェント転送などの転送機能を無効にすることを推奨します。</p>
<h2>免責事項</h2>
<p>本作品は無償で提供しており、予告なく中断、変更、または終了する場合があります。本作品の動作および安全性についてはいかなる保証も行いません。</p>
<p>本作品の利用または利用不能によって生じた損害のうち、運営者の責めに帰すことができない事由によるものについて、運営者は責任を負いません。なお、この定めは、法令に基づき運営者が負うべき責任を排除するものではありません。</p>
<h2>プライバシーポリシー</h2>
<p>本作品では、作品の配信、利用状況の把握、不正利用の防止および障害対応を目的として、接続に必要な情報を処理します。</p>
<p>Google Cloud上で稼働するSSH配信、旧URLからの転送、およびHTTP案内では接続元のIPアドレスを処理しますが、アプリケーションログに生のIPアドレスは記録しません。代わりに日付とIPアドレスから鍵付きハッシュで生成した日替わり識別子を用い、セッションID、日時、結果、所要時間、転送量を記録します。SSH接続については、これらに加えて端末の行数・列数およびフレーム数を記録します。これらを記録する専用のjournalは保存期間7日・上限32MBに設定していますが、ローテーションにより実際の保持期間や容量は前後する場合があります。</p>
<p>Cloudflare Workers上で稼働するWeb版およびcurl配信では、接続元のIPアドレス、リクエスト情報、およびcurl利用時に任意で送信される端末サイズを処理します。独自のアクセスログの保存は行わず、集計された統計情報のみを利用します。また、本作品独自のCookie、広告、外部の解析タグは使用していません。</p>
<p>上記とは別に、利用している各クラウド事業者側で通信ログ等が記録・処理される場合があり、その取り扱いや保存期間は各事業者の定めによります。詳細は<a href="https://www.cloudflare.com/privacypolicy/">Cloudflare プライバシーポリシー</a>および<a href="https://cloud.google.com/terms/cloud-privacy-notice">Google Cloud プライバシーに関するお知らせ</a>をご確認ください。</p>
<h2>お問い合わせ</h2>
<p>本作品に関するお問い合わせ、削除のご相談、および安全上の連絡は、<a href="https://x.com/gapul1729">作者のXアカウント（@gapul1729）</a>へご連絡ください。ご連絡の際、リプライなどの公開の場には個人情報や脆弱性の詳細を記載しないでください。</p>
<a href="/2027">New Year 2027</a></main></html>`;

export function info(method) {
  return new Response(method === 'HEAD' ? null : page, {
    headers: {
      'Content-Type': 'text/html; charset=utf-8',
      'Cache-Control': 'no-store',
      'Referrer-Policy': 'no-referrer',
      'X-Content-Type-Options': 'nosniff',
      'Content-Security-Policy': "default-src 'none'; style-src 'sha256-K9xNdqNUtCnRStUKpBEZGHiFAkIoT1xJkAmp/mGkHrU='; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
    }
  });
}
