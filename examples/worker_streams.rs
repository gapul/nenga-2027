//! Prepare bounded ANSI deltas with movable cursor coordinates for Workers.
#[allow(dead_code)]
#[path = "../src/film.rs"]
mod film;

use anyhow::{Result, ensure};
use flate2::{Compression, write::GzEncoder};
use regex::Regex;
use std::{fs, io::Write, path::PathBuf};

fn main() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir(&dir)?;
    let film = film::Film::load()?;
    let cursor = Regex::new(r"\x1b\[([0-9]+);([0-9]+)H")?;
    for h in 24..=30u32 {
        let w = 80;
        let mut out = GzEncoder::new(Vec::new(), Compression::fast());
        for i in 0..film.frames.len() {
            let mut frame = film.render(i, i.checked_sub(1), w, h, false);
            if i + 1 == film.frames.len() {
                frame += &film::closing(h);
            }
            ensure!(film::valid_output(&frame, w, h), "unsafe terminal frame");
            // High bit anchors the transcript to the bottom left. Other
            // coordinates are relative to the centered illustration.
            let split = film.art_rows(i, h as usize) as u32;
            let mut start = 0;
            let mut selector = (0, 0);
            let mut record = Vec::new();
            for m in cursor.captures_iter(&frame) {
                let pos = m.get(0).unwrap();
                emit(&mut record, selector, &frame.as_bytes()[start..pos.start()])?;
                let (row, col) = (m[1].parse::<u32>()?, m[2].parse::<u32>()?);
                selector = match (row, col) {
                    (r, c) if (r, c) == (h, w) => (51, 0),
                    (r, 1) if r == h && frame[pos.end()..].starts_with("\x1b[0m\x1b[?25h") => {
                        (52, 0)
                    }
                    (r, c) if r <= split && c <= w => (r as u8, c as u8),
                    (r, c) if r > split && r <= h && c == w - film::CLOCK_INSET + 1 => {
                        (128 + r as u8, c as u8)
                    }
                    (r, c) if r <= h && c == 1 => (128 + r as u8, 1),
                    _ => anyhow::bail!("unexpected cursor"),
                };
                start = pos.end();
            }
            emit(&mut record, selector, &frame.as_bytes()[start..])?;
            out.write_all(&u16::try_from(record.len())?.to_le_bytes())?;
            out.write_all(&record)?;
        }
        fs::write(dir.join(format!("{h}.bin")), out.finish()?)?;
    }
    Ok(())
}
fn emit(out: &mut Vec<u8>, selector: (u8, u8), bytes: &[u8]) -> Result<()> {
    if selector.0 != 0 || !bytes.is_empty() {
        out.extend([selector.0, selector.1]);
        out.extend(u16::try_from(bytes.len())?.to_le_bytes());
        out.extend(bytes);
    }
    Ok(())
}
