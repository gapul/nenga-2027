// Each archive is generated and ANSI-validated by examples/worker_streams.rs.
// The only client-controlled output is a bounded decimal cursor position.
const encoder = new TextEncoder();
export function viewport(value) {
  const m = /^(\d{1,3}) (\d{1,3})$/.exec(value ?? '24 80');
  if (!m) return null;
  const rows = Number(m[1]), cols = Number(m[2]);
  if (rows < 24 || rows > 256 || cols < 80 || cols > 512) return null;
  const h = Math.min(rows, 30);
  const w = 80;
  return { rows, cols, h, w };
}

export function playback(bytes, { rows, cols, h, w }, now = Date.now, wait = ms => new Promise(resolve => setTimeout(resolve, ms))) {
  const move = (y, x) => encoder.encode('\x1b[' + y + ';' + x + 'H');
  const prefix = new Map([[0, new Uint8Array()], [51 << 8, move(rows, cols)], [52 << 8, move(rows, 1)]]);
  function position(row, col) {
    const key = row * 256 + col;
    let result = prefix.get(key);
    if (result) return result;
    const y = row & 127;
    if (y < 1 || y > h || col < 1 || col > w) throw Error('invalid coordinate');
    if (row & 128) {
      if (col !== 1 && col !== 67) throw Error('invalid transcript');
      result = move(rows - h + y, col === 1 ? 1 : cols - 13);
    } else {
      result = move(y + Math.floor((rows - h) / 2), col + Math.floor((cols - w) / 2));
    }
    prefix.set(key, result);
    return result;
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  let offset = 0, frame = 0, stopped = false;
  const start = now();
  return new ReadableStream({
    async pull(controller) {
      while (frame < 853) {
        const end = offset + 2 + view.getUint16(offset, true);
        offset += 2;
        const due = start + Math.round(frame * 1000 / 12);
        frame++;
        if (offset === end) continue;
        const delay = due - now();
        if (delay > 0) await wait(delay);
        if (stopped) return;
        const chunk = new Uint8Array((end - offset) * 3);
        let n = 0;
        while (offset < end) {
          const cursor = position(bytes[offset], bytes[offset + 1]);
          const size = view.getUint16(offset + 2, true);
          offset += 4;
          if (!cursor || offset + size > end) throw Error('invalid frame');
          chunk.set(cursor, n);
          n += cursor.length;
          chunk.set(bytes.subarray(offset, offset + size), n);
          offset += size;
          n += size;
        }
        controller.enqueue(chunk.subarray(0, n));
        return;
      }
      controller.close();
    },
    cancel() { stopped = true; }
  });
}

export async function terminal(request, env, deny) {
  const size = viewport(request.headers.get('X-Terminal-Size'));
  if (!size) return deny(400);
  const headers = {
    'Content-Type': 'text/plain; charset=utf-8', 'Cache-Control': 'private, no-store, no-transform',
    'X-Content-Type-Options': 'nosniff', 'Content-Security-Policy': "default-src 'none'; frame-ancestors 'none'",
    'Vary': 'User-Agent, X-Terminal-Size', 'Content-Encoding': 'identity'
  };
  if (request.method === 'HEAD') return new Response(null, { headers });
  const res = await env.ASSETS.fetch(new Request('https://newyear.gapul.net/streams/' + size.h + '.bin'));
  if (!res.ok || !res.body) return deny(503);
  const data = await new Response(res.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
  return new Response(playback(new Uint8Array(data), size), { headers });
}
