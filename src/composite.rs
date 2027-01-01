//! Combine the dot artwork, paper texture and terminal log into an 80×30 grid.
//! The three planes are the low and high codepoint bytes, then the cell style.
use std::sync::LazyLock;

const COLS: usize = 80;
const CELLS: usize = COLS * 30;
const WIDTH: usize = COLS * 2;
const HEIGHT: usize = 80;
const DOT_BITS: [[u8; 2]; 4] = [[1, 8], [2, 16], [4, 32], [64, 128]];
const STROKE: u8 = 0x80;
const CREAM: u8 = 4;
const FPS: usize = 12;
const TREE: usize = 187;
const SLEEP_TYPE: usize = 227;
const STEM: usize = 428;
const DENMARK: usize = 547;
const REVIEW: usize = 776;

fn blit(dots: &[u8], screen: &mut [u8], rows: usize) {
    for y in 0..rows {
        let band = &dots[y * 4 * WIDTH..(y + 1) * 4 * WIDTH];
        for x in 0..COLS {
            // A cell can only carry one colour. Keep the majority group of
            // dots, preferring red on ties, then its most frequent ink.
            let mut masks = [0u8; 2];
            let mut counts = [0u8; 13];
            let mut winner = [0usize; 2];
            for (dy, bits) in DOT_BITS.iter().enumerate() {
                for (dx, bit) in bits.iter().enumerate() {
                    let ink = (band[dy * WIDTH + x * 2 + dx] & !STROKE) as usize;
                    if ink == 0 {
                        continue;
                    }
                    let red = usize::from(matches!(ink, 5..=7));
                    masks[red] |= bit;
                    counts[ink] += 1;
                    let old = winner[red];
                    if (counts[ink], ink) > (counts[old], old) {
                        winner[red] = ink;
                    }
                }
            }
            let group = usize::from(masks[1].count_ones() >= masks[0].count_ones());
            if masks[group] != 0 {
                let i = y * COLS + x;
                screen[i] = masks[group];
                screen[CELLS + i] = 0x28;
                screen[2 * CELLS + i] = winner[group] as u8;
            }
        }
    }
}

fn noise(index: usize, salt: u32) -> f64 {
    let mut h = 2_166_136_261u32;
    for k in [index as u32, salt] {
        h = (h ^ k).wrapping_mul(16_777_619);
        h ^= h >> 15;
    }
    h = h.wrapping_mul(0x2c1b3c6d);
    f64::from((h ^ (h >> 13)) & 0xff_ffff) / 16_777_216.0
}

struct Grain {
    // Pixel address, cell address and bit for the centre and four neighbours.
    around: [(usize, usize, u8); 5],
    period: usize,
    phase: usize,
}

fn paper_grain() -> Vec<Grain> {
    let ranks: Vec<_> = (0..WIDTH * HEIGHT).map(|j| noise(j, 413)).collect();
    let mut grains = Vec::new();
    for y in 1..HEIGHT - 1 {
        for x in 1..WIDTH - 1 {
            let j = y * WIDTH + x;
            let points = [j, j - 1, j + 1, j - WIDTH, j + WIDTH];
            if points[1..].iter().any(|&k| ranks[k] < ranks[j]) {
                continue;
            }
            let period = ((4.0 + 3.0 * noise(j, 414)) * FPS as f64).round_ties_even() as usize;
            grains.push(Grain {
                around: points.map(|p| {
                    let (y, x) = (p / WIDTH, p % WIDTH);
                    (p, y / 4 * COLS + x / 2, DOT_BITS[y % 4][x % 2])
                }),
                period,
                phase: (period as f64 * noise(j, 415)) as usize,
            });
        }
    }
    grains
}

