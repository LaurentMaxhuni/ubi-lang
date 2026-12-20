const cacheName = "field-notes-v1";
const files = ["/", "/app.mjs", "/indexeddb.mjs", "/jobs.mjs",
  "/.ubi-build/main.mjs", "/.ubi-build/.ubi-host.mjs",
  ...["http","storage"].map(name => "/.ubi-build/ubi_modules/%40ubi/" + name + "/lib.mjs")];
self.oninstall = event => event.waitUntil(caches.open(cacheName).then(cache => cache.addAll(files)));
self.onactivate = event => event.waitUntil(self.clients.claim());
self.onfetch = event => {
  const url = new URL(event.request.url);
  if (event.request.method === "GET" && url.origin === location.origin && files.includes(url.pathname))
    event.respondWith(caches.match(event.request, {cacheName}).then(hit => hit || fetch(event.request)));
};
