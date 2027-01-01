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
  for (let h = 24; h <= 50; h++) {
    const data = gunzipSync(readFileSync(process.env.STREAMS + '/' + h + '.bin'));
    const size = viewport(h + ' ' + Math.max(80, (h - 10) * 4));
    const stream = playback(data, size, () => 0, async () => {});
    const bytes = Buffer.from(await new Response(stream).arrayBuffer());
    assert.ok(bytes.includes('calendar.toml'));
    assert.ok(bytes.toString().endsWith('\x1b[' + h + ';1H\x1b[0m\x1b[?25h\r\n'));
    if (h === 40 && process.env.REFERENCE) assert.ok(bytes.equals(readFileSync(process.env.REFERENCE)));
  }
});
