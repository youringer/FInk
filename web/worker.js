// Cloudflare Worker：枫墨 FInk GitHub Release 镜像代理
// 路径：/mirror/*  →  https://github.com/*  （支持 releases / raw 资源）
// 用途：fink-cdn 加速源 https://fink.148368.xyz/mirror/{原始URL}

const UPSTREAM = 'https://github.com';
const ALLOWED_PREFIXES = [
  'https://github.com/youringer/FInk/',
];

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    if (!url.pathname.startsWith('/mirror/')) {
      return new Response('FInk mirror. Use /mirror/<github-url>', { status: 404 });
    }

    // 取 /mirror/ 之后的部分，补回 https://
    let target = decodeURIComponent(url.pathname.slice('/mirror/'.length));
    if (target.startsWith('https:/') && !target.startsWith('https://')) {
      target = target.replace('https:/', 'https://');
    }
    if (!target.startsWith('https://')) {
      target = 'https://' + target;
    }

    // 安全：只允许 FInk 仓库的资源，避免开放代理被滥用
    if (!ALLOWED_PREFIXES.some(p => target.startsWith(p))) {
      return new Response('Forbidden: only FInk repo assets are mirrored', { status: 403 });
    }

    try {
      const upstream = new Request(target, {
        method: request.method,
        headers: { 'User-Agent': 'FInk-Mirror/1.0' },
        redirect: 'follow',
      });
      const resp = await fetch(upstream);
      const headers = new Headers(resp.headers);
      headers.set('Cache-Control', 'public, max-age=86400');
      headers.set('X-FInk-Mirror', 'hit');
      return new Response(resp.body, {
        status: resp.status,
        headers,
      });
    } catch (e) {
      return new Response('Upstream fetch failed: ' + String(e), { status: 502 });
    }
  },
};
