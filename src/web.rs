//! TLS 1.3 playback and an isolated plaintext command hint. Exactly one bounded request per connection, no request bodies.
use crate::{
    film::{Film, closing},
    server::{Stats, Wire},
};
use anyhow::{Result, ensure};
use std::{fs::File, io::BufReader, path::Path, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::{Instant, sleep_until, timeout},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{self, ServerConfig},
};
pub fn tls(cert: &Path, key: &Path) -> Result<TlsAcceptor> {
    let key = rustls_pemfile::private_key(&mut BufReader::new(File::open(key)?))?
        .ok_or_else(|| anyhow::anyhow!("missing TLS key"))?;
    let chain = rustls_pemfile::certs(&mut BufReader::new(File::open(cert)?))
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut cfg = ServerConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(TlsAcceptor::from(Arc::new(cfg)))
}
#[derive(Debug, PartialEq)]
enum Route {
    Error(&'static str),
    Redirect,
    Preview(bool),
    TerminalRedirect(bool),
    Page(bool),
    Stream(bool, u32, u32),
}
const PREVIEW: &str = concat!(
    "<!doctype html><html lang='ja'><head><meta charset='utf-8'>",
    include_str!("social.html"),
    "</head><body><a href='https://newyear.gapul.net/2027'>New Year 2027 — gapul</a></body></html>"
);

fn preview_agent(headers: &[httparse::Header<'_>]) -> bool {
    headers.iter().any(|h| {
        h.name.eq_ignore_ascii_case("user-agent")
            && std::str::from_utf8(h.value).is_ok_and(|ua| {
                let ua = ua.to_ascii_lowercase();
                [
                    "twitterbot",
                    "facebookexternalhit",
                    "discordbot",
                    "slackbot",
                    "linkedinbot",
                    "telegrambot",
                    "line-poker",
                    "whatsapp",
                    "bskybot",
                    "mastodon",
                ]
                .iter()
                .any(|bot| ua.contains(bot))
            })
    })
}
fn preview_headers() -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nVary: User-Agent\r\nContent-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        PREVIEW.len()
    )
}
fn route(data: &[u8], curl_only: bool) -> Option<Route> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    let bad = Some(Route::Error("400 Bad Request"));
    let end = match req.parse(data) {
        Ok(httparse::Status::Partial) => return None,
        Ok(httparse::Status::Complete(n)) => n,
        _ => return bad,
    };
    let mut body = false;
    let mut hosts = 0;
    for h in req.headers.iter() {
        if h.name.eq_ignore_ascii_case("host") && !h.value.is_empty() {
            hosts += 1
        }
        if h.name.eq_ignore_ascii_case("transfer-encoding")
            || h.name.eq_ignore_ascii_case("content-length") && h.value != b"0"
        {
            body = true;
        }
    }
    if req.version != Some(1) || hosts != 1 {
        return bad;
    }
    let head = match req.method {
        Some("GET") => false,
        Some("HEAD") => true,
        _ => return Some(Route::Error("405 Method Not Allowed")),
    };
    if body {
        return Some(Route::Error("404 Not Found"));
    }
    if end != data.len() {
        return bad;
    }
    let shared_host = req.headers.iter().any(|h| {
        h.name.eq_ignore_ascii_case("host")
            && (h.value.eq_ignore_ascii_case(b"2027.gapul.net")
                || h.value.eq_ignore_ascii_case(b"2027.gapul.net:443"))
    });
    let curl = req
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("user-agent") && h.value.starts_with(b"curl/"));
    // stty size prints rows before columns. Never echo header bytes.
    let mut size = None;
    for h in req
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("X-Terminal-Size"))
    {
        let Some((r, c)) = std::str::from_utf8(h.value)
            .ok()
            .and_then(|v| v.split_once(' '))
        else {
            return bad;
        };
        let parse = |v: &str| {
            (v.len() <= 3 && v.bytes().all(|b| b.is_ascii_digit()))
                .then(|| v.parse::<u32>().ok())
                .flatten()
        };
        let (Some(rows @ 24..=256), Some(cols @ 80..=512)) = (parse(r), parse(c)) else {
            return bad;
        };
        if size.replace((cols, rows)).is_some() {
            return bad;
        }
    }
    let (cols, rows) = size.unwrap_or((80, 24));
    Some(match req.path {
        Some("/") if shared_host && preview_agent(req.headers) => Route::Preview(head),
        Some("/") if shared_host && curl && curl_only => Route::TerminalRedirect(head),
        Some("/curl") if curl_only => Route::TerminalRedirect(head),
        Some("/") if shared_host && curl => Route::Stream(head, cols, rows),
        Some("/") if shared_host => Route::Redirect,
        Some("/curl") => Route::Stream(head, cols, rows),
        Some("/") if !curl_only => Route::Page(head),
        _ => Route::Error("404 Not Found"),
    })
}
const MOVED: &str =
    "curl -sN -H \"X-Terminal-Size: $(stty size)\" https://newyear.gapul.net/2027\n";

