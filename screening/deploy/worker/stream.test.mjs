import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { playback, viewport } from './stream.mjs';
import gate from './gate.mjs';

test('bounded terminal dimensions and isolated internal assets', async t => {
  t.mock.method(Date, 'now', () => Date.parse('2027-01-01T01:00Z'));
  for (const bad of ['12 80', '25 513', '10 2', '40 120, 40 120', '40 120x']) assert.equal(viewport(bad), null);
  const head = (path, size) => gate.fetch(new Request('https://newyear.gapul.net' + path, {
    method: 'HEAD', headers: { 'User-Agent': 'curl/8', 'X-Terminal-Size': size }
  }), {});
  assert.equal((await head('/streams/30.bin','30 80')).status, 404);
  assert.equal((await head('/2027','30 79')).status, 400);
  assert.match((await head('/2027','40 120')).headers.get('Content-Type'), /^text\/plain/);
  assert.equal((await head('/2027/curl','24 80')).status, 200);
});

test('decode all layouts without real-time delays', { skip: !process.env.STREAMS }, async () => {
  for (let h = 24; h <= 30; h++) {
    const data = gunzipSync(readFileSync(process.env.STREAMS + '/' + h + '.bin'));
    const size = viewport(h === 30 ? '40 120' : h + ' 80');
    const stream = playback(data, size, () => 0, async () => {});
    const bytes = Buffer.from(await new Response(stream).arrayBuffer());
    assert.ok(bytes.includes('calendar.toml'));
    assert.ok(bytes.toString().endsWith('\x1b[' + size.rows + ';1H\x1b[0m\x1b[?25h\r\n'));
    if (h === 30 && process.env.REFERENCE) assert.ok(bytes.equals(readFileSync(process.env.REFERENCE)));
  }
});

test('delta playback preserves native artwork and left-aligned logs', { skip: !process.env.STREAMS }, async () => {
  const film = JSON.parse(gunzipSync(readFileSync(new URL('../../frames.json.gz', import.meta.url))));
  const data = gunzipSync(readFileSync(process.env.STREAMS + '/30.bin'));
  const reader = playback(data, viewport('40 120'), () => 0, async () => {}).getReader();
  const screen = Array.from({ length: 40 }, () => Array(120).fill(' '));
  const decoder = new TextDecoder();
  let offset = 0;
  for (const [index, frame] of film.entries()) {
    const length = data.readUInt16LE(offset);
    offset += 2 + length;
    if (length) {
      let row = 0, col = 0;
      const delta = decoder.decode((await reader.read()).value);
      for (const [, args, op, text] of delta.matchAll(/\x1b\[([\d;?]*)([A-Za-z])|([^\x1b]+)/gu)) {
        if (op === 'H') [row, col] = (args || '1;1').split(';').map(v => Number(v) - 1);
        if (op === 'J') for (const line of screen) line.fill(' ');
        if (op === 'K') screen[row].fill(' ');
        for (const ch of text || '') {
          screen[row][col++] = ch;
          if (ch.codePointAt(0) >= 0x2e80) screen[row][col++] = '';
        }
      }
    }
    const split = frame[19].includes('Edited calendar.toml') ? 19 :
      frame.slice(0, 20).some(s => /[⠀-⣿]/u.test(s)) ? 20 : 0;
    for (const [y, line] of frame.entries()) {
      const expected = line.replace(/\x1b\[[\d;]*[mK]/g, '').trimEnd()
        .replace(/(\d{2}:\d{2}:\d{2} JST)$/, ' '.repeat(40) + '$1');
      const actual = screen[y + (y < split ? 5 : 10)].join('').trimEnd();
      assert.equal(actual, expected && y < split ? ' '.repeat(20) + expected : expected,
        'frame ' + index + ', row ' + y);
    }
  }
  assert.ok((await reader.read()).done);
});
