// NODE_PATH=<directory containing @xterm/headless> node qa/minimal.cjs "$NENGA_CAPTURE"
// Use local ssh_matrix.py captures. This never writes received sequences to the console.
const { Terminal } = require('@xterm/headless');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const assert = require('node:assert/strict');

// Model one common RGB approximation, not every emulator's palette/theme.
const palette = [
  [0, 0, 0],
  [128, 0, 0],
  [0, 128, 0],
  [128, 128, 0],
  [0, 0, 128],
  [128, 0, 128],
  [0, 128, 128],
  [192, 192, 192],
  [128, 128, 128],
  [255, 0, 0],
  [0, 255, 0],
  [255, 255, 0],
  [0, 0, 255],
  [255, 0, 255],
  [0, 255, 255],
  [255, 255, 255],
];
function approximate(n) {
  const cache = new Map();
  return (text) =>
    text.replace(
      /\x1b\[([34])8;2;(\d+);(\d+);(\d+)m/g,
      (seq, layer, ...rgb) => {
        if (!cache.has(seq)) {
          const distances = palette
            .slice(0, n)
            .map((c) =>
              c.reduce((d, v, i) => d + (v - Number(rgb[i])) ** 2, 0),
            );
          const i = distances.indexOf(Math.min(...distances));
          cache.set(
            seq,
            '\x1b[' + (10 * layer + (i % 8) + (i >= 8 ? 60 : 0)) + 'm',
          );
        }
        return cache.get(seq);
      },
    );
}
const modes = {
  rgb: (s) => s,
  ansi16: approximate(16),
  ansi8: approximate(8),
  mono: (s) => s.replace(/\x1b\[[0-9;]*m/g, ''),
  noEraseLine: (s) => s.replace(/\x1b\[2K/g, ''),
  noCursor: (s) => s.replace(/\x1b\[[0-9;]*H/g, ''),
  plain: (s) => s.replace(/\x1b\[[?0-9;]*[A-Za-z]/g, ''),
};
const labels = [
  '+ year = 2027',
  '+ stem = "丁"',
  '+ branch = "未"',
  'あけましておめでとうございます。',
  '33m 46s',
];
async function run(file, rows) {
  const cols = 80;
  const raw = readFileSync(join(process.argv[2], file + '.ansi'), 'utf8');
  const end = '\x1b[0m\x1b[' + rows + ';80H';
  const changes = raw.split(end);
  const close = changes.pop();
  assert.ok(changes.length > 500 && close.endsWith('\x1b[?25h\r\n'));
  const reference = [];
  for (const [mode, transform] of Object.entries(modes)) {
    const term = new Terminal({
      cols,
      rows,
      scrollback: 0,
      allowProposedApi: true,
    });
    const lines = () =>
      Array.from({ length: rows }, (_, i) =>
        term.buffer.active.getLine(i).translateToString(true),
      );
    let count = 0,
      bad = 0,
      maxBadRows = 0;
    // A private, non-printing marker lets us inspect each changed screen,
    // including when the emulator is unable to position its cursor.
    term.parser.registerOscHandler(777, () => {
      const screen = lines();
      if (mode === 'rgb') reference.push(screen);
      const mismatch = screen.filter(
        (line, y) => line !== reference[count][y],
      ).length;
      if (mismatch) bad++;
      maxBadRows = Math.max(mismatch, maxBadRows);
      count++;
      return true;
    });
    const marker = '\x1b]777;sample\x07';
    const data = changes
      .map((chunk) => transform(chunk + end) + marker)
      .join('');
    await new Promise((resolve) => term.write(data, resolve));
    assert.equal(count, changes.length);
    const inks = new Set();
    let invisible = 0;
    for (let y = 0; y < rows; y++)
      for (let x = 0; x < cols; x++) {
        const c = term.buffer.active.getLine(y).getCell(x);
        if (!c.getChars().trim()) continue;
        inks.add(c.getFgColor());
        if (!c.isBgDefault() && c.getFgColor() === c.getBgColor()) invisible++;
      }
    await new Promise((resolve) => term.write(transform(close), resolve));
    const final = lines().join('\n');
    const missing = labels.filter((label) => !final.includes(label));
    console.log({
      file,
      mode,
      count,
      bad,
      maxBadRows,
      inks: inks.size,
      invisible,
      missing,
    });
    if (['rgb', 'ansi16', 'ansi8', 'mono'].includes(mode)) {
      assert.equal(bad, 0);
      assert.deepEqual(missing, []);
    }
    term.dispose();
  }
}
(async () => {
  for (const [name, rows] of [
    ['xterm-256color', 24],
    ['tmux-256color', 27],
    ['vt100', 30],
  ])
    await run(name, rows);
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
