<script setup lang="ts">
import { ref } from 'vue'
const props = defineProps<{ request: (path: string, init?: RequestInit) => Promise<Response> }>()
const msg = ref(''),
  busy = ref(false)
async function change(enable: boolean) {
  busy.value = true
  try {
    if (!('PushManager' in window) || !navigator.serviceWorker) throw Error('浏览器不支持 Web Push')
    if (enable && (await Notification.requestPermission()) !== 'granted') throw Error('通知未获授权')
    const manager = (await navigator.serviceWorker.ready).pushManager
    let sub = await manager.getSubscription()
    if (enable && !sub) {
      const key = await props.request('/api/v1/push/key')
      if (!key.ok) throw Error('VAPID 未配置')
      sub = await manager.subscribe({ userVisibleOnly: true, applicationServerKey: await key.json() })
    }
    if (sub) {
      const r = await props.request('/api/v1/push/subscription', {
        method: enable ? 'POST' : 'DELETE',
        body: JSON.stringify(enable ? sub : sub.endpoint),
      })
      if (!r.ok) throw Error('保存失败')
      if (!enable) await sub.unsubscribe()
    }
    msg.value = enable ? '已订阅' : '已取消'
  } catch (e) {
    msg.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <div>
    <strong>Web Push</strong> <button :disabled="busy" @click="change(true)">订阅本机告警</button>
    <button :disabled="busy" @click="change(false)">取消订阅</button> <span role="status">{{ msg }}</span>
  </div>
</template>
