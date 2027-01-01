//! Optional, separate systemd oneshot. Never print credentials, response bodies
//! or errors (which may contain the webhook URL). Never start a subprocess.
use anyhow::{Result, ensure};
use std::{
    env,
    fs::File,
    io::{BufReader, Read},
    net::Ipv6Addr,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, pki_types::ServerName},
};

const MAX_HEADERS: usize = 16 * 1024;
const MAX_URL: u64 = 8192;

struct Notification {
    host: String,
    port: u16,
    server_name: ServerName<'static>,
    request: String,
}

impl Notification {
    fn new(service: &str, endpoint: &str) -> Option<Self> {
        let body = match service {
            "screening" => r#"{"event":"screening_failed","service":"screening"}"#,
            "screening-web" => r#"{"event":"screening_failed","service":"screening-web"}"#,
            "screening-hint" => r#"{"event":"screening_failed","service":"screening-hint"}"#,
            _ => return None,
        };
        // Accept only an ASCII HTTPS authority plus an optional path and query.
        // No URL decoding, proxy configuration, userinfo or fragment is involved.
        let url = endpoint.strip_prefix("https://")?;
        if !url.bytes().all(|b| b.is_ascii_graphic()) || url.contains(['#', '\\']) {
            return None;
        }
        let (authority, target) = url.split_at(url.find(['/', '?']).unwrap_or(url.len()));
        let (host, suffix) = if let Some(v6) = authority.strip_prefix('[') {
            let (addr, rest) = v6.split_once(']')?;
            addr.parse::<Ipv6Addr>().ok()?;
            (addr, rest)
        } else {
            authority.split_at(authority.find(':').unwrap_or(authority.len()))
        };
        let port = if suffix.is_empty() {
            443
        } else {
            let digits = suffix.strip_prefix(':')?;
            if !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            digits.parse::<u16>().ok().filter(|p| *p != 0)?
        };
        let server_name = ServerName::try_from(host.to_owned()).ok()?;
        let slash = if target.starts_with('/') { "" } else { "/" };
        let request = format!(
            "POST {slash}{target} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        Some(Self {
            host: host.into(),
            port,
            server_name,
            request,
        })
    }

    async fn send(&self, tls: &TlsConnector) -> Result<u16> {
        let socket = TcpStream::connect((self.host.as_str(), self.port)).await?;
        let mut conn = tls.connect(self.server_name.clone(), socket).await?;
        conn.write_all(self.request.as_bytes()).await?;
        conn.flush().await?;
        status(conn).await
    }
}

async fn status(mut input: impl AsyncRead + Unpin) -> Result<u16> {
    let mut buf = [0u8; MAX_HEADERS];
    let mut used = 0;
    loop {
        ensure!(used < buf.len(), "oversized response headers");
        let n = input.read(&mut buf[used..]).await?;
        ensure!(n != 0, "truncated response headers");
        used += n;
        if buf[used.saturating_sub(n + 3)..used]
            .windows(4)
            .any(|s| s == b"\r\n\r\n")
        {
            let mut headers = [httparse::EMPTY_HEADER; 128];
            let mut response = httparse::Response::new(&mut headers);
            ensure!(
                response.parse(&buf[..used])?.is_complete(),
                "incomplete headers"
            );
            return response
                .code
                .ok_or_else(|| anyhow::anyhow!("missing status code"));
        }
    }
}

