const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { gunzipSync } = require('node:zlib');
const { pathToFileURL } = require('node:url');
const frames = JSON.parse(gunzipSync(fs.readFileSync('../../frames.json.gz')));
(async () => {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    await page.addInitScript(() => {
      window.time = 0;
      performance.now = () => window.time;
      window.requestAnimationFrame = fn => { window.tick = fn; };
      window.setTimeout = fn => { window.tick = fn; };
    });
    await page.goto(pathToFileURL('public/index.html').href);
    await page.waitForSelector('pre[data-frame]');
    assert.equal(await page.locator('canvas,video,img').count(), 0);
    assert(await page.evaluate(async () => {
      const [face] = await document.fonts.load('25px CalendarDots', '⣿');
      const family = getComputedStyle(document.querySelector('pre')).fontFamily;
      return face?.status === 'loaded' && family.startsWith('CalendarDots');
    }));
    // A slightly late tick must still deliver frames in order. A long gap
    // is covered by the larger jumps in visual-test.cjs.
    for (const [expected, ms] of [[0,0],[1,255],[2,255],[3,255]]) {
      const actual = await page.evaluate(ms => {
        window.time = ms;
        window.tick();
        return +document.querySelector('pre').dataset.frame;
      }, ms);
      assert.equal(actual, expected);
      assert.equal(await page.locator('pre').textContent(), frames[expected].join('\n').replace(/\x1b\[[0-9;]*[Km]/g, ''));
    }
    for (let i = 4; i < frames.length; i++) {
      const text = await page.evaluate(i => {
        window.time = i * 1000 / 12 + 0.01;
        window.tick();
        return document.querySelector('pre').textContent;
      }, i);
      assert.equal(text, frames[i].join('\n').replace(/\x1b\[[0-9;]*[Km]/g, ''));
    }
    for (const [width, height] of [[390,844],[1440,900],[844,390]]) {
      await page.setViewportSize({width,height});
      await page.evaluate(() => {
        const link = document.querySelector('a[href="/2027/info"]');
        scrollTo(0, 0);
        if (link.getBoundingClientRect().top < innerHeight) throw Error('notice overlaps playback');
        scrollTo(0, document.body.scrollHeight);
        if (link.getBoundingClientRect().bottom > innerHeight + 1) throw Error('notice unreachable');
        scrollTo(0, 0);
      });
      assert(await page.evaluate(() => {
        const t = document.querySelector('pre');
        const grid = getComputedStyle(t);
        for (const el of t.querySelectorAll('span')) {
          const style = getComputedStyle(el);
          if (style.fontSize !== grid.fontSize || style.lineHeight !== grid.lineHeight)
            return false;
        }
        const range = document.createRange();
        range.selectNodeContents(t);
        const sel = getSelection();
        sel.removeAllRanges();
        sel.addRange(range);
        return sel.toString().includes('+ year = 2027') &&
          sel.toString().indexOf('あけまして') > sel.toString().indexOf('+ branch =') &&
          t.scrollWidth <= t.clientWidth + 1 && t.scrollHeight <= t.clientHeight + 1 &&
          document.body.scrollWidth <= innerWidth && t.getBoundingClientRect().bottom <= innerHeight && t.getBoundingClientRect().top >= 0;
      }));
    }
    assert.deepEqual(errors, []);
    console.log('853 text frames, uniform scale and selection in 3 viewports OK');
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
