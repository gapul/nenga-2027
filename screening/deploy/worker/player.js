'use strict';

const terminal = document.querySelector('pre');

async function play() {
  const bytes = Uint8Array.from(atob(terminal.dataset.changes), c => c.charCodeAt(0));
  terminal.removeAttribute('data-changes');
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
  const changes = await new Response(stream).json();
  const lines = Array.from({length: 30}, (_, i) => {
    const line = document.createElement('span');
    if (i) terminal.append('\n');
    terminal.append(line);
    return line;
  });

  function update(row, runs) {
    const line = lines[row];
    let i = 0;
    for (const [color, text] of runs) {
      for (const character of text) {
        let cell = line.children[i];
        if (!cell) {
          cell = document.createElement('span');
          cell.append(document.createTextNode(character));
          line.append(cell);
        } else if (cell.firstChild.data !== character) {
          cell.firstChild.data = character;
        }
        const wide = character.codePointAt(0) >= 0x2e80;
        const name = color + (wide ? ' wide' : '');
        if (cell.className !== name) cell.className = name;
        i++;
      }
    }
    while (line.children.length > i) line.lastElementChild.remove();
  }

  const start = performance.now();
  let next = 0;
  function tick() {
    const elapsed = performance.now() - start;
    const due = Math.min(changes.length - 1, Math.floor(elapsed * 12 / 1000));
    // Recover short stalls frame by frame. A suspended tab rejoins the
    // timeline immediately instead of replaying an entire backlog.
    const frame = due > next + 3 ? due : Math.min(next, due);
    const pending = new Map();
    while (next <= frame) {
      for (const [row, runs] of changes[next++]) pending.set(row, runs);
    }
    for (const [row, runs] of pending) update(row, runs);
    if (terminal.dataset.frame !== String(frame)) terminal.dataset.frame = String(frame);
    if (next < changes.length) {
      const delay = start + next * 1000 / 12 - performance.now();
      if (delay > 0) setTimeout(tick, Math.ceil(delay));
      else requestAnimationFrame(tick);
    }
  }
  tick();
}

play().catch(() => {
  terminal.textContent = '再生できませんでした。最新のブラウザで開いてください。';
});
