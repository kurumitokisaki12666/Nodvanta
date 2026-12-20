<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from '../i18n'

const props = defineProps<{ request: (path: string, init?: RequestInit) => Promise<Response> }>()
const { t } = useI18n()
const secret = ref('')
const password = ref('')
const code = ref('')
const enabled = ref<boolean>()
const error = ref('')
const path = '/api/v1/auth/totp'

onMounted(async () => {
  enabled.value = await (await props.request(path)).json()
})

function generate() {
  secret.value = Array.from(
    crypto.getRandomValues(new Uint8Array(32)),
    (n) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'[n % 32],
  ).join('')
}

async function bind() {
  error.value = ''
  try {
    const r = await props.request(path, {
      method: 'POST',
      body: JSON.stringify({ password: password.value, code: code.value, secret: secret.value }),
    })
    if (!r.ok) throw Error()
    location.reload()
  } catch {
    error.value = t('totpBindFailed')
  } finally {
    password.value = ''
    code.value = ''
  }
}
</script>

<template>
  <section class="panel panel-body">
    <h2>{{ t('totpHeading') }}</h2>
    <p v-if="enabled">{{ t('totpEnabledText') }}</p>
    <button v-if="enabled === false && !secret" @click="generate">{{ t('totpStartBindBtn') }}</button>
    <form v-if="secret" @submit.prevent="bind">
      <p>{{ t('totpBackupHint') }}</p>
      <code style="overflow-wrap: anywhere">{{ secret }}</code>
      <label>
        {{ t('totpCurrentPw') }}
        <input type="password" v-model="password" required autocomplete="current-password" />
      </label>
      <label>
        {{ t('totpCodeLabel') }}
        <input inputmode="numeric" pattern="[0-9]{6}" v-model="code" required autocomplete="one-time-code" />
      </label>
      <button>{{ t('totpConfirmBtn') }}</button>
      <span role="alert">{{ error }}</span>
    </form>
  </section>
</template>
