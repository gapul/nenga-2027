const { chromium } = require('playwright');
const assert = require('node:assert/strict');
(async () => {
  const url = process.argv[2];
  assert.match(url, /^https:\/\/127\.0\.0\.1:\d+$/);
  const browser = await chromium.launch({headless: true, executablePath: process.env.CHROME_BIN});
  try {
    const page = await browser.newPage({ignoreHTTPSErrors: true});
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    await page.route('**/*', route => route.request().url() === url + '/' ? route.continue() : route.abort());
    await page.goto(url);
    await page.waitForSelector('canvas[data-frame]', {timeout: 5000});
    await page.setViewportSize({width: 390, height: 844});
    assert(await page.evaluate(() => document.querySelector('canvas').clientWidth <= innerWidth));
    await page.waitForSelector('canvas[data-frame="852"]', {timeout: 75000});
    assert(await page.evaluate(() => document.querySelector('canvas').getContext('2d')
      .getImageData(0, 25 * 48, 480, 48).data.some((v, i) => i % 4 === 1 && v > 150)));
    assert.deepEqual(errors, []);
    console.log('Browser reached final green diff.');
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
