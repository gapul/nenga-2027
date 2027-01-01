//! The archive is immutable. Only viewport dimensions and the choice of
//! alphabet come from a viewer. No terminal input becomes part of a frame.
use anyhow::{Result, ensure};
use flate2::read::GzDecoder;
use regex::Regex;
use std::{borrow::Cow, fmt::Write, io::Read, sync::LazyLock};

pub const SIZE_WARNING: &str = "Use a terminal of at least 80 x 24.\r\n";
pub const PLAIN_CARD: &str = concat!(
    "       \\ | /\r\n",
    "     .-^-^-.    .--.\r\n",
    "____/_______\\__( oo )__\r\n",
    "               /__\\\r\n",
    "Happy New Year 2027!\r\n",
    "              by gapul\r\n",
);
const BACKGROUND: &str = "\x1b[48;2;10;10;9m";
const ERASE: &str = "\x1b[K";
const WHITE: &[u8; 9] = b" .:-=+*#@";

// The palette doubles as the allowlist for embedded SGR. A red dot occupies
// less ink in ASCII so a monochrome flag still has a disc and a field.
fn ramp(sgr: &str) -> Option<&'static [u8; 9]> {
    match sgr {
        "31" | "38;2;208;50;42" | "38;2;222;42;59" | "38;2;236;106;82" => Some(b" ..::-=++"),
        "90" | "38;2;134;32;30" | "38;2;84;79;70" => Some(b" ....::::"),
        "38;2;134;127;112" => Some(b" ...::--="),
        "32" | "37" | "97" | "38;2;237;233;220" | "38;2;190;181;160" | "38;2;241;232;210"
        | "38;2;134;176;112" | "38;2;116;199;214" | "38;2;195;154;233" | "38;2;231;188;115"
        | "38;2;137;211;157" => Some(WHITE),
        _ => None,
    }
}

fn printable(text: &str) -> bool {
    static INVALID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[^ \p{L}\p{M}\p{N}\p{P}\p{S}]|\u{fffd}").unwrap());
    !INVALID.is_match(text)
}

pub fn bounds(cols: u32, rows: u32) -> (u32, u32) {
    (cols.min(512), rows.min(256))
}

pub fn closing(rows: u32) -> String {
    format!("\x1b[{};1H\x1b[0m\x1b[?25h\r\n", rows.clamp(1, 256))
}

fn coordinate(value: &str, max: u32) -> bool {
    (1..=3).contains(&value.len())
        && !value.starts_with('0')
        && value.bytes().all(|c| c.is_ascii_digit())
        && value.parse::<u32>().is_ok_and(|n| n <= max.max(1))
}

/// Check the entire pending write before handing any of it to a transport.
/// In particular, CRLF and cursor visibility are restricted to the closing tail.
pub fn valid_output(data: &str, cols: u32, rows: u32) -> bool {
    if (cols, rows) != bounds(cols, rows) {
        return false;
    }
    if data == PLAIN_CARD || data == SIZE_WARNING {
        return true;
    }
    let data = if data.ends_with("\r\n") {
        let Some(prefix) = data.strip_suffix(&closing(rows)) else {
            return false;
        };
        prefix
    } else {
        data
    };
    let mut chunks = data.split('\x1b');
    if !printable(chunks.next().unwrap()) {
        return false;
    }
    chunks.all(|chunk| {
        let Some(csi) = chunk.strip_prefix('[') else {
            return false;
        };
        let Some(i) = csi.find(|c: char| !c.is_ascii_digit() && c != ';') else {
            return false;
        };
        let params = &csi[..i];
        let allowed = match csi.as_bytes()[i] {
            b'J' => params == "2",
            b'K' => matches!(params, "" | "2"),
            b'm' => matches!(params, "0" | "48;2;10;10;9") || ramp(params).is_some(),
            b'H' => {
                params.is_empty()
                    || params
                        .split_once(';')
                        .is_some_and(|(y, x)| coordinate(y, rows) && coordinate(x, cols))
            }
            _ => false,
        };
        allowed && printable(&csi[i + 1..])
    })
}

