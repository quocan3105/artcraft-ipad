// Service Worker cho Craft Studio Tablet (iPad Pro 2020 & Galaxy Tab S8):
// - Cache-first cho tài nguyên có hash bất biến (Trunk hashed .wasm/.js, .part-*, fonts/, icons/)
// - Stale-While-Revalidate cho trang HTML / glue JS / manifest / LightCraft unhashed bundle
//   để mở app tức thì (<10ms) ngay cả khi mất Wi-Fi mà vẫn tự cập nhật ngầm khi có bản mới
// - Prewarm toàn bộ 4 app (kể cả snippets/, plugin worker .js/.wasm, LightCraft worker) + báo tiến độ
const CACHE_NAME = 'craft-studio-tablet-v6';

const IMMUTABLE_RE = /(\.part-[a-z]+|-[0-9a-f]{8,}(?:_bg)?\.(?:js|wasm)|\/snippets\/|\/fonts\/|\/icons\/|\/favicon\.ico$)/i;
const SWR_RE = /(\/index\.html|\/versions\.txt|\/app\/parts\.txt|\/app\/photocraft-web\.js|\/light\/(?:lightcraft_web\.js|worker\.js|lightcraft_web_bg\.wasm)|\/manifest\.webmanifest|\/)$/i;

const CORE_ASSETS = [
  './',
  './index.html',
  './manifest.webmanifest',
  './versions.txt',
  './favicon.ico',
  './icons/vectorcraft-256.png',
  './icons/photocraft-256.png',
  './icons/lightcraft-256.png',
  './icons/cadcraft-256.png',
];

self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(CORE_ASSETS).catch(() => {}))
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

async function notifyClients(msg) {
  const clients = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  for (const c of clients) {
    try { c.postMessage(msg); } catch (_) {}
  }
}

