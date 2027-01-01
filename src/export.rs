//! The same lossless cell score drives the editable HTML, SSH and web releases.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use flate2::{Compression, write::GzEncoder};
use ring::digest::{SHA256, digest};
use std::{
    fmt::Write as _,
    fs,
    io::{Read, Write},
    path::Path,
};
const SCORE: &str = include_str!("../assets/score.json");

const SCRIPT: &str = include_str!("../screening/player.js");
const STYLE: &str = "body{margin:0;background:#0a0a09;color:#ede9dc;display:grid;place-items:center;height:100dvh}canvas{width:min(96vw,127dvh,1200px);height:auto}";
fn hash(s: &str) -> String {
    format!("'sha256-{}'", B64.encode(digest(&SHA256, s.as_bytes())))
}
pub fn page_policy() -> String {
    format!(
        "default-src 'none'; img-src data:; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; script-src {}; style-src {}",
        hash(SCRIPT),
        hash(STYLE)
    )
}
pub fn page() -> String {
    page_from(include_bytes!("../screening/frames.json.gz"))
}
fn page_from(archive: &[u8]) -> String {
    let policy = page_policy().replace(" frame-ancestors 'none';", "");
    let data = B64.encode(archive);
    format!(
        r#"<!doctype html><html lang="ja"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="{policy}"><meta name="viewport" content="width=device-width,initial-scale=1"><title>2027</title><link rel="icon" href="data:,"><style>{STYLE}</style><body><canvas width="1920" height="1440" aria-label="2027年の年賀状 — 年越しのターミナルアニメーション" data-film="{data}"></canvas><noscript>再生にはJavaScriptが必要です。</noscript><script>{SCRIPT}</script></body></html>"#
    )
}
fn local(cells: &[u8]) -> String {
    include_str!("../player.template.html")
        .replace("/*META*/null", SCORE.trim())
        .replace("/*DATA*/", &B64.encode(cells))
}
fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