const LEAVE: (&str, &str) = (
    "もう少しで年越しだから、席を外すね。",
    "Almost New Year. I'm stepping away.",
);
const TASKS: (&str, &str) = (
    "その間に残りのタスクを片付けておいて。",
    "Please finish the remaining tasks.",
);
const WORDS: &[(&str, &str)] = &[
    LEAVE,
    TASKS,
    ("年末の日付を直す", "Fix year-end date"),
    ("全体テストを通す", "Run all tests"),
    ("承知しました。", "On it."),
    (
        "手元の暦から、初日の出の年賀状を作ります。",
        "I'll make a New Year sunrise card from the calendar.",
    ),
    ("太陽を調達する", "Find a sun"),
    ("テスト", "Tests"),
    ("年越し", "New Year"),
    ("あけましておめでとうございます。", "Happy New Year!"),
    ("\"甲乙丙丁戊己庚辛壬癸\"", "stems"),
    ("\"甲乙丙丁戊己庚辛", "stems"),
    ("丁未", "Ding / Sheep"),
    ("丁抹", "Ding Mo"),
    ("丙", "Bing"),
    ("丁", "Ding"),
    ("午", "Horse"),
    ("未", "Sheep"),
    ("末", "End"),
    ("❯", ">"),
    ("█", "_"),
    ("┃", "|"),
    ("├", "+"),
    ("└", "`"),
    ("─", "-"),
    ("✦", "*"),
    ("●", "*"),
    ("○", "o"),
    ("✓", "x"),
    ("·", "."),
    ("…", "."),
];

fn ascii_log(mut s: &str) -> String {
    // SKK candidates have no ASCII equivalent. Match the original typing pace.
    if s.starts_with("┃ ") && s.ends_with('█') {
        for (jp, en) in [LEAVE, TASKS] {
            if let Some(start) = s.find(jp.chars().next().unwrap()) {
                let main = s[start..].trim_end_matches('█').split('▽').next().unwrap();
                let typed = main.chars().filter(|&ch| ch != '▼').count();
                let n = (typed * en.len() / jp.chars().count()).min(en.len());
                return format!("{}{}_", ascii_log(&s[..start]), &en[..n]);
            }
        }
    }
    let mut out = String::with_capacity(80);
    while let Some(ch) = s.chars().next() {
        if let Some(&(word, replacement)) = WORDS.iter().find(|(word, _)| s.starts_with(word)) {
            out.push_str(replacement);
            s = &s[word.len()..];
            continue;
        } else if ch.is_ascii() {
            out.push(ch);
        } else {
            // Keep the holes in the dissolving terminal at their original width.
            out.push_str(if ch >= '\u{2e80}' { "  " } else { " " });
        }
        s = &s[ch.len_utf8()..];
    }
    out
}

fn no_erase(s: &str) -> &str {
    s.strip_suffix(ERASE).unwrap_or(s)
}

// Keep the two-column margin of the original 80-column status line.
pub const CLOCK_INSET: u32 = 14;
pub fn status_clock(row: &str) -> Option<(&str, &str)> {
    let line = no_erase(row);
    if !line.ends_with(" JST") {
        return None;
    }
    let start = line.len().checked_sub(12)?;
    let text = line.get(start..)?;
    if !text.is_ascii() || text.as_bytes()[2] != b':' || text.as_bytes()[5] != b':' {
        return None;
    }
    let pos = line[..start].rfind('\x1b').unwrap_or(start);
    let pos = if line[pos..start].ends_with('m') {
        pos
    } else {
        start
    };
    Some((line[..pos].trim_end(), &line[pos..]))
}

fn width(text: &str) -> usize {
    text.chars()
        .map(|c| if c >= '\u{2e80}' { 2 } else { 1 })
        .sum()
}

fn is_dot(c: char) -> bool {
    ('\u{2800}'..='\u{28ff}').contains(&c)
}

// Validate the source before stripping SGR, even for ASCII-only clients.
fn ascii_row(row: &str, index: usize) -> Result<String> {
    let mut line = String::with_capacity(80);
    let mut cells = 0;
    for (i, chunk) in no_erase(row).split('\x1b').enumerate() {
        let (ramp, text) = if i == 0 {
            (WHITE, chunk)
        } else {
            let (sgr, text) = chunk
                .strip_prefix('[')
                .and_then(|c| c.split_once('m'))
                .ok_or_else(|| anyhow::anyhow!("invalid frame escape"))?;
            (
                ramp(sgr).ok_or_else(|| anyhow::anyhow!("invalid film ink"))?,
                text,
            )
        };
        cells += width(text);
        ensure!(cells <= 80 && printable(text), "invalid terminal row");
        for c in text.chars() {
            if !is_dot(c) {
                line.push(c);
            } else if index == 28
                && let Some(k) = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".chars().position(|v| v == c)
            {
                line.push(b"|/-\\"[k % 4] as char);
            } else {
                line.push(ramp[(c as u8).count_ones() as usize] as char);
            }
        }
    }
    if !line.is_ascii() {
        line = ascii_log(&line);
    }
    ensure!(line.is_ascii() && line.len() <= 80, "invalid ASCII row");
    Ok(line)
}

