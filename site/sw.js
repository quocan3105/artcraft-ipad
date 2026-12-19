// Service Worker cho Craft Studio (iPad Pro 2020 & Galaxy Tab S8):
// - Cache-first cho tài nguyên có hash bất biến (Trunk hashed .wasm/.js, .part-*, fonts/, icons/)
// - Stale-While-Revalidate cho trang HTML / glue JS / manifest và LightCraft unhashed bundle
//   để mở app tức thì (<10ms) ngay cả khi mất Wi-Fi mà vẫn tự cập nhật ngầm khi có bản mới
// - Hỗ trợ PREWARM (tải sẵn VectorCraft, PhotoCraft, LightCraft & CADCraft vào cache) và CLEAR_CACHE
const CACHE_NAME = 'craft-studio-tablet-v5';

const IMMUTABLE_RE = /(\.part-[a-z]+|-[0-9a-f]{8,}(?:_bg)?\.(?:js|wasm)|\/fonts\/|\/icons\/)/i;
const SWR_RE = /(\/index\.html|\/versions\.txt|\/app\/parts\.txt|\/app\/photocraft-web\.js|\/light\/(?:lightcraft_web\.js|worker\.js|lightcraft_web_bg\.wasm)|\/manifest\.webmanifest|\/)$/i;

self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) =>
      cache.addAll(['./', './index.html', './manifest.webmanifest', './versions.txt']).catch(() => {})
    )
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

async function prewarmApp(cache, basePath) {
  const indexUrl = new URL(basePath, self.registration.scope).href;
  const res = await fetch(indexUrl, { cache: 'no-cache' });
  if (!res.ok) return 0;
  const html = await res.clone().text();
  await cache.put(indexUrl, res);
  const urls = new Set();
  const attrRe = /(?:href|src)=["'](\.\/[^"']+|[^"':/][^"']*\.(?:js|wasm|png|svg))["']/gi;
  let m;
  while ((m = attrRe.exec(html)) !== null) {
    urls.add(new URL(m[1], indexUrl).href);
  }
  // LightCraft loads its ES module, worker, and WASM dynamically inside <script type="module">
  if (basePath.includes('light')) {
    for (const f of ['./lightcraft_web.js', './worker.js', './lightcraft_web_bg.wasm']) {
      urls.add(new URL(f, indexUrl).href);
    }
  }
  // If PhotoCraft uses split parts, also fetch app/parts.txt & every part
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
  let ok = 1;
  for (const u of urls) {
    try {
      const hit = await cache.match(u);
      if (hit) { ok++; continue; }
      const r = await fetch(u);
      if (r.ok) { await cache.put(u, r); ok++; }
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
      const [v, p, l, c] = await Promise.all([
        prewarmApp(cache, './vector/').catch(() => 0),
        prewarmApp(cache, './photo/').catch(() => 0),
        prewarmApp(cache, './light/').catch(() => 0),
        prewarmApp(cache, './cad/').catch(() => 0),
      ]);
      if (event.source) event.source.postMessage({ type: 'PREWARM_DONE', vectorFiles: v, photoFiles: p, lightFiles: l, cadFiles: c });
    })());
  }
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Immutable hashed assets (Trunk hashed .wasm/.js, .part-*, fonts, icons): Cache-First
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
    // Keep versions.txt network-first so the hub always shows fresh version info when online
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
          .then((res) => {
            if (res && res.ok) cache.put(req, res.clone()).catch(() => {});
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
