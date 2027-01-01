const page = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>New Year 2027 — Usage Notes, Disclaimer, and Privacy Policy</title><style>body{margin:auto;max-width:42rem;padding:3rem 6%;font:1rem/1.9 system-ui,sans-serif;background:#10100f;color:#eee8d9;overflow-wrap:anywhere}h1{font-size:1.5rem;line-height:1.5}h2{font-size:1.2rem;margin-top:2.2rem}a,code{color:#ffc58c}a{text-underline-offset:.22em}</style>
<main>
<h1>New Year 2027 — Usage Notes, Disclaimer, and Privacy Policy</h1>
<p>This page summarizes the usage notes, disclaimer, and privacy policy for "New Year 2027," a New Year's card project operated by gapul (established January 1, 2027). It is provided for informational purposes only; accessing or using this project does not constitute agreement to any terms.</p>
<p>Delivery via SSH and curl is scheduled to remain available until 00:00 JST on January 8, 2027. The web version is planned to remain available thereafter.</p>
<h2>Usage Notes</h2>
<p>Commands shown on screen within the project are visual effects only. Because SSH and curl delivery use terminal control sequences to clear the screen, run them in a new tab or window to avoid losing ongoing work, and use an up-to-date terminal application. Do not pass the contents of the HTTP guide page or the output from SSH or curl directly to a shell for execution. If you are uncomfortable running this in a terminal, please use the web version instead.</p>
<p>When connecting via SSH, verify that the server's ED25519 host key matches <code>SHA256:ss2KO91Fu4xRqU6w4D2Y5+lQyg6GEs2yGejDESNVOrQ</code>. If you see a key mismatch or similar warning, or if you are prompted for a password, disconnect immediately. Disabling forwarding features such as port forwarding and agent forwarding is also recommended when connecting via SSH.</p>
<h2>Disclaimer</h2>
<p>This project is provided free of charge and may be suspended, modified, or discontinued without notice. No warranties of any kind are made regarding its operation or security.</p>
<p>The operator is not liable for any damages arising from the use of or inability to use this project due to causes not attributable to the operator. Nothing in this notice excludes any liability imposed on the operator under applicable law.</p>
<h2>Privacy Policy</h2>
<p>This project processes information necessary for connections in order to deliver the project, understand usage, prevent abuse, and respond to incidents.</p>
<p>SSH delivery, redirects from the old URL, and the HTTP guide page running on Google Cloud process client IP addresses, but raw IP addresses are not recorded in application logs. Instead, a daily rotating identifier generated with a keyed hash of the date and IP address is recorded along with the session ID, timestamp, outcome, duration, and transfer volume. For SSH connections, terminal rows, columns, and frame count are also recorded. The dedicated journal storing these records is configured with a 7-day retention period and a 32 MB limit, though actual retention and storage size may vary due to log rotation.</p>
<p>The web version and curl delivery running on Cloudflare Workers process client IP addresses, request information, and optional terminal dimensions sent when using curl. No custom access logs are stored; only aggregated statistics are used. This project does not use its own cookies, advertisements, or third-party analytics tags.</p>
<p>Separately, the underlying cloud providers may record and process traffic logs and related data in accordance with their own policies and retention periods. For details, see the <a href="https://www.cloudflare.com/privacypolicy/">Cloudflare Privacy Policy</a> and the <a href="https://cloud.google.com/terms/cloud-privacy-notice">Google Cloud Privacy Notice</a>.</p>
<h2>Contact</h2>
<p>For inquiries about this project, removal requests, or security reports, please contact <a href="https://x.com/gapul1729">the author's X account (@gapul1729)</a>. When reaching out, do not include personal information or vulnerability details in public spaces such as replies.</p>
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
