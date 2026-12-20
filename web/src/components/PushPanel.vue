<script setup lang="ts">
import { ref } from 'vue'
import { formatError, useI18n } from '../i18n'

const props = defineProps<{ request: (path: string, init?: RequestInit) => Promise<Response> }>()
const { lang, t } = useI18n()
const msg = ref('')
const busy = ref(false)

async function change(enable: boolean) {
  busy.value = true
  msg.value = ''
  try {
    if (!('PushManager' in window) || !navigator.serviceWorker) {
      msg.value = t('pushUnsupported')
      return
    }
    if (enable && (await Notification.requestPermission()) !== 'granted') {
      msg.value = t('pushDenied')
      return
    }
    const manager = (await navigator.serviceWorker.ready).pushManager
    let sub = await manager.getSubscription()
    if (enable && !sub) {
      const key = await props.request('/api/v1/push/key')
      if (!key.ok) {
        msg.value = t('pushNoVapid')
        return
      }
      sub = await manager.subscribe({ userVisibleOnly: true, applicationServerKey: await key.json() })
    }
    if (sub) {
      const r = await props.request('/api/v1/push/subscription', {
        method: enable ? 'POST' : 'DELETE',
        body: JSON.stringify(enable ? sub : sub.endpoint),
      })
      if (!r.ok) {
        msg.value = t('pushSaveFailed')
        return
      }
      if (!enable) await sub.unsubscribe()
    }
    msg.value = enable ? t('pushSubscribed') : t('pushUnsubscribed')
  } catch (e) {
    msg.value = formatError(lang.value, e, 'pushSaveFailed')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div>
    <strong>{{ t('pushHeading') }}</strong>
    <button :disabled="busy" @click="change(true)">{{ t('pushSubscribeBtn') }}</button>
    <button :disabled="busy" @click="change(false)">{{ t('pushUnsubscribeBtn') }}</button>
    <span role="status">{{ msg }}</span>
  </div>
</template>