fn render_score(mut reader: &[u8]) -> Result<Vec<Vec<String>>> {
    const N: usize = 80 * 30;
    let meta: serde_json::Value = serde_json::from_str(SCORE)?;
    let palette = meta["palette"]
        .as_array()
        .context("palette")?
        .iter()
        .map(|v| {
            let rgb =
                u32::from_str_radix(v.as_str().context("color")?.trim_start_matches('#'), 16)?;
            Ok(format!(
                "\x1b[38;2;{};{};{}m",
                rgb >> 16,
                (rgb >> 8) & 255,
                rgb & 255
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut last = [0u8; N * 3];
    let mut delta = [0u8; N * 3];
    let mut frames = Vec::new();
    for _ in 0..852 {
        reader.read_exact(&mut delta)?;
        for (a, b) in last.iter_mut().zip(delta) {
            *a ^= b
        }
        let mut rows = Vec::with_capacity(30);
        for y in 0..30 {
            let mut line = String::new();
            let mut ink = 0;
            for i in y * 80..(y + 1) * 80 {
                let code = u16::from_le_bytes([last[i], last[N + i]]);
                if code == 0 {
                    continue;
                }
                let style = last[2 * N + i];
                let ch = if style & 64 != 0 {
                    '█'
                } else {
                    char::from_u32(code as u32).context("codepoint")?
                };
                ensure!(!ch.is_control(), "control in score");
                let color = match style & 15 {
                    0 => 4,
                    c => c,
                };
                if ink == 0 || ch != ' ' && color != ink {
                    line += palette.get(color as usize).context("palette index")?;
                    ink = color
                }
                line.push(ch)
            }
            line.truncate(line.trim_end().len());
            line += "\x1b[K";
            rows.push(line);
        }
        frames.push(rows);
    }
    ensure!(reader.read(&mut [0])? == 0, "trailing score data");
    frames.push(frames.last().unwrap().clone());
    Ok(frames)
}

fn worker(frames: &[Vec<String>]) -> Result<(String, String)> {
    let mut colors = Vec::new();
    let mut changes = Vec::new();
    for (idx, frame) in frames.iter().enumerate() {
        let mut delta = Vec::new();
        for (y, row) in frame.iter().enumerate() {
            if idx > 0 && frames[idx - 1][y] == *row {
                continue;
            }
            let mut runs = Vec::new();
            let mut width = 0;
            for part in row
                .strip_suffix("\x1b[K")
                .context("row")?
                .split("\x1b[38;2;")
                .skip(1)
            {
                let (rgb, text) = part.split_once('m').context("sgr")?;
                if text.is_empty() {
                    continue;
                }
                let rgb = rgb
                    .split(';')
                    .map(str::parse::<u8>)
                    .collect::<Result<Vec<_>, _>>()?;
                ensure!(rgb.len() == 3, "invalid color");
                width += text
                    .chars()
                    .map(|ch| if ch as u32 >= 0x2e80 { 2 } else { 1 })
                    .sum::<usize>();
                let id = colors.iter().position(|v| v == &rgb).unwrap_or_else(|| {
                    colors.push(rgb);
                    colors.len() - 1
                });
                runs.push((format!("c{id}"), text));
            }
            ensure!(width <= 80, "overlong row");
            delta.push((y, runs));
        }
        changes.push(delta);
    }
    let data = B64.encode(gzip(&serde_json::to_vec(&changes)?)?);
    let script = include_str!("../screening/deploy/worker/player.js");
    let mut style = include_str!("../screening/deploy/worker/style.css").replace(
        "{{font}}",
        &B64.encode(include_bytes!("../screening/deploy/worker/dots.woff")),
    );
    for (i, c) in colors.iter().enumerate() {
        write!(
            style,
            ".c{i}{{color:#{:02x}{:02x}{:02x}}}",
            c[0], c[1], c[2]
        )?
    }
    let policy = format!(
        "default-src 'none'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'; script-src {}; style-src {}",
        hash(script),
        hash(&style)
    );
    let icon = B64.encode(include_bytes!("../screening/deploy/worker/sheep.svg"));
    let html = format!(
        r##"<!doctype html><html lang="ja"><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{policy}">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>New Year 2027 — gapul</title>
<link rel="canonical" href="https://newyear.gapul.net/2027">
<link rel="icon" type="image/svg+xml" href="data:image/svg+xml;base64,{icon}">
<meta name="theme-color" content="#0a0a09">
<meta property="og:type" content="website">
<meta property="og:title" content="New Year 2027 — gapul">
<meta property="og:url" content="https://newyear.gapul.net/2027">
<meta property="og:image" content="https://newyear.gapul.net/2027/sunrise.png">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="水面に反射する赤い初日の出と白い羊たちのドット絵">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="New Year 2027 — gapul">
<meta name="twitter:image" content="https://newyear.gapul.net/2027/sunrise.png">
<meta name="twitter:image:alt" content="水面に反射する赤い初日の出と白い羊たちのドット絵">
<style>{style}</style>
<body><pre aria-label="2027年の年賀状" data-changes="{data}"></pre>
<a href="/2027/info">利用上の注意・免責事項・プライバシーポリシー</a>
<noscript>再生にはJavaScriptが必要です。</noscript><script>{script}</script></body></html>"##
    );
    let headers = format!(
        "/*\n  Content-Security-Policy: {policy}; frame-ancestors 'none'\n  X-Content-Type-Options: nosniff\n  X-Frame-Options: DENY\n  Referrer-Policy: no-referrer\n  Permissions-Policy: camera=(), microphone=(), geolocation=()\n  Cache-Control: no-store\n"
    );
    Ok((html, headers))
}
pub fn export(root: &Path) -> Result<()> {
    let cells = crate::score::cells()?;
    let frames = render_score(&cells)?;
    let (html, headers) = worker(&frames)?;
    let out = root.join("screening/deploy/worker/public");
    ensure!(!out.is_symlink(), "unexpected public symlink");
    fs::create_dir_all(&out)?;
    for entry in fs::read_dir(&out)? {
        let e = entry?;
        ensure!(
            e.file_type()?.is_file()
                && matches!(e.file_name().to_str(), Some("index.html" | "_headers")),
            "unexpected public files"
        )
    }
    let existing = include_bytes!("../screening/frames.json.gz");
    let mut archive = Vec::new();
    flate2::read::GzDecoder::new(&existing[..]).read_to_end(&mut archive)?;
    let old: Vec<Vec<String>> = serde_json::from_slice(&archive)?;
    let data = if old == frames {
        existing.to_vec()
    } else {
        gzip(&serde_json::to_vec(&frames)?)?
    };
    fs::write(root.join("screening/2027.html"), page_from(&data))?;
    fs::write(root.join("screening/frames.json.gz"), data)?;
    fs::write(
        root.join("first-dream-2027.html"),
        local(&crate::score::pack(&cells)?),
    )?;
    fs::write(out.join("index.html"), html)?;
    fs::write(out.join("_headers"), headers)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cell_matches_the_release() {
        let cells = crate::score::cells().unwrap();
        assert!(
            local(&crate::score::pack(&cells).unwrap()) == include_str!("../first-dream-2027.html")
        );
        assert!(page() == include_str!("../screening/2027.html"));
        let frames = render_score(&cells).unwrap();
        let (html, headers) = worker(&frames).unwrap();
        assert!(html == include_str!("../screening/deploy/worker/public/index.html"));
        assert!(headers == include_str!("../screening/deploy/worker/public/_headers"));
        let film = crate::film::Film::load().unwrap();
        assert_eq!(frames.len(), film.frames.len());
        for (i, f) in frames.iter().enumerate() {
            assert_eq!(f, &film.frames[i], "frame {i}")
        }
    }
}