type Cell<'a> = (char, &'a str);
fn dot_line<'a>(s: &'a str, cells: &mut [Cell<'a>; 80]) -> Option<usize> {
    let mut n = 0;
    for (i, run) in no_erase(s).split('\x1b').enumerate() {
        let (ink, text) = if i == 0 {
            ("", run)
        } else {
            run.split_once('m')?
        };
        for ch in text.chars() {
            if ch != ' ' && !is_dot(ch) {
                return None;
            }
            if ch != ' ' {
                cells[n] = (ch, ink);
            }
            n += 1;
        }
    }
    Some(n)
}

// Only the dot plane uses one-cell spans. Japanese text stays on whole rows
// so a cursor move never splits a wide character or a combining sequence.
fn dots<'a>(
    out: &mut String,
    last: &mut &'a str,
    line: &'a str,
    old: &str,
    y: usize,
    x: u32,
) -> bool {
    let mut now = [(' ', ""); 80];
    let mut before = [(' ', ""); 80];
    let Some(a) = dot_line(line, &mut now) else {
        return false;
    };
    let Some(b) = dot_line(old, &mut before) else {
        return false;
    };
    let mut next = None;
    for i in 0..a.max(b) {
        if now[i] == before[i] {
            continue;
        }
        let from = match next {
            Some(start) if i - start <= 2 => start,
            _ => {
                write!(out, "\x1b[{y};{}H", x + i as u32).unwrap();
                i
            }
        };
        for &(ch, ink) in &now[from..=i] {
            if !ink.is_empty() && ink != *last {
                write!(out, "\x1b{ink}m").unwrap();
                *last = ink;
            }
            out.push(ch);
        }
        next = Some(i + 1);
    }
    true
}

pub struct Film {
    pub frames: Vec<Vec<String>>,
    ascii: Vec<Vec<String>>,
}