function collectAssetUrls(html, indexUrl) {
  const urls = new Set();
  const attrRe = /(?:href|src)=["'](\.\/[^"']+|[^"':/][^"']*\.(?:js|wasm|png|svg|ico|txt))["']/gi;
  let m;
  while ((m = attrRe.exec(html)) !== null) {
    urls.add(new URL(m[1], indexUrl).href);
  }
  // Catch inline ES module imports, dynamic wasm paths, and worker loaders in Trunk/custom scripts
  const scriptRe = /["'](\.\/[^"'\s]+\.(?:js|wasm|mjs))["']/gi;
  while ((m = scriptRe.exec(html)) !== null) {
    urls.add(new URL(m[1], indexUrl).href);
  }
  return urls;
}

async function prewarmApp(cache, basePath, label, source) {
  const indexUrl = new URL(basePath, self.registration.scope).href;
  const res = await fetch(indexUrl, { cache: 'no-cache' });
  if (!res.ok) return 0;
  const html = await res.clone().text();
  await cache.put(indexUrl, res);
  const urls = collectAssetUrls(html, indexUrl);

  // LightCraft loads its ES module, worker, and WASM dynamically inside <script type="module">
  if (basePath.includes('light')) {
    for (const f of ['./lightcraft_web.js', './worker.js', './lightcraft_web_bg.wasm']) {
      urls.add(new URL(f, indexUrl).href);
    }
  }
  // PhotoCraft optional served fonts manifest (prevents offline 404)
  if (basePath.includes('photo')) {
    urls.add(new URL('./fonts/manifest.txt', indexUrl).href);
    try {
      const partsUrl = new URL('./app/parts.txt', indexUrl).href;
      const pRes = await fetch(partsUrl, { cache: 'no-cache' });
      if (pRes.ok) {
        const txt = await pRes.clone().text();
        if (txt.startsWith('photocraft-parts')) {
          await cache.put(partsUrl, pRes);
          urls.add(new URL('./app/photocraft-web.js', indexUrl).href);
          for (const line of txt.split(/\r?\n/).slice(1)) {
            const part = line.trim();
            if (part) urls.add(new URL('./app/' + part, indexUrl).href);
          }
        }
      }
    } catch (_) {}
  }

  let ok = 1;
  const total = urls.size + 1;
  for (const u of urls) {
    try {
      const hit = await cache.match(u, { ignoreSearch: true });
      if (hit) {
        ok++;
      } else {
        const r = await fetch(u);
        if (r.ok) {
          // If this is a VectorCraft worker loader shim (.js), also pull its sibling _bg.wasm & .js
          if (u.endsWith('.js') && u.includes('worker')) {
            try {
              const txt = await r.clone().text();
              for (const sub of collectAssetUrls(txt, u)) urls.add(sub);
            } catch (_) {}
          }
          await cache.put(u, r);
          ok++;
        }
      }
      if (source) {
        source.postMessage({ type: 'PREWARM_PROGRESS', app: label, done: ok, total });
      }
    } catch (_) {}
  }
  return ok;
}

self.addEventListener('message', (event) => {
  if (event.data === 'CLEAR_CACHE') {
    event.waitUntil(
      caches.keys().then((keys) => Promise.all(keys.map((k) => caches.delete(k)))).then(() => {
        if (event.source) event.source.postMessage({ type: 'CACHE_CLEARED' });
      })
    );
  } else if (event.data === 'PREWARM') {
    event.waitUntil((async () => {
      const cache = await caches.open(CACHE_NAME);
      const v = await prewarmApp(cache, './vector/', 'VectorCraft', event.source).catch(() => 0);
      const p = await prewarmApp(cache, './photo/', 'PhotoCraft', event.source).catch(() => 0);
      const l = await prewarmApp(cache, './light/', 'LightCraft', event.source).catch(() => 0);
      const c = await prewarmApp(cache, './cad/', 'CADCraft', event.source).catch(() => 0);
      if (event.source) {
        event.source.postMessage({ type: 'PREWARM_DONE', vectorFiles: v, photoFiles: p, lightFiles: l, cadFiles: c });
      }
    })());
  }
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Immutable hashed assets (Trunk hashed .wasm/.js, snippets, .part-*, fonts, icons): Cache-First
  if (IMMUTABLE_RE.test(url.pathname)) {
    event.respondWith(
      caches.open(CACHE_NAME).then(async (cache) => {
        const hit = await cache.match(req, { ignoreSearch: true });
        if (hit) return hit;
        const res = await fetch(req);
        if (res && res.ok) cache.put(req, res.clone()).catch(() => {});
        return res;
      })
    );
    return;
  }

  // Entry HTML, manifests, versions.txt, glue JS, LightCraft unhashed assets: Stale-While-Revalidate
  if (SWR_RE.test(url.pathname) || req.mode === 'navigate') {
    if (url.pathname.endsWith('/versions.txt')) {
      event.respondWith(
        caches.open(CACHE_NAME).then(async (cache) => {
          try {
            const res = await fetch(req, { cache: 'no-cache' });
            if (res && res.ok) cache.put(req, res.clone()).catch(() => {});
            return res;
          } catch (err) {
            const hit = await cache.match(req);
            if (hit) return hit;
            throw err;
          }
        })
      );
      return;
    }

    event.respondWith(
      caches.open(CACHE_NAME).then(async (cache) => {
        const hit = await cache.match(req, { ignoreSearch: true });
        const networkPromise = fetch(req, { cache: 'no-cache' })
          .then(async (res) => {
            if (res && res.ok) {
              const prevEtag = hit && (hit.headers.get('etag') || hit.headers.get('last-modified'));
              const nextEtag = res.headers.get('etag') || res.headers.get('last-modified');
              await cache.put(req, res.clone()).catch(() => {});
              if (hit && prevEtag && nextEtag && prevEtag !== nextEtag && req.mode === 'navigate') {
                notifyClients({ type: 'APP_UPDATED', path: url.pathname });
              }
            }
            return res;
          })
          .catch(() => null);
        if (hit) {
          event.waitUntil(networkPromise);
          return hit;
        }
        const fresh = await networkPromise;
        if (fresh) return fresh;
        return new Response('Offline — chưa có bản cache. Hãy mở trang khi có mạng rồi bấm "Tải sẵn offline".', {
          status: 503,
          headers: { 'Content-Type': 'text/plain; charset=utf-8' },
        });
      })
    );
  }
});