pub async fn hint(mut conn: Wire, stats: &Stats) -> Result<()> {
    stats.http("hint");
    timeout(Duration::from_secs(4),async {
        let mut buf = [0;4096];
        let mut n=0;
        loop {
            ensure!(n < buf.len(), "header too large");
            let got=conn.read(&mut buf[n..]).await?;
            ensure!(got>0,"eof");
            n+=got;
            if let Some((status,body,head))=hint_response(&buf[..n]) {
                let header=if body == PREVIEW { preview_headers() } else { format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",body.len()) };
                conn.write_all(header.as_bytes()).await?;
                if !head {
                    conn.write_all(body.as_bytes()).await?;
                    stats.bytes(body.len());
                }
                conn.shutdown().await?;
                stats.finish(if body.is_empty() {"rejected"} else {"delivered"});
                return Ok(());
            }
        }
    }).await?
}

fn hint_response(buf: &[u8]) -> Option<(&'static str, &'static str, bool)> {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut req = httparse::Request::new(&mut headers);
    let bad = Some(("400 Bad Request", "", true));
    match req.parse(buf) {
        Ok(httparse::Status::Partial) => return None,
        Ok(httparse::Status::Complete(n)) if n == buf.len() => {}
        _ => return bad,
    }
    let mut hosts = req
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("Host"));
    if req.version != Some(1)
        || !hosts.next().is_some_and(|h| {
            h.value.eq_ignore_ascii_case(b"2027.gapul.net")
                || h.value.eq_ignore_ascii_case(b"2027.gapul.net:80")
        })
        || hosts.next().is_some()
        || req.headers.iter().any(|h| {
            h.name.eq_ignore_ascii_case("Content-Length")
                || h.name.eq_ignore_ascii_case("Transfer-Encoding")
        })
    {
        return bad;
    }
    if req.path != Some("/") || !matches!(req.method, Some("GET" | "HEAD")) {
        return Some(("404 Not Found", "", true));
    }
    let body = if preview_agent(req.headers) {
        PREVIEW
    } else {
        MOVED
    };
    Some(("200 OK", body, req.method == Some("HEAD")))
}
fn headers(route: &Route) -> String {
    let moved = format!(
        "Location: https://newyear.gapul.net/2027/curl\r\nVary: User-Agent\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n",
        MOVED.len()
    );
    let (status, extra) = match *route {
        Route::Preview(_) => return preview_headers(),
        Route::TerminalRedirect(_) => ("307 Temporary Redirect", moved.as_str()),
        Route::Redirect => (
            "302 Found",
            "Location: https://newyear.gapul.net/2027\r\nVary: User-Agent\r\nContent-Length: 0\r\n",
        ),
        Route::Error("405 Method Not Allowed") => (
            "405 Method Not Allowed",
            "Allow: GET, HEAD\r\nContent-Length: 0\r\n",
        ),
        Route::Error(status) => (status, "Content-Length: 0\r\n"),
        Route::Page(_) => ("200 OK", "Content-Type: text/html; charset=utf-8\r\n"),
        Route::Stream(..) => ("200 OK", "Content-Type: text/plain; charset=utf-8\r\n"),
    };
    let policy = crate::export::page_policy();
    format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Security-Policy: {policy}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nPermissions-Policy: camera=(), microphone=(), geolocation=()\r\nConnection: close\r\n\r\n"
    )
}

