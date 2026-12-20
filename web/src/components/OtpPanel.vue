<script setup lang="ts">
import { onMounted, ref } from 'vue'
const props = defineProps<{ request: (path: string, init?: RequestInit) => Promise<Response> }>()
const secret = ref(''),
  password = ref(''),
  code = ref(''),
  enabled = ref<boolean>(),
  error = ref('')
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
  try {
    const r = await props.request(path, {
      method: 'POST',
      body: JSON.stringify({ password: password.value, code: code.value, secret: secret.value }),
    })
    if (!r.ok) throw Error()
    location.reload()
  } catch {
    error.value = '绑定失败，请检查密码和验证码'
  } finally {
    password.value = ''
    code.value = ''
  }
}
</script>
<template>
  <section class="panel panel-body">
    <h2>TOTP</h2>
    <p v-if="enabled">已启用二次验证</p>
    <button v-if="enabled === false && !secret" @click="generate">开始绑定身份验证器</button>
    <form v-if="secret" @submit.prevent="bind">
      <p>请将此密钥存入身份验证器并安全备份。绑定会注销全部会话，请使用下一组验证码重新登录。</p>
      <code style="overflow-wrap: anywhere">{{ secret }}</code>
      <label
        >当前密码<input type="password" v-model="password" required autocomplete="current-password"
      /></label>
      <label
        >验证码<input
          inputmode="numeric"
          pattern="[0-9]{6}"
          v-model="code"
          required
          autocomplete="one-time-code"
      /></label>
      <button>确认绑定</button><span role="alert">{{ error }}</span>
    </form>
  </section>
</template>
