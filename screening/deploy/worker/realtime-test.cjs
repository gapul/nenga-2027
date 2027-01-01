const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch({ executablePath: process.env.CHROME_BIN });
  try {
    const p = await b.newPage({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
    });
    await p.addInitScript(() => {
      window.ids = [];
      window.times = [];
      new MutationObserver((ms) => {
        for (const m of ms)
          if (m.attributeName === 'data-frame') {
            ids.push(+m.target.dataset.frame);
            times.push(performance.now());
          }
      }).observe(document, {
        subtree: true,
        attributes: true,
        attributeFilter: ['data-frame'],
      });
    });
    await p.goto(require('url').pathToFileURL('public/index.html').href);
    for (const [f, width, height] of [
      [80, 844, 390],
      [188, 1280, 720],
      [300, 320, 568],
      [420, 768, 1024],
      [540, 390, 844],
      [640, 844, 390],
      [760, 1440, 900],
      [830, 390, 844],
    ]) {
      await p.waitForFunction(
        (f) => +document.querySelector('pre').dataset.frame >= f,
        f,
      );
      await p.setViewportSize({ width, height });
    }
    await p.waitForSelector('pre[data-frame="852"]', { timeout: 15000 });
    console.log(
      await p.evaluate(() => ({
        count: ids.length,
        elapsedMs: Math.round(times.at(-1) - times[0]),
        maxIntervalMs: Math.round(
          Math.max(...times.slice(1).map((v, i) => v - times[i])),
        ),
        first: ids[0],
        last: ids.at(-1),
        maxStep: Math.max(...ids.slice(1).map((v, i) => v - ids[i])),
        greeting: document
          .querySelector('pre')
          .textContent.includes('あけまして'),
      })),
    );
  } finally {
    await b.close();
  }
})();