impl Film {
    pub fn load() -> Result<Self> {
        let archive = include_bytes!("../screening/frames.json.gz");
        let mut json = Vec::new();
        GzDecoder::new(&archive[..])
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut json)?;
        ensure!(json.len() <= 8 * 1024 * 1024, "film too large");
        let frames: Vec<Vec<String>> = serde_json::from_slice(&json)?;
        ensure!(frames.len() == 853, "invalid duration");
        let mut ascii = Vec::with_capacity(frames.len());
        for frame in &frames {
            ensure!(frame.len() == 30, "invalid frame height");
            ascii.push(
                frame
                    .iter()
                    .enumerate()
                    .map(|(i, row)| ascii_row(row, i))
                    .collect::<Result<_>>()?,
            );
        }
        Ok(Self { frames, ascii })
    }

    fn layout(&self, index: usize, h: usize, ascii: bool) -> Vec<Cow<'_, str>> {
        let src = &self.frames[index];
        let f = if ascii { &self.ascii[index] } else { src };
        let slice = |a: usize, b: usize| f[a..b].iter().map(|s| Cow::Borrowed(s.as_str()));
        if h >= 30 {
            return slice(0, 30).collect();
        }
        let mut rows = Vec::with_capacity(h);
        if src[19].contains("calendar.toml") && src[19].contains("Edited") {
            if h >= 28 {
                rows.extend(slice(0, h - 10));
                rows.extend(slice(19, 29));
                return rows;
            }
            // Keep the shoreline; pair additions and deletions on short screens.
            rows.extend(slice(0, if h >= 26 { 19 } else { 18 }));
            rows.push(Cow::Borrowed(&f[19]));
            for i in (20..26).step_by(2) {
                let left = no_erase(&f[i]);
                let pad = 36usize.saturating_sub(width(&unstyle(left)));
                rows.push(Cow::Owned(format!("{left}{:pad$}{}", "", f[i + 1])));
            }
            rows.extend(slice(
                26,
                if h == 27 {
                    30
                } else if h >= 25 {
                    29
                } else {
                    28
                },
            ));
        } else if src[..20].iter().any(|line| line.chars().any(is_dot)) {
            rows.extend(slice(0, 20));
            let mut start = 49 - h;
            // A patch's header may otherwise disappear before the first code line.
            if unstyle(&src[start]).trim_start().starts_with("+ ")
                && let Some(i) = ((start - 2).max(21)..start)
                    .rev()
                    .find(|&i| src[i].contains("● Created "))
            {
                rows.push(Cow::Owned(format!("{}{}", no_erase(&f[i]), f[start])));
                start += 1;
            }
            rows.extend(slice(start, 29));
        } else if h < 28 && src[1].contains("make test") && src[3].contains("FAIL:") {
            rows.extend(
                (1..29)
                    .filter(|&i| i % 2 != 0 || i > 2 * (28 - h))
                    .map(|i| Cow::Borrowed(f[i].as_str())),
            );
        } else {
            rows.extend(slice(29 - h, 29));
        }
        debug_assert_eq!(rows.len(), h);
        rows
    }

    pub fn art_rows(&self, index: usize, h: usize) -> usize {
        let src = &self.frames[index];
        if src[19].contains("Edited calendar.toml") {
            match h {
                24 | 25 => 18,
                26 | 27 => 19,
                28 | 29 => h - 10,
                _ => h - 11,
            }
        } else if src[..20].iter().any(|s| s.chars().any(is_dot)) {
            h.saturating_sub(10).max(20)
        } else {
            0
        }
    }

    pub fn render(
        &self,
        index: usize,
        previous: Option<usize>,
        cols: u32,
        rows: u32,
        ascii: bool,
    ) -> String {
        let (cols, rows) = bounds(cols, rows);
        let mut out = String::new();
        if previous.is_none() {
            if !ascii && cols >= 80 && rows >= 24 {
                out.push_str(BACKGROUND);
            }
            out.push_str("\x1b[2J\x1b[H");
        }
        if cols < 80 || rows < 24 {
            if previous.is_none() {
                out.push_str(&"80x24 required"[..cols.min(14) as usize]);
            }
            return out;
        }
        let view = |i| self.layout(i, rows as usize, ascii);
        let frame = view(index);
        let split = self.art_rows(index, frame.len());
        let prev = previous.map(view);
        let reset = previous.is_some_and(|i| self.art_rows(i, frame.len()) != split);
        if reset {
            if !ascii {
                out.push_str(BACKGROUND);
            }
            out.push_str("\x1b[2J\x1b[H");
        }
        let mut last = "";
        for (j, line) in frame.iter().enumerate() {
            let old = prev
                .as_ref()
                .filter(|_| !reset)
                .map_or("", |p| p[j].as_ref());
            if old == line.as_ref() {
                continue;
            }
            let (x, y) = if j < split {
                (
                    1 + (cols - 80) / 2,
                    1 + (rows as usize - frame.len()) / 2 + j,
                )
            } else {
                (1, 1 + rows as usize - frame.len() + j)
            };
            let mark = out.len();
            if !ascii && j < split && dots(&mut out, &mut last, line, old, y, x) {
                if mark == 0 && !out.is_empty() {
                    out.insert_str(0, BACKGROUND);
                }
                continue;
            }
            if !ascii && out.is_empty() {
                out.push_str(BACKGROUND);
            }
            last = "";
            if let Some((left, clock)) = status_clock(line) {
                write!(
                    out,
                    "\x1b[{y};{x}H\x1b[2K{left}\x1b[{y};{}H{clock}",
                    cols - CLOCK_INSET + 1
                )
                .unwrap();
            } else {
                write!(out, "\x1b[{y};{x}H\x1b[2K{}", no_erase(line)).unwrap();
            }
        }
        if !out.is_empty() {
            write!(out, "\x1b[0m\x1b[{rows};{cols}H").unwrap();
        }
        out
    }
}