fn system_tls() -> Result<TlsConnector> {
    // Use the deployment OS's CA bundle. Do not read endpoint-specific overrides.
    let roots = [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/ssl/certs/ca-bundle.crt",
        "/etc/ssl/cert.pem",
        "/etc/pki/tls/certs/ca-bundle.crt",
    ]
    .iter()
    .find_map(|path| File::open(path).ok())
    .ok_or_else(|| anyhow::anyhow!("missing CA bundle"))?;
    let mut store = RootCertStore::empty();
    let mut reader = BufReader::new(roots);
    let certs = rustls_pemfile::certs(&mut reader).collect::<std::io::Result<Vec<_>>>()?;
    store.add_parsable_certificates(certs);
    ensure!(!store.is_empty(), "no trust anchors");
    let config = ClientConfig::builder()
        .with_root_certificates(store)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

async fn deliver<F: Future<Output = Result<u16>>, D: Future<Output = ()>>(
    mut send: impl FnMut() -> F,
    mut delay: impl FnMut(Duration) -> D,
) -> bool {
    for attempt in 0..3 {
        if attempt > 0 {
            delay(Duration::from_secs(attempt)).await;
        }
        match timeout(Duration::from_secs(5), send()).await {
            Ok(Ok(200..=299)) => return true,
            Ok(Ok(429 | 500..=599)) | Ok(Err(_)) | Err(_) => continue,
            Ok(Ok(_)) => return false, // no redirects, including 307 and 308
        }
    }
    false
}

async fn run() -> Result<bool> {
    let mut args = env::args_os().skip(1);
    let service = args.next().ok_or_else(|| anyhow::anyhow!("missing unit"))?;
    ensure!(args.next().is_none(), "unexpected arguments");
    let dir = PathBuf::from(env::var_os("CREDENTIALS_DIRECTORY").unwrap_or_default());
    ensure!(dir.is_absolute(), "invalid credential directory");
    let mut secret = String::new();
    File::open(dir.join("webhook"))?
        .take(MAX_URL + 1)
        .read_to_string(&mut secret)?;
    ensure!(secret.len() <= MAX_URL as usize, "oversized credential");
    let hook = Notification::new(service.to_str().unwrap_or_default(), secret.trim())
        .ok_or_else(|| anyhow::anyhow!("invalid notification"))?;
    let tls = system_tls()?;
    Ok(deliver(|| hook.send(&tls), sleep).await)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if matches!(run().await, Ok(true)) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;

    #[test]
    fn fixed_payload_and_authority() {
        for service in ["screening", "screening-web", "screening-hint"] {
            let n = Notification::new(service, "https://[::1]:4443/hook?token=abc%20def").unwrap();
            assert_eq!(n.host, "::1");
            assert_eq!(n.port, 4443);
            let (header, body) = n.request.split_once("\r\n\r\n").unwrap();
            assert_eq!(
                body,
                format!(r#"{{"event":"screening_failed","service":"{service}"}}"#)
            );
            assert_eq!(
                header,
                format!(
                    "POST /hook?token=abc%20def HTTP/1.1\r\nHost: [::1]:4443\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close",
                    body.len()
                )
            );
        }
        let n = Notification::new("screening", "https://example.invalid?key=value").unwrap();
        assert!(n.request.starts_with("POST /?key=value HTTP/1.1\r\n"));
        assert_eq!(n.port, 443);
    }

    #[test]
    fn invalid_input_never_reaches_transport() {
        assert!(Notification::new("other", "https://example.invalid").is_none());
        for url in [
            "http://example.invalid",
            "https:///missing",
            "https://user@example.invalid",
            "https://host/#part",
            "https://host:0",
            "https://host:+42",
            "https://host:65536",
            "https://[::1]x",
            "https://host/\r\nBad: value",
            "https://host/path with spaces",
            "https://host\\path",
            "https://host\n/secret",
        ] {
            assert!(Notification::new("screening", url).is_none());
        }
    }

    #[tokio::test]
    async fn response_is_bounded() {
        assert_eq!(
            status(&b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /other\r\n\r\n"[..])
                .await
                .unwrap(),
            307
        );
        assert!(status(&b"HTTP/1.1 200"[..]).await.is_err());
        assert!(status(&vec![b'a'; MAX_HEADERS + 1][..]).await.is_err());
    }

    #[tokio::test]
    async fn retry_only_on_transient_errors() {
        for (code, want, count) in [
            (204, true, 1),
            (302, false, 1),
            (307, false, 1),
            (401, false, 1),
            (429, false, 3),
            (503, false, 3),
        ] {
            let mut calls = 0;
            let mut delays = vec![];
            let ok = deliver(
                || {
                    calls += 1;
                    ready(Ok(code))
                },
                |d| {
                    delays.push(d.as_secs());
                    ready(())
                },
            )
            .await;
            assert_eq!((ok, calls), (want, count));
            assert_eq!(delays, (1..count).collect::<Vec<_>>());
        }
        let mut replies = [Err(anyhow::anyhow!("offline")), Ok(429), Ok(204)].into_iter();
        assert!(deliver(|| ready(replies.next().unwrap()), |_| ready(())).await);
        assert!(replies.next().is_none());
    }
}
