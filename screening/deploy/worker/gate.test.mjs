import assert from 'node:assert/strict';
import test from 'node:test';
import gate from './gate.mjs';

test('keep Web available after the terminal cutoff', async t => {
  const end = Date.parse('2027-01-07T15:00:00Z');
  const now = t.mock.method(Date, 'now', () => end - 1);
  let calls = 0;
  const env = { ASSETS: { fetch() { calls++; return new Response(null); } } };
  const get = (path = '/2027', method = 'GET', host = 'newyear.gapul.net') =>
    gate.fetch(new Request('https://' + host + path, { method }), env);
  assert.equal((await get()).status, 200);
  assert.equal((await get('/')).status, 404);
  assert.equal((await get('/', 'GET', 'web-2027.gapul.net')).status, 404);
  assert.equal((await get('/2027', 'HEAD')).status, 200);
  assert.equal((await get('/index.html')).status, 404);
  assert.equal((await get('/2027', 'POST')).status, 405);
  assert.equal((await get('/2027', 'GET', 'example.org')).status, 404);
  for (const time of [end, end + 1]) {
    now.mock.mockImplementation(() => time);
    assert.equal((await get('/2027?cache=1')).status, 200);
    assert.equal((await gate.fetch(new Request('https://newyear.gapul.net/2027', { headers: { 'User-Agent': 'curl/8' } }), env)).status, 410);
    const response = await get('/2027/curl');
    assert.equal(response.status, 410);
    assert.equal(response.headers.get('Cache-Control'), 'no-store');
  }
  assert.equal(calls, 4);
});
