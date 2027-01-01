//! Interactive, offline playback. Network clients never enter this input loop.
use crate::film::Film;
use anyhow::{Result, ensure};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
use std::{
    env,
    fmt::Write as _,
    io::{self, IsTerminal, Write},
    time::{Duration, Instant},
};

const FPS: usize = 12;
const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?7l";
const LEAVE: &str = "\x1b[?2026l\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l";

fn index(film: &Film, sec: f64) -> usize {
    // The last archive entry is a duplicate at exactly 71 seconds.
    ((sec * FPS as f64).round_ties_even() as usize).min(film.frames.len() - 2)
}

pub fn still(film: &Film, sec: f64) -> String {
    let mut result = String::new();
    for (y, line) in film.frames[index(film, sec)].iter().enumerate() {
        if y != 0 {
            result.push('\n');
        }
        for (_, text) in runs(line) {
            // A block in the stream represents an inverted blank cursor.
            result.extend(text.chars().map(|ch| if ch == '█' { ' ' } else { ch }));
        }
        result.truncate(result.trim_end_matches(' ').len());
    }
    result
}

// The archive is validated by Film::load before it reaches the player.
fn runs(line: &str) -> impl Iterator<Item = (&str, &str)> {
    line.split("\x1b[").filter_map(|s| s.split_once('m'))
}

#[derive(Clone, Copy, PartialEq)]
enum Colors {
    Rgb,
    Indexed,
    Mono,
}

impl Colors {
    fn detect(term: &str) -> Self {
        let color = env::var("COLORTERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if env::var_os("NO_COLOR").is_some_and(|s| !s.is_empty())
            || matches!(term, "linux" | "vt100" | "vt102")
        {
            Self::Mono
        } else if matches!(color.as_str(), "truecolor" | "24bit")
            || term.contains("ghostty")
            || term.contains("direct")
        {
            Self::Rgb
        } else if term.contains("256color") {
            Self::Indexed
        } else {
            Self::Mono
        }
    }

    fn clear(self) -> &'static str {
        match self {
            Self::Rgb => "\x1b[0;48;2;0;0;0;38;2;241;232;210m\x1b[2J",
            Self::Indexed => "\x1b[0;48;5;16;38;5;230m\x1b[2J",
            Self::Mono => "\x1b[0m\x1b[2J",
        }
    }

    fn row(self, line: &str, y: usize, buf: &mut String) {
        let mut cell = y * 80;
        for (color, text) in runs(line) {
            match self {
                Self::Rgb => {
                    buf.push_str("\x1b[");
                    buf.push_str(color);
                    buf.push('m');
                }
                Self::Indexed => {
                    let palette = match color {
                        "38;2;84;79;70" => 239,
                        "38;2;134;127;112" => 101,
                        "38;2;190;181;160" => 181,
                        "38;2;208;50;42" => 160,
                        "38;2;134;32;30" => 88,
                        "38;2;236;106;82" => 203,
                        "38;2;134;176;112" => 107,
                        "38;2;116;199;214" => 80,
                        "38;2;195;154;233" => 183,
                        "38;2;231;188;115" => 180,
                        "38;2;137;211;157" => 115,
                        _ => 230,
                    };
                    write!(buf, "\x1b[38;5;{palette}m").unwrap();
                }
                Self::Mono => {
                    let red = matches!(
                        color,
                        "38;2;208;50;42" | "38;2;134;32;30" | "38;2;236;106;82"
                    );
                    for ch in text.chars() {
                        buf.push(if red { mono_dot(ch, cell) } else { ch });
                        cell += 1 + usize::from(ch >= '\u{2e80}');
                    }
                    continue;
                }
            }
            buf.push_str(text);
        }
    }
}

// Thin the red ink deterministically so the sun and cross survive in monochrome.
fn mono_dot(ch: char, cell: usize) -> char {
    if !('\u{2801}'..='\u{28ff}').contains(&ch) {
        return ch;
    }
    let mut h = 2166136261u32;
    for key in [cell as u32, 86] {
        h = (h ^ key).wrapping_mul(16777619);
        h ^= h >> 15;
    }
    h = h.wrapping_mul(0x2c1b3c6d);
    let masks = [0x95, 0x6a, 0x59, 0xa6, 0x63, 0x9c, 0x4e, 0xb1];
    let mask = masks[(((h ^ (h >> 13)) >> 21) & 7) as usize];
    let dots = ch as u32 & 255;
    let thin = if dots & mask == 0 {
        1 << dots.trailing_zeros()
    } else {
        dots & mask
    };
    char::from_u32(0x2800 | thin).unwrap()
}

fn emit(s: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(s.as_bytes())?;
    out.flush()
}

struct Screen;

impl Screen {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        emit(ENTER)?;
        Ok(guard)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = emit(LEAVE);
        let _ = terminal::disable_raw_mode();
    }
}

