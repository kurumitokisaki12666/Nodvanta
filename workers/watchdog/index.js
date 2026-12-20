async function post(url, body) {
  const r = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    redirect: 'manual',
    signal: AbortSignal.timeout(8000),
  })
  if (!r.ok) throw Error('Notification failed: ' + r.status)
}
export default {
  async scheduled(_event, env) {
    let text
    try {
      const r = await fetch(env.STATUS_URL, { redirect: 'manual', signal: AbortSignal.timeout(8000) })
      if (!r.ok) throw Error()
      const { nodes } = await r.json()
      const down = nodes.filter((n) => n.status === 'offline')
      if (!down.length) return
      text = 'Nodvanta: ' + down.length + '/' + nodes.length + ' offline'
    } catch {
      text = 'Nodvanta: status API unavailable'
    }
    const jobs = []
    if (env.WEBHOOK_URL) jobs.push(post(env.WEBHOOK_URL, { text }))
    if (env.TG_TOKEN && env.TG_CHAT_ID)
      jobs.push(
        post('https://api.telegram.org/bot' + env.TG_TOKEN + '/sendMessage', { text, chat_id: env.TG_CHAT_ID }),
      )
    if (!jobs.length) throw Error('Configure a notification channel')
    await Promise.all(jobs)
  },
}