fn thin_ink(f: usize, dots: &[u8], screen: &mut [u8]) {
    static GRAINS: LazyLock<Vec<Grain>> = LazyLock::new(paper_grain);
    let strength = ((DENMARK - f) as f64 / FPS as f64).min(1.0);
    for grain in GRAINS.iter() {
        let age = (f + grain.phase) % grain.period;
        if age as f64 >= 0.46 * grain.period as f64 * strength {
            continue;
        }
        // Preserve edges. Once 丁 appears the high bit distinguishes the
        // written strokes from the wool ball and the thread passing over it.
        if grain.around.iter().all(|&(p, i, bit)| {
            (f < STEM || dots[p] & STROKE != 0)
                && screen[2 * CELLS + i] == CREAM
                && screen[CELLS + i] == 0x28
                && screen[i] & bit != 0
        }) {
            let (_, i, bit) = grain.around[0];
            screen[i] ^= bit;
        }
    }
}

fn melt_time(row: usize, col: usize) -> usize {
    TREE + (row as f64 * 0.7 + col as f64 * 0.06) as usize
}

fn melt(f: usize, screen: &mut [u8], frozen: &[u8]) {
    for i in 0..21 * COLS {
        let code = u16::from_le_bytes([frozen[i], frozen[CELLS + i]]);
        if code == 32 {
            continue;
        }
        // A zero codepoint is the trailing half of a wide character.
        let col = (i % COLS).saturating_sub(usize::from(code == 0));
        let age = f.saturating_sub(melt_time(i / COLS, col));
        if age >= 9 {
            continue;
        }
        screen[i] = frozen[i];
        screen[CELLS + i] = frozen[CELLS + i];
        screen[2 * CELLS + i] = (frozen[2 * CELLS + i] & 15).clamp(1, CREAM - (age / 3) as u8);
    }
}

pub fn compose(f: usize, dots: &[u8], screen: &mut [u8], frozen: &[u8]) {
    if f < TREE {
        return;
    }
    blit(dots, screen, if f >= REVIEW { 19 } else { 20 });
    if (SLEEP_TYPE..DENMARK).contains(&f) {
        thin_ink(f, dots, screen);
    }
    if f < TREE + 36 {
        melt(f, screen, frozen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_wins_a_tie_and_log_stays_intact() {
        let mut dots = [0u8; WIDTH * HEIGHT];
        let mut screen = [0u8; CELLS * 3];
        dots[..2].copy_from_slice(&[CREAM, 5]);
        dots[WIDTH..WIDTH + 2].copy_from_slice(&[6, CREAM]);
        dots[76 * WIDTH] = CREAM;
        screen[19 * COLS] = b'+';
        compose(REVIEW, &dots, &mut screen, &[]);
        assert_eq!((screen[0], screen[CELLS], screen[2 * CELLS]), (10, 0x28, 6));
        assert_eq!(screen[19 * COLS], b'+');
    }

    #[test]
    fn grain_never_pierces_the_thread() {
        let mut dots = [CREAM; WIDTH * HEIGHT];
        let mut screen = [0u8; CELLS * 3];
        compose(STEM, &dots, &mut screen, &[]);
        assert!(screen[..20 * COLS].iter().all(|&c| c == 255));
        for d in &mut dots {
            *d |= STROKE;
        }
        compose(STEM, &dots, &mut screen, &[]);
        assert!(screen[..20 * COLS].iter().any(|&c| c != 255));
        assert_eq!(paper_grain().len(), 2461);
    }

    #[test]
    fn wide_pair_leaves_together() {
        let mut frozen = [0u8; CELLS * 3];
        frozen[..CELLS].fill(b' ');
        let [lo, hi] = ('未' as u16).to_le_bytes();
        frozen[16] = lo;
        frozen[CELLS + 16] = hi;
        frozen[17] = 0;
        frozen[2 * CELLS + 16..2 * CELLS + 18].fill(CREAM);
        assert_ne!(melt_time(0, 16), melt_time(0, 17));
        for age in [0, 8, 9] {
            let mut screen = [0u8; CELLS * 3];
            melt(TREE + age, &mut screen, &frozen);
            let expected = if age >= 9 { 0 } else { CREAM - (age / 3) as u8 };
            assert_eq!(&screen[2 * CELLS + 16..2 * CELLS + 18], &[expected; 2]);
        }
    }
}
