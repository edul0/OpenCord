// Keep the chat online-only. The service worker never stores private history.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (event) => {
  if (event.request.mode !== "navigate") return;
  event.respondWith(fetch(event.request).catch(() => new Response(
    "Viscall está offline. Reconecte-se à internet e recarregue a página.",
    { status: 503, headers: { "Content-Type": "text/plain; charset=utf-8" } }
  )));
});