fn unstyle(line: &str) -> Cow<'_, str> {
    static SGR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]+m").unwrap());
    SGR.replace_all(no_erase(line), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_palette_and_ascii_conversion() {
        let flag = "  \x1b[38;2;241;232;210m⣿⣿\x1b[38;2;208;50;42m⣿⣿\x1b[37m⣿⣿\x1b[K";
        assert_eq!(ascii_row(flag, 0).unwrap(), "  @@++@@");
        assert_eq!(ascii_row("⠁⠃⠇⠏⠟⠿⡿⣿", 0).unwrap(), ".:-=+*#@");
        assert_eq!(ascii_row("⠋⠙⠹⠸", 28).unwrap(), "|/-\\");
        assert_eq!(ascii_log("  + branch = \"未\""), "  + branch = \"Sheep\"");
        assert_eq!(
            ascii_log("    +     return \"甲乙丙丁戊己庚辛"),
            "    +     return stems"
        );
        for bad in [
            "\x1b[2J",
            "\x1b[Kx",
            "\x1b[38;2;222;42;60m",
            "\x1b[0m",
            "\x1b[?25h",
            "\t",
            "\u{200b}",
            "\u{fffd}",
        ] {
            assert!(ascii_row(bad, 0).is_err(), "{bad:?}");
        }
        assert!(ascii_row(&"未".repeat(41), 0).is_err());
    }

    #[test]
    fn output_is_bounded_and_fail_closed() {
        assert_eq!(bounds(u32::MAX, u32::MAX), (512, 256));
        assert!(valid_output("\x1b[256;512H", 512, 256));
        assert!(!valid_output("ok", 513, 256));
        assert!(!valid_output("ok", 512, 257));
        assert!(valid_output(PLAIN_CARD, 0, 0));
        assert!(valid_output(SIZE_WARNING, 0, 0));
        assert!(valid_output(&closing(27), 80, 27));
        assert!(!valid_output(&closing(26), 80, 27));
        assert!(!valid_output(&format!("{}extra", closing(27)), 80, 27));
        for bad in [
            "\x1b]52;c;test\x07",
            "\x1bPdata\x1b\\",
            "\x1b[?25l",
            "\x1b[?25h",
            "\x1b[3J",
            "\x1b[1m",
            "\x1b[38;2;222;42;60m",
            "\x1b[28;1H",
            "\x1b[1;81H",
            "\x1b[0;1H",
            "\x1b[01;1H",
            "\x1b[1;0H",
            "\x1b[999999;1H",
            "\x1b[",
            "\x1b",
            "\x00",
            "\r",
            "\n",
            "\r\n",
            "\t",
            "\x7f",
            "\u{009b}",
            "\u{202e}",
            "\u{200b}",
            "\u{fffd}",
        ] {
            assert!(
                !valid_output(&format!("safe prefix{bad}"), 80, 27),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn native_viewports() {
        let film = Film::load().unwrap();
        for (cols, rows) in [(84, 31), (120, 40), (161, 51), (512, 256)] {
            for i in [0, 187, 208, 209, 420, 575, 779, 852] {
                let data = film.render(i, None, cols, rows, false);
                assert!(valid_output(&data, cols, rows));
                assert!(data.ends_with(&format!("\x1b[{rows};{cols}H")));
            }
        }
        for ascii in [false, true] {
            for i in 0..853usize {
                let data = film.render(i, i.checked_sub(1), 120, 40, ascii);
                assert!(valid_output(&data, 120, 40), "{i}");
                assert!(!ascii || data.is_ascii());
            }
            let end = film.render(852, None, 120, 40, ascii);
            assert!(end.contains("calendar.toml") && end.contains("2027"));
        }
        for (cols, rows) in [(80, 24), (95, 34), (120, 40), (512, 256)] {
            for ascii in [true, false] {
                for i in [0, 110, 685, 735, 852] {
                    let rendered = film.render(i, None, cols, rows, ascii);
                    let pos = rendered.find(" JST").unwrap();
                    let cursor = rendered[..pos].rsplit_once('H').unwrap().0;
                    assert!(cursor.ends_with(&format!(";{}", cols - 13)));
                }
            }
        }
        let wide = film.render(820, None, 120, 40, false);
        assert!(wide.contains("\x1b[30;1H\x1b[2K"));
        assert!(wide.contains("\x1b[38;1H\x1b[2K"));
        assert!(wide.contains("\x1b[20;21H"));
    }

    #[test]
    fn all_frames_and_short_screen_cues() {
        let film = Film::load().unwrap();
        for ascii in [false, true] {
            for h in [24, 27, 30] {
                for i in 0..film.frames.len() {
                    let delta = film.render(i, i.checked_sub(1), 80, h, ascii);
                    assert!(
                        valid_output(&delta, 80, h),
                        "frame {i}, rows {h}, ASCII {ascii}"
                    );
                    if ascii {
                        assert!(
                            delta.is_ascii() && !delta.contains("[38;") && !delta.contains("[48;")
                        );
                    }
                }
            }
            for h in 24..=30 {
                for (i, text) in [
                    (0, "FAIL: test_new_year"),
                    (229, "Created tools/stem"),
                    (563, "Created flag.py"),
                ] {
                    assert!(film.render(i, None, 80, h, ascii).contains(text));
                }
                let last = film.render(852, None, 80, h, ascii);
                for label in [
                    "- year = 2026",
                    "+ year = 2027",
                    "33m 46s",
                    if ascii {
                        "Happy New Year!"
                    } else {
                        "あけましておめでとうございます。"
                    },
                ] {
                    assert!(last.contains(label), "{label} at {h}");
                }
                assert!(film.render(852, Some(852), 80, h, ascii).is_empty());
                assert!(valid_output(&(last + &closing(h)), 80, h));
            }
        }
        assert!(
            film.render(0, None, 79, 30, false)
                .ends_with("80x24 required")
        );
        assert!(
            film.render(0, None, 80, 23, false)
                .ends_with("80x24 required")
        );
    }
}
