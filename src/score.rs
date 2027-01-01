//! The console track consists of styled lines and keyframes. Unchanged
//! keyframes stay on screen while the clock, cursor and dot layer advance.
use anyhow::{Context, Result, ensure};
use flate2::{Compression, read::GzDecoder, write::ZlibEncoder};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};
use unicode_width::UnicodeWidthChar;
const N: usize = 80 * 30;
const DOTS: usize = 160 * 80;
type Line = (usize, Vec<(String, u8)>);
type Cue = (Vec<usize>, String, String, bool, usize);
struct Script {
    lines: Vec<Line>,
    timeline: BTreeMap<usize, Cue>,
}
struct Screen([u8; 3 * N]);
impl Screen {
    fn new() -> Self {
        let mut s = Self([0; 3 * N]);
        s.0[..N].fill(b' ');
        s
    }
    fn set(&mut self, i: usize, c: u16, style: u8) {
        self.0[i] = c as u8;
        self.0[N + i] = (c >> 8) as u8;
        self.0[2 * N + i] = style;
    }
    fn write(&mut self, row: usize, mut col: usize, text: &str, style: u8, limit: usize) -> usize {
        for ch in text.chars() {
            let width = ch.width().unwrap_or(1);
            if col + width > limit {
                break;
            }
            self.set(row * 80 + col, ch as u16, style);
            if width == 2 {
                self.set(row * 80 + col + 1, 0, style)
            }
            col += width
        }
        col
    }
    fn context(&mut self, row: usize, f: usize) {
        let mut x = 2;
        if f >= 32 {
            for r in row..=28 {
                self.write(r, 0, "┃", if f < 106 { 9 } else { 10 }, 78);
            }
            x = self.write(row, x, "Build", 10 | 16, 78);
            x = self.write(row, x, " · ", 2, 78);
        }
        for (word, ink) in [("~/calendar", 9 | 16), (" on ", 2), ("git:main", 10 | 16)] {
            x = self.write(row, x, word, ink, 78)
        }
        if f >= 816 {
            x = self.write(row, x, "  Worked for ", 2, 78);
            self.write(row, x, "33m 46s", 11 | 16, 78);
        }
        let t = (f.saturating_sub(350) as f64 / 56.).min(1.);
        let sheep = (2027. * t.powi(2) * (3. - 2. * t)).round_ties_even() as usize;
        let s = (84354 + f / 12 + 1989 * sheep / 2027) % 86400;
        let clock = format!("{:02}:{:02}:{:02} JST", s / 3600, s / 60 % 60, s % 60);
        self.write(
            row,
            66,
            &clock,
            if (684..708).contains(&f) { 4 } else { 2 },
            78,
        );
    }
}
impl Script {
    fn load() -> Result<Self> {
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../assets/script.json"))?;
        let lines: Vec<Line> = serde_json::from_value(doc["lines"].take())?;
        let timeline: BTreeMap<usize, Cue> = serde_json::from_value(doc["timeline"].take())?;
        ensure!(timeline.contains_key(&0), "missing opening");
        for (ids, prompt, pre, _, _) in timeline.values() {
            ensure!(ids.iter().all(|&i| i < lines.len()), "invalid line");
            ensure!(
                prompt.matches('\n').count() + pre.matches('\n').count() < 3,
                "prompt too tall"
            );
        }
        for text in lines
            .iter()
            .flat_map(|l| l.1.iter().map(|s| &s.0))
            .chain(timeline.values().flat_map(|c| [&c.1, &c.2]))
        {
            ensure!(
                text.chars()
                    .all(|c| c == '\n' || (c as u32 <= 65535 && matches!(c.width(), Some(1 | 2)))),
                "unsupported cell"
            );
        }
        Ok(Self { lines, timeline })
    }
    fn cue(&self, f: usize) -> &Cue {
        self.timeline.range(..=f).next_back().unwrap().1
    }
    fn log(&self, screen: &mut Screen, f: usize, rows: usize, bottom: usize) {
        let (ids, _, _, _, active) = self.cue(f);
        for (i, id) in ids.iter().rev().take(rows).enumerate() {
            let (block, runs) = &self.lines[*id];
            let mut col = 2;
            for (text, ink) in runs {
                let style = if rows == 6 && block < active {
                    if ink & 15 == 4 { 2 } else { 1 }
                } else {
                    *ink
                };
                col = screen.write(bottom - i, col, text, style, 78);
            }
        }
    }
    fn screen(&self, f: usize) -> Screen {
        let mut screen = Screen::new();
        let (_, prompt, pre, busy, _) = self.cue(f);
        let lines = prompt.matches('\n').count() + pre.matches('\n').count();
        if f < 187 {
            self.log(&mut screen, f, 26, 26 - lines)
        } else if f < 776 {
            self.log(&mut screen, f, 6, 26)
        } else {
            let rows = 1 + (0..6).filter(|i| f >= 784 + 4 * i).count() + usize::from(f >= 816);
            self.log(&mut screen, f, rows, 18 + rows)
        }
        let mut row = 28 - lines;
        screen.context(row - 1, f);
        let ready = !(106..816).contains(&f);
        let (mark, color) = if ready {
            ('❯', 28)
        } else if !prompt.is_empty() {
            ('$', 28)
        } else {
            ("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".chars().nth(f / 2 % 10).unwrap(), 10)
        };
        let mut col = screen.write(row, 2, &format!("{mark} "), color, 78);
        let status = match f {
            470..499 => "Compacting context…",
            684..704 => "Thinking… (2026s)",
            167..180 | 287..306 | 406..412 | 560..566 | 630..642 => "Thinking…",
            _ => "",
        };
        screen.write(row, col, status, 3, 78);
        for (ink, text) in [(4, prompt), (36, pre)] {
            for (i, part) in text.split('\n').enumerate() {
                if i != 0 {
                    row += 1;
                    col = 4
                }
                col = screen.write(row, col, part, ink, 65);
            }
        }
        if (ready || !prompt.is_empty()) && (*busy || (f / 6).is_multiple_of(2)) {
            screen.write(row, col, " ", 68, 78);
        }
        screen
    }
}
pub fn cells() -> Result<Vec<u8>> {
    let script = Script::load()?;
    let mut frozen = Screen::new();
    script.log(&mut frozen, 187, 27, 26);
    let mut pictures = GzDecoder::new(&include_bytes!("../assets/pictures.gz")[..]);
    let mut dots = [0; DOTS];
    let mut prev = [0; 3 * N];
    let mut delta = Vec::with_capacity(3 * N * 852);
    for f in 0..852 {
        pictures.read_exact(&mut dots).context("missing frame")?;
        ensure!(dots.iter().all(|v| (v & 0x7f) < 13), "invalid dot palette");
        let mut screen = script.screen(f);
        if f >= 187 {
            crate::composite::compose(f, &dots, &mut screen.0, &frozen.0);
        }
        delta.extend(screen.0.iter().zip(prev).map(|(x, y)| *x ^ y));
        prev = screen.0;
    }
    ensure!(pictures.read(&mut [0])? == 0, "trailing picture data");
    Ok(delta)
}
pub fn pack(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
    out.write_all(data)?;
    Ok(out.finish()?)
}