pub async fn serve(
    io: Wire,
    tls: TlsAcceptor,
    film: Arc<Film>,
    stats: Arc<Stats>,
    curl_only: bool,
) -> Result<()> {
    let (mut conn, request) = timeout(Duration::from_secs(8), async {
        let mut conn = tls.accept(io).await?;
        let mut buf = [0; 8192];
        let mut n = 0;
        loop {
            ensure!(n < buf.len(), "header too large");
            let got = conn.read(&mut buf[n..]).await?;
            ensure!(got > 0, "eof");
            n += got;
            if let Some(request) = route(&buf[..n], curl_only) {
                break Ok::<_, anyhow::Error>((conn, request));
            }
        }
    })
    .await??;
    conn.write_all(headers(&request).as_bytes()).await?;
    let head = match request {
        Route::Preview(head) | Route::TerminalRedirect(head) => {
            if !head {
                let body = if matches!(request, Route::Preview(_)) {
                    PREVIEW
                } else {
                    MOVED
                };
                conn.write_all(body.as_bytes()).await?;
            }
            conn.shutdown().await?;
            return Ok(());
        }
        Route::Redirect | Route::Error(_) => {
            conn.shutdown().await?;
            return Ok(());
        }
        Route::Stream(head, ..) | Route::Page(head) => head,
    };

    if !head {
        if let Route::Stream(_, cols, rows) = request {
            stats.size(cols, rows);
            stats.http("curl");
            let start = Instant::now();
            for i in 0..film.frames.len() {
                sleep_until(start + Duration::from_nanos(i as u64 * 1_000_000_000 / 12)).await;
                let mut data = film.render(i, i.checked_sub(1), cols, rows, false);
                if i + 1 == film.frames.len() {
                    data += &closing(rows)
                }
                stats.validate(&data, cols, rows)?;
                timeout(Duration::from_secs(5), async {
                    conn.write_all(data.as_bytes()).await?;
                    conn.flush().await
                })
                .await??;
                stats.bytes(data.len());
            }
            stats.finish("completed");
        } else {
            stats.http("web");
            let html = crate::export::page();
            conn.write_all(html.as_bytes()).await?;
            stats.bytes(html.len());
            stats.finish("delivered")
        }
    }
    conn.shutdown().await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_hint() {
        let get = b"GET / HTTP/1.1\r\nHost: 2027.gapul.net\r\n\r\n";
        assert_eq!(hint_response(get), Some(("200 OK", MOVED, false)));
        assert_eq!(hint_response(&get[..12]), None);
        assert_eq!(
            hint_response(b"HEAD / HTTP/1.1\r\nHost: 2027.gapul.net:80\r\n\r\n"),
            Some(("200 OK", MOVED, true))
        );
        for r in [
            "GET /x HTTP/1.1",
            "POST / HTTP/1.1",
            "GET / HTTP/1.1\r\nHost: other",
            "GET / HTTP/1.1\r\nContent-Length: 3",
        ] {
            assert_eq!(
                hint_response(format!("{r}\r\nHost: 2027.gapul.net\r\n\r\n").as_bytes())
                    .unwrap()
                    .1,
                ""
            );
        }
    }

    #[test]
    fn terminal_size() {
        for (value, expected) in [
            ("40 120", Route::Stream(false, 120, 40)),
            ("256 512", Route::Stream(false, 512, 256)),
            ("24 513", Route::Error("400 Bad Request")),
            ("23 80", Route::Error("400 Bad Request")),
            ("24 80x", Route::Error("400 Bad Request")),
            (
                "24 80\r\nX-Terminal-Size: 24 80",
                Route::Error("400 Bad Request"),
            ),
        ] {
            let req = format!(
                "GET / HTTP/1.1\r\nHost: 2027.gapul.net\r\nUser-Agent: curl/8\r\nX-Terminal-Size: {value}\r\n\r\n"
            );
            assert_eq!(route(req.as_bytes(), false), Some(expected));
        }
    }
    #[test]
    fn social_card() {
        for method in ["GET", "HEAD"] {
            let request = format!(
                "{method} / HTTP/1.1\r\nHost: 2027.gapul.net\r\nUser-Agent: Twitterbot/1.0\r\n\r\n"
            );
            let head = method == "HEAD";
            assert_eq!(
                hint_response(request.as_bytes()),
                Some(("200 OK", PREVIEW, head))
            );
            assert_eq!(route(request.as_bytes(), true), Some(Route::Preview(head)));
        }
        assert!(PREVIEW.contains("https://newyear.gapul.net/2027/sunrise.png"));
        assert!(!PREVIEW.contains("description"));
    }

    #[test]
    fn shared_host() {
        for (ua, expected) in [
            ("curl/8.0", Route::TerminalRedirect(false)),
            ("Mozilla/5.0", Route::Redirect),
        ] {
            let req = format!("GET / HTTP/1.1\r\nHost: 2027.gapul.net\r\nUser-Agent: {ua}\r\n\r\n");
            assert_eq!(route(req.as_bytes(), true), Some(expected));
        }
        assert!(headers(&Route::Redirect).contains("Location: https://newyear.gapul.net/2027\r\n"));
    }

    #[test]
    fn strict_routes() {
        for (path, only, expected) in [
            ("/curl", true, Route::TerminalRedirect(false)),
            ("/curl", false, Route::Stream(false, 80, 24)),
            ("/", true, Route::Error("404 Not Found")),
            ("/", false, Route::Page(false)),
            ("/curl?a", false, Route::Error("404 Not Found")),
        ] {
            assert_eq!(
                route(
                    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes(),
                    only
                ),
                Some(expected)
            );
        }
        assert_eq!(
            route(
                b"GET /curl HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n",
                false
            ),
            Some(Route::Error("404 Not Found"))
        );
    }

    #[test]
    fn error_headers_and_body_rejection() {
        for (method, payload, expected) in [
            ("GET", "Content-Length: 2\r\n\r\nab", "404 Not Found"),
            (
                "HEAD",
                "Transfer-Encoding: chunked\r\n\r\n",
                "404 Not Found",
            ),
            (
                "POST",
                "Content-Length: 2\r\n\r\nab",
                "405 Method Not Allowed",
            ),
            ("GET", "\r\nextra", "400 Bad Request"),
        ] {
            let req = format!("{method} / HTTP/1.1\r\nHost: localhost\r\n{payload}");
            let result = route(req.as_bytes(), false).unwrap();
            assert_eq!(result, Route::Error(expected));
            let response = headers(&result);
            assert_eq!(response.contains("Allow: GET, HEAD\r\n"), method == "POST");
            assert!(response.contains("Content-Length: 0\r\n"));
            let success = headers(&Route::Page(false));
            let (_, common) = success.split_once("Content-Security-Policy:").unwrap();
            assert!(response.ends_with(&format!("Content-Security-Policy:{common}")));
        }
    }
}
