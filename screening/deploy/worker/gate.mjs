import { info } from './info.mjs';
import { terminal } from './stream.mjs';
// Cloudflare supplies the request time. Never rely on the viewer's clock.
const closeAt = Date.parse('2027-01-08T00:00:00+09:00');

export default {
  async fetch(request, env) {
    const { hostname, pathname } = new URL(request.url);
    const deny = status => new Response(null, {
      status, headers: { 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' }
    });
    if (hostname !== 'newyear.gapul.net' || !['/2027', '/2027/', '/2027/curl', '/2027/info', '/2027/sunrise.png'].includes(pathname)) return deny(404);
    if (!['GET', 'HEAD'].includes(request.method)) {
      const response = deny(405);
      response.headers.set('Allow', 'GET, HEAD');
      return response;
    }
    if (pathname === '/2027/sunrise.png') {
      return env.ASSETS.fetch(new Request('https://newyear.gapul.net/sunrise.png', { method: request.method }));
    }
    if (pathname === '/2027/info') return info(request.method);
    if (pathname === '/2027/curl' || request.headers.get('User-Agent')?.startsWith('curl/')) {
      if (!(Date.now() < closeAt)) return deny(410);
      return terminal(request, env, deny);
    }
    return env.ASSETS.fetch(new Request('https://newyear.gapul.net/', { method: request.method }));
  }
};
