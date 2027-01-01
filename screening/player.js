'use strict';

const canvas = document.querySelector('canvas');
const ctx = canvas.getContext('2d');
const colors = {
  '38;2;116;199;214': '#74c7d6',
  '38;2;195;154;233': '#c39ae9',
  '38;2;231;188;115': '#e7bc73',
  '38;2;137;211;157': '#89d39d',

  '38;2;84;79;70': '#544f46',
  '38;2;134;127;112': '#867f70',
  '38;2;190;181;160': '#beb5a0',
  '38;2;241;232;210': '#f1e8d2',
  '38;2;208;50;42': '#d0322a',
  '38;2;134;32;30': '#86201e',
  '38;2;236;106;82': '#ec6a52',
  '38;2;134;176;112': '#86b070',

  31: '#e18e87', 32: '#9dc8ab', 37: '#c8c7c0', 90: '#93938c', 97: '#f1eee4',
  '38;2;222;42;59': '#de2a3b', '38;2;237;233;220': '#ede9dc',
};

function draw(row, y) {
  ctx.fillStyle = '#0a0a09';
  ctx.fillRect(0, y, canvas.width, 48);
  let x = 0;
  for (const part of row.split('\x1b[')) {
    if (!part || part === 'K') continue;
    const split = part.indexOf('m');
    ctx.fillStyle = colors[part.slice(0, split)];
    for (const char of part.slice(split + 1)) {
      const cp = char.codePointAt(0);
      if (cp >= 0x2800 && cp <= 0x28ff) {
        [1, 8, 2, 16, 4, 32, 64, 128].forEach((bit, i) => {
          if (cp & bit) {
            ctx.beginPath();
            ctx.arc(x + i % 2 * 12 + 6, y + (i >> 1) * 12 + 6, 5, 0, 2 * Math.PI);
            ctx.fill();
          }
        });
        x += 24;
      } else {
        const width = cp >= 0x2e80 ? 48 : 24;
        if (char !== ' ') ctx.fillText(char, x, y + 38, width);
        x += width;
      }
    }
  }
}

async function play() {
  const bytes = Uint8Array.from(atob(canvas.dataset.film), ch => ch.charCodeAt(0));
  canvas.removeAttribute('data-film');
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
  const frames = await new Response(stream).json();
  ctx.font = '40px Menlo, Consolas, monospace';
  const start = performance.now();
  let last = -1;
  function paint() {
    const i = Math.min(frames.length - 1, Math.floor((performance.now() - start) * 12 / 1000));
    if (last !== i) {
      frames[i].forEach((row, j) => {
        if (frames[last]?.[j] !== row) draw(row, 48 * j);
      });
      last = i;
      canvas.dataset.frame = String(i);
    }
    if (i < frames.length - 1) requestAnimationFrame(paint);
  }
  paint();
}

play().catch(() => {
  canvas.replaceWith('再生できませんでした。最新のブラウザで開いてください。');
});
