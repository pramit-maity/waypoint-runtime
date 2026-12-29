self.addEventListener("install", event => {
    event.waitUntil(caches.open("v1").then(cache =>
        cache.put("/menu", Response.json({item: "Tea", price: 20}))
    ));
});
self.addEventListener("activate", event => event.waitUntil(clients.claim()));
self.addEventListener("message", event => event.source.postMessage({echo: event.data}));
self.addEventListener("fetch", event => {
    const path = new URL(event.request.url).pathname;
    if (path === "/menu") event.respondWith(caches.match(event.request));
    if (path === "/status") event.respondWith(new Response("worker is active"));
});