#[cfg(unix)]
mod signals {
    use signal_hook::{SigId, consts::*, flag, low_level};
    use std::{
        io,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[derive(Default)]
    pub struct Signals {
        pending: Arc<AtomicUsize>,
        registrations: Vec<SigId>,
    }

    impl Signals {
        pub fn install() -> io::Result<Self> {
            let mut signals = Self::default();
            for sig in [SIGINT, SIGHUP, SIGTERM, SIGTSTP] {
                signals.registrations.push(flag::register_usize(
                    sig,
                    signals.pending.clone(),
                    sig as usize,
                )?);
            }
            Ok(signals)
        }
        pub fn take(&self) -> i32 {
            self.pending.swap(0, Ordering::Relaxed) as i32
        }
        pub fn stop(&self) -> io::Result<()> {
            low_level::raise(SIGSTOP)
        }
    }

    impl Drop for Signals {
        fn drop(&mut self) {
            for id in self.registrations.drain(..) {
                low_level::unregister(id);
            }
        }
    }
}

fn ending(colors: Colors) -> io::Result<()> {
    let mut out = String::new();
    for (key, old, new) in [
        ("year", "2026", "2027"),
        ("stem", "\"丙\"", "\"丁\""),
        ("branch", "\"午\"", "\"未\""),
    ] {
        for (sign, value, code) in [('-', old, 31), ('+', new, 32)] {
            if colors == Colors::Mono {
                writeln!(out, "{sign}{key} = {value}").unwrap();
            } else {
                writeln!(out, "\x1b[{code}m{sign}{key} = {value}\x1b[0m").unwrap();
            }
        }
    }
    out.push_str("✦ あけましておめでとうございます。\n");
    emit(&out)
}

fn draw(
    film: &Film,
    frame: usize,
    previous: Option<usize>,
    cols: u16,
    rows: u16,
    colors: Colors,
    buf: &mut String,
) {
    let split = film.art_rows(frame, 30);
    buf.push_str("\x1b[?2026h");
    // A seek or a loop can move even unchanged lines to a different panel.
    let mut previous = previous;
    if (cols, rows) != (80, 30) && previous.is_some_and(|old| film.art_rows(old, 30) != split) {
        buf.push_str(colors.clear());
        previous = None;
    }
    for (y, line) in film.frames[frame].iter().enumerate() {
        if previous.is_some_and(|old| film.frames[old][y] == *line) {
            continue;
        }
        let (top, left) = if y < split {
            ((rows - 30) / 2, (cols - 80) / 2)
        } else {
            (rows - 30, 0)
        };
        write!(buf, "\x1b[{};{}H\x1b[2K", top + 1 + y as u16, left + 1).unwrap();
        if let Some((label, clock)) = crate::film::status_clock(line) {
            colors.row(label, y, buf);
            write!(
                buf,
                "\x1b[{};{}H",
                top + 1 + y as u16,
                u32::from(cols) - crate::film::CLOCK_INSET + 1
            )
            .unwrap();
            colors.row(clock, y, buf);
        } else {
            colors.row(line, y, buf);
        }
    }
    buf.push_str("\x1b[?2026l");
}

pub fn play(film: &Film, start: f64, repeat: bool) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "playback requires a terminal; use --frame SEC to print a still"
    );
    let term = env::var("TERM").unwrap_or_default().to_ascii_lowercase();
    if matches!(term.as_str(), "dumb" | "unknown") {
        let sec = if start == 0.0 { f64::INFINITY } else { start };
        writeln!(io::stdout(), "{}", still(film, sec))?;
        return Ok(());
    }

    let colors = Colors::detect(&term);
    #[cfg(unix)]
    let signals = signals::Signals::install()?;
    let len = film.frames.len() - 1;
    let mut score: serde_json::Value = serde_json::from_str(include_str!("../assets/score.json"))?;
    let chapters: Vec<(String, usize)> = serde_json::from_value(score["chapters"].take())?;
    ensure!(chapters.iter().all(|(_, i)| *i < len), "invalid chapter");
    let mut screen = Screen::enter()?;
    let mut frame = index(film, start);
    let mut prev: Option<usize> = None;
    let mut size = None;
    let mut paused = false;
    let mut finished = false;
    let mut base = (Instant::now(), frame);
    let mut buf = String::new();
    loop {
        #[cfg(unix)]
        {
            let signal = signals.take();
            if signal == libc::SIGTSTP {
                drop(screen);
                signals.stop()?;
                screen = Screen::enter()?;
                size = None;
                base = (Instant::now(), frame);
            } else if signal != 0 {
                drop(screen);
                std::process::exit(128 + signal);
            }
        }

        let (cols, rows) = terminal::size()?;
        let fits = cols >= 80 && rows >= 30;
        buf.clear();
        if size != Some((cols, rows)) {
            size = Some((cols, rows));
            prev = None;
            buf.push_str(colors.clear());
            if !fits {
                write!(buf, "\x1b[H{cols}x{rows} -> 80x30")?;
            }
            base = (Instant::now(), frame);
        }
        if fits && prev != Some(frame) {
            draw(film, frame, prev, cols, rows, colors, &mut buf);
            prev = Some(frame);
        }
        if !buf.is_empty() {
            emit(&buf)?;
        }

        if finished && fits {
            break;
        }

        let wait = if fits && !paused {
            let next = Duration::from_secs_f64((frame + 1 - base.1) as f64 / FPS as f64);
            next.saturating_sub(base.0.elapsed())
        } else {
            Duration::from_millis(100)
        };
        if event::poll(wait)? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            frame = match key.code {
                KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') if ctrl => {
                    drop(screen);
                    std::process::exit(130)
                }
                #[cfg(unix)]
                KeyCode::Char('z') if ctrl => {
                    drop(screen);
                    signals.stop()?;
                    screen = Screen::enter()?;
                    size = None;
                    frame
                }
                KeyCode::Char(' ') => {
                    paused = !paused;
                    frame
                }
                KeyCode::Right => (frame + 2 * FPS).min(len - 1),
                KeyCode::Left => frame.saturating_sub(2 * FPS),
                KeyCode::Char(']') => chapters
                    .iter()
                    .map(|c| c.1)
                    .find(|&c| c > frame)
                    .unwrap_or(len - 1),
                KeyCode::Char('[') => chapters
                    .iter()
                    .map(|c| c.1)
                    .rev()
                    .find(|&c| c + FPS < frame)
                    .unwrap_or(0),
                _ => continue,
            };
            base = (Instant::now(), frame);
        } else if fits && !paused {
            frame = base.1 + (base.0.elapsed().as_secs_f64() * FPS as f64) as usize;
            if frame >= len {
                finished = !repeat;
                frame = if repeat { 0 } else { len - 1 };
                base = (Instant::now(), frame);
            }
        }
    }
    drop(screen);
    ending(colors)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_log_and_clear_moved_rows() {
        let film = Film::load().unwrap();
        let render = |i, prev, cols, rows| {
            let mut result = String::new();
            draw(&film, i, prev, cols, rows, Colors::Mono, &mut result);
            result
        };
        let opening = render(0, None, 120, 40);
        assert!(opening.contains("\x1b[12;1H\x1b[2K  ❯ make test"));
        let art = render(400, None, 120, 40);
        assert!(art.contains("\x1b[6;21H"));
        assert!(art.contains("\x1b[31;1H"));
        assert!(art.contains("\x1b[38;1H\x1b[2K┃ Build"));
        assert!(art.contains("\x1b[38;107H23:"));
        let end = render(776, Some(775), 120, 40);
        assert!(end.contains("\x1b[30;1H\x1b[2K  ● Edited calendar.toml"));
        assert!(end.contains("\x1b[2J"));
        assert!(render(187, Some(186), 120, 40).contains("\x1b[2J"));
        assert!(render(0, Some(851), 120, 40).contains("\x1b[2J"));
        assert!(!render(401, Some(400), 120, 40).contains("\x1b[2J"));
        for (cols, rows) in [(80, 30), (81, 31), (120, 40), (200, 60)] {
            let redraw = render(820, None, cols, rows);
            assert!(redraw.contains(&format!("\x1b[{};{}H\x1b[2K┃ Build", rows - 2, 1)));
        }
    }

    #[test]
    fn stills_have_no_terminal_controls() {
        let film = Film::load().unwrap();
        let start = still(&film, 0.0);
        assert!(start.contains("cat calendar.toml"));
        assert!(!start.contains('█'));
        assert_eq!(start.lines().count(), 29);
        assert_eq!(still(&film, -10.0), start);
        let end = still(&film, 999.0);
        assert!(end.contains("あけましておめでとうございます。"));
        assert_eq!(end, still(&film, 851.0 / 12.0));
        for i in 0..852 {
            assert!(!still(&film, i as f64 / 12.0).contains('\x1b'));
        }
    }

    #[test]
    fn monochrome_preserves_the_disc_and_text() {
        let mut row = String::new();
        Colors::Mono.row(
            "\x1b[38;2;208;50;42m⣿⣿⣿⣿⣿⠄未\x1b[38;2;241;232;210m⣿\x1b[K",
            7,
            &mut row,
        );
        let disc: Vec<_> = row.chars().take(5).collect();
        assert!(disc.iter().any(|c| *c != disc[0]));
        assert!(disc.iter().all(|c| (*c as u8).count_ones() == 4));
        assert!(row.ends_with("⠄未⣿"));
        assert!(!row.contains("38;"));
    }
}
