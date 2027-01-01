# New Year 2027

A 71-second New Year card by gapul in Unicode Braille dots (80×30 cells, 12 fps). A developer steps away on New Year’s Eve, and the coding agent left on watch takes the year change a little too literally. Every command on screen is artwork and never runs.

[Usage Notes, Disclaimer, and Privacy Policy](https://newyear.gapul.net/2027/info)

Watch in a browser at [https://newyear.gapul.net/2027](https://newyear.gapul.net/2027), or stream a one-shot terminal showing.

```sh
ssh sheep@2027.gapul.net
```

```sh
curl -fsSN -H "X-Terminal-Size: $(stty size)" https://newyear.gapul.net/2027/curl
```

SSH and curl are scheduled through Jan 7, 2027 JST (ending Jan 8, 00:00 JST), while the browser edition stays online. Verify the SSH ED25519 host key against `SHA256:ss2KO91Fu4xRqU6w4D2Y5+lQyg6GEs2yGejDESNVOrQ`.

## One-shot streams

SSH and curl clear the screen, play straight through without controls, and need at least 80×24 cells. Both center the 80-column art with dialogue at the bottom left. SSH tracks resizes, while curl reads `X-Terminal-Size` once at launch (80×24 default).

Connect as `ascii` for English and ASCII if Braille, Japanese, or colors are hard to read, or `plain` for an ANSI-free still frame when cursor movement or line clearing is unavailable.

If evenly spaced horizontal bands appear in the Braille art on Ghostty for Linux with an 8×18px character cell, try `ghostty --gtk-single-instance=false --adjust-cell-height=-2 -e ssh -C sheep@2027.gapul.net` to shrink the cell height by 2px to 8×16px in a new window only so the dots align evenly. No config file edits are required, though this exact value applies only to that cell size since cell dimensions vary by terminal and font.

## Local playback

Build the Rust player or open the offline HTML file for interactive controls without network access.

```sh
cargo build --release --locked
./target/release/nenga
./target/release/nenga --loop
./target/release/nenga --start 45
open first-dream-2027.html
```

After building, `./target/release/nenga` runs standalone and needs 80×30 cells or larger. Open `first-dream-2027.html#t=45` for a still frame.

| Action | Terminal | Browser |
|---|---|---|
| Pause / resume | `Space` | Click / `Space` |
| Seek 2s | `←` `→` | `←` `→` / seek bar |
| Chapter | `[` `]` | Chapter name / `[` `]` |
| Quit | `q` / `Ctrl-C` | |

TrueColor and 256-color modes keep a dark canvas on light themes. Run `NO_COLOR=1 ./target/release/nenga` for default terminal colors, using dot density for monochrome contrast. `TERM=dumb` and `TERM=unknown` print a still frame.

## Build and assets

`assets/script.json` stores dialogue, actions, and timing. `assets/score.json` holds display metadata. `assets/pictures.gz` holds pre-baked motion at 160×80 dots across 852 frames, one byte per dot (low 7 bits palette index, top bit kanji strokes).

Rust (`src/score.rs`, `src/composite.rs`, `src/export.rs`) composites text, color, and dots, embeds assets at build time, and exports each target. Rust handles local playback, SSH, and alerts. JavaScript handles web playback and Workers curl streaming. Python runs integration tests and dev-only rehearsals.

After editing assets, rebuild and verify from the repository root.

```sh
cargo run --locked -- export
cargo test --locked
cargo build --release --locked
sh screening/verify-local.sh --playback
```

Run `sh screening/verify-local.sh --release` for release checks.

## Docs and repositories

Japanese docs cover environments, security settings, and test results in [`VIEWING.md`](VIEWING.md), and streaming setup and verification in [`screening/README.md`](screening/README.md).

Canonical repository on [Forgejo](https://git.gapul.net/gapul/nenga-2027), automatically mirrored on [GitHub](https://github.com/gapul/nenga-2027).
