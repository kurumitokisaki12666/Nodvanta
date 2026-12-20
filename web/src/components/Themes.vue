<script setup lang="ts">
import { ref } from 'vue'
import { packs, builtinMetadata, parseTheme, type Pack } from '../themes'
const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
  current: string
}>()
const emit = defineEmits<{ select: [name: string] }>()
const message = ref('')
const busy = ref(false)
async function save(next: Pack[], active: string) {
  if (busy.value) return
  busy.value = true
  try {
    const r = await props.request('/api/v1/settings', {
      method: 'PUT',
      body: JSON.stringify({ theme_registry: JSON.stringify({ packs: next, active }) }),
    })
    if (!r.ok) throw Error('Save failed')
    packs.value = next
    emit('select', active)
    message.value = '✓ ' + active
  } catch (e) {
    message.value = String(e)
  } finally {
    busy.value = false
  }
}
async function importPack(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  try {
    const pack = await parseTheme(file)
    if (packs.value.some((p) => p.name === pack.name)) throw Error('Name already exists')
    await save([...packs.value, pack], pack.name)
  } catch (e) {
    message.value = String(e)
  } finally {
    input.value = ''
  }
}
</script>
<template>
  <section class="panel panel-body">
    <h2>主题 · Themes</h2>
    <div class="policy-row">
      <button
        v-for="({ name: key, author, version }, i) in builtinMetadata"
        :title="author + ' · ' + version"
        :key="key"
        class="nav-pill"
        :class="{ active: key === current }"
        :disabled="busy"
        @click="save(packs, key)"
      >
        {{ ['深色', '浅色', '狂三', '磨砂'][i] }}
      </button>
    </div>
    <p v-for="p in packs" :key="p.name">
      {{ p.name }} · {{ p.author }} · {{ p.version }}
      <button class="mini" :disabled="busy" @click="save(packs, p.name)">启用</button>
      <button
        class="mini danger"
        :disabled="busy"
        @click="
          save(
            packs.filter((t) => t !== p),
            current === p.name ? 'dark' : current,
          )
        "
      >
        删除
      </button>
    </p>
    <label
      >导入并启用 JSON / ZIP <input type="file" :disabled="busy" accept=".json,.zip" @change="importPack"
    /></label>
    <p role="status">{{ message }}</p>
  </section>
</template>
