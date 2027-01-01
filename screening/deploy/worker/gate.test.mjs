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

test('notice is readable without scripts even after the terminal cutoff', async t => {
  t.mock.method(Date, 'now', () => Date.parse('2027-02-01T00:00:00Z'));
  const read = (method, host = 'newyear.gapul.net') =>
    gate.fetch(new Request('https://' + host + '/2027/info', {
      method, headers: { 'User-Agent': 'curl/8' }
    }), {});
  const r = await read('GET');
  assert.equal(r.status, 200);
  assert.match(r.headers.get('Content-Security-Policy'), /default-src 'none'/);
  const body = await r.text();
  assert.match(body, /プライバシー/);
  assert.match(body, /免責/);
  assert.doesNotMatch(body, /<script/i);
  assert.equal(await (await read('HEAD')).text(), '');
  assert.equal((await read('POST')).status, 405);
  assert.equal((await read('GET', 'example.org')).status, 404);
});

test('published notice matches the repository copy', async () => {
  const { readFile } = await import('node:fs/promises');
  const md = await readFile(new URL('../../../NOTICE.md', import.meta.url), 'utf8');
  const r = await gate.fetch(new Request('https://newyear.gapul.net/2027/info'), {});
  const page = (await r.text()).split('<main>')[1].split('<a href="/2027">')[0];
  assert.equal(page.replace(/<[^>]+>/g, '').trim(),
    md.replace(/^#+ /gm, '').replaceAll('`', '').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replaceAll('\n\n', '\n').trim());
});

test('social preview stays available after cutoff and serves only the published image', async t => {
  t.mock.method(Date, 'now', () => Date.parse('2027-02-01T00:00:00Z'));
  const fetch = (path, method) => gate.fetch(new Request('https://newyear.gapul.net' + path, {
    method, headers: { 'User-Agent': 'curl/8' }
  }), { ASSETS: { fetch: req => req } });
  for (const method of ['GET', 'HEAD']) {
    const req = await fetch('/2027/sunrise.png', method);
    assert.equal(req.url, 'https://newyear.gapul.net/sunrise.png');
    assert.equal(req.method, method);
  }
  assert.equal((await fetch('/sunrise.png', 'GET')).status, 404);
  assert.equal((await fetch('/2027/sunrise.png', 'POST')).status, 405);
});
