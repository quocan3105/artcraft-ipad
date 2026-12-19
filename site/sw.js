// Service Worker cho Craft Studio iPad: cache wasm/parts/fonts/icons để mở tức thì & chạy offline.
const CACHE_NAME = 'craft-studio-ipad-v2';

const IMMUTABLE_RE = /(\.wasm|\.part-[a-z]+|-[0-9a-f]{8,}\.js|\/fonts\/|\/icons\/)/i;
const REVALIDATE_RE = /(\/index\.html|\/versions\.txt|\/app\/parts\.txt|\/app\/photocraft-web\.js|\/manifest\.webmanifest|\/)$/i;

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

self.addEventListener('message', (event) => {
  if (event.data === 'CLEAR_CACHE') {
    event.waitUntil(
      caches.keys().then((keys) => Promise.all(keys.map((k) => caches.delete(k)))).then(() => {
        if (event.source) event.source.postMessage('CACHE_CLEARED');
      })
    );
  }
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Immutable hashed assets: cache-first for instant load & offline support.
  if (IMMUTABLE_RE.test(url.pathname)) {
    event.respondWith(
      caches.open(CACHE_NAME).then(async (cache) => {
        const hit = await cache.match(req);
        if (hit) return hit;
        const res = await fetch(req);
        if (res && res.ok) cache.put(req, res.clone()).catch(() => {});
        return res;
      })
    );
    return;
  }

  // Entry HTML, manifests, versions.txt, non-hashed glue JS: network-first with cache fallback.
  if (REVALIDATE_RE.test(url.pathname) || req.mode === 'navigate') {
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
  }
});
