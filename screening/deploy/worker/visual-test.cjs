// Run from deploy/worker with Playwright and its three engines installed.
const pw = require('playwright');
const { pathToFileURL } = require('node:url');
const { mkdirSync } = require('node:fs');
const dir = process.argv[2];
if (dir) mkdirSync(dir, { recursive: true });
const sizes = [
  [320, 568],
  [390, 844],
  [844, 390],
  [768, 1024],
  [1024, 600],
  [1366, 768],
  [1920, 1080],
  [2560, 1440],
];
async function test(name, scale) {
  const executablePath = {
    chromium: process.env.CHROME_BIN,
    firefox: process.env.FIREFOX_BIN,
    webkit: process.env.WEBKIT_BIN,
  }[name];
  const browser = await pw[name].launch({ executablePath });
  try {
    const page = await browser.newPage({ deviceScaleFactor: scale });
    page.on('pageerror', (e) => {
      console.error(e);
      process.exitCode = 1;
    });
    await page.addInitScript(() => {
      window.t = 0;
      performance.now = () => window.t;
      window.requestAnimationFrame = (fn) => (window.tick = fn);
      window.setTimeout = (fn) => (window.tick = fn);
    });
    await page.goto(pathToFileURL('public/index.html').href);
    await page.waitForSelector('pre[data-frame]', { timeout: 8000 });
    const failures = [];
    for (const frame of [
      0, 90, 188, 245, 287, 340, 390, 436, 491, 530, 590, 640, 710, 780, 840,
    ]) {
      await page.evaluate((f) => {
        window.t = (f * 1000) / 12 + 0.01;
        window.tick();
      }, frame);
      for (const [width, height] of sizes) {
        await page.setViewportSize({ width, height });
        const issue = await page.evaluate(async (f) => {
          const pre = document.querySelector('pre');
          await document.fonts.ready;
          const box = pre.getBoundingClientRect();
          if (+pre.dataset.frame !== f || pre.children.length !== 30)
            return 'frame';
          if (f >= 188 && !document.fonts.check('25px CalendarDots', '⣿'))
            return 'font';
          if (
            box.left < 0 ||
            box.top < 0 ||
            box.right > innerWidth ||
            box.bottom > innerHeight
          )
            return 'bounds';
          const grid = getComputedStyle(pre);
          for (const line of pre.children) {
            const row = getComputedStyle(line);
            if (row.fontSize !== grid.fontSize || row.lineHeight !== grid.lineHeight)
              return 'inconsistent row scale';
            if (!line.children.length) continue;
            const cell = getComputedStyle(line.firstElementChild);
            if (cell.fontSize !== grid.fontSize || cell.lineHeight !== grid.lineHeight)
              return 'inconsistent cell scale';
            const a = line.firstChild.getBoundingClientRect(),
              b = line.lastChild.getBoundingClientRect();
            if (
              Math.abs(a.top - b.top) > 1 ||
              b.right > box.right + 2 ||
              b.bottom > box.bottom + 2
            )
              return [
                line.textContent.slice(0, 10),
                b.right - box.right,
                b.bottom - box.bottom,
              ];
          }
        }, frame);
        if (issue) failures.push({ frame, width, height, issue });
        if (
          dir &&
          ((width === 390 && frame === 840) ||
            (width === 1024 && [287, 436, 840].includes(frame)))
        )
          await page.screenshot({
            path: dir + '/' + [name, scale, width, frame].join('-') + '.png',
          });
      }
    }
    console.log(
      { chromium: 'Blink (Chromium)', firefox: 'Gecko (Firefox)', webkit: 'WebKit' }[name],
      scale,
      '120 checks, failures',
      failures.length,
      failures.slice(0, 2),
    );
    if (failures.length) process.exitCode = 1;
  } finally {
    await browser.close();
  }
}
(async () => {
  for (const name of (process.env.ENGINES || 'chromium,firefox,webkit').split(
    ',',
  ))
    for (const scale of [1, 2])
      await test(name, scale).catch((e) => {
        console.error(String(e).slice(0, 260));
        process.exitCode = 1;
      });
})();
