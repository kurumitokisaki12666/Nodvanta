const shell = 'nodvanta-shell-109'
self.addEventListener('install', (e) =>
  e.waitUntil(
    caches
      .open(shell)
      .then((c) => c.addAll(['/offline.html', '/pulse-192.png', '/pulse-512.png']))
      .then(() => self.skipWaiting()),
  ),
)
self.addEventListener('activate', (e) =>
  e.waitUntil(
    (async () => {
      for (const name of await caches.keys())
        if (name.startsWith('nodvanta-shell-') && name !== shell) await caches.delete(name)
      await self.clients.claim()
    })(),
  ),
)
self.addEventListener('fetch', (e) => {
  if (e.request.mode === 'navigate' && !new URL(e.request.url).pathname.startsWith('/api/'))
    e.respondWith(fetch(e.request).catch(() => caches.match('/offline.html')))
})
self.addEventListener('push', (e) => {
  const data = e.data?.json() || {}
  e.waitUntil(
    self.registration.showNotification(data.rule_name || 'Nodvanta', {
      body: data.message,
      icon: '/pulse-192.png',
    }),
  )
})
self.addEventListener('notificationclick', (e) => {
  e.notification.close()
  e.waitUntil(self.clients.openWindow('/'))
})
