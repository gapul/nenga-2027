const { chromium } = require('playwright');
const { pathToFileURL } = require('node:url');
const assert = require('node:assert/strict');

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROME_BIN });
  try {
    const page = await browser.newPage({ viewport: { width: 1200, height: 1100 } });
    await page.addInitScript(() => {
      window.time = 0;
      performance.now = () => window.time;
      window.requestAnimationFrame = window.setTimeout = fn => { window.tick = fn; };
    });
    await page.goto(pathToFileURL(__dirname + '/public/index.html').href);
    await page.waitForSelector('pre[data-frame]');
    const frame = await page.evaluate(async () => {
      for (let i = 1; i <= 820; i++) {
        window.time = i * 1000 / 12 + 0.01;
        window.tick();
      }
      for (const line of [...document.querySelectorAll("pre > span")].slice(18)) line.hidden = true;
      for (const line of document.querySelectorAll("pre > span[hidden]")) line.style.visibility = "hidden";
      await document.fonts.ready;
      return document.querySelector('pre').dataset.frame;
    });
    assert.equal(frame, '820');
    // Keep the 18 rows of art above the command transcript.
    const top = (await page.locator('pre').boundingBox()).y;
    await page.screenshot({ path: __dirname + '/sunrise.png',
      clip: { x: 0, y: top - 45, width: 1200, height: 630 } });
  } finally {
    await browser.close();
  }
})();
