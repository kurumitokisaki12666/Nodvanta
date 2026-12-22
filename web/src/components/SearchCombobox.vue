<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

export interface ComboOption {
  value: string
  label: string
  sub?: string
  keywords?: string
}

const props = defineProps<{
  modelValue: string
  options: ComboOption[]
  placeholder?: string
  maxlength?: number
  customLabel?: string
  emptyLabel?: string
  ariaLabel?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
  select: [option: ComboOption]
}>()

const rootRef = ref<HTMLElement | null>(null)
const open = ref(false)
const activeIdx = ref(0)
const query = ref('')
const dirtyQuery = ref(false)

const displayText = computed(() => (dirtyQuery.value ? query.value : props.modelValue))

const filtered = computed(() => {
  const q = (dirtyQuery.value ? query.value : '').trim().toLowerCase()
  if (!q) return props.options
  return props.options.filter((opt) => {
    const hay = `${opt.value} ${opt.label} ${opt.sub || ''} ${opt.keywords || ''}`.toLowerCase()
    return hay.includes(q)
  })
})

const hasExactMatch = computed(() => {
  const q = (dirtyQuery.value ? query.value : props.modelValue).trim().toLowerCase()
  if (!q) return true
  return props.options.some((o) => o.value.toLowerCase() === q || o.label.toLowerCase() === q)
})

function onFocus() {
  open.value = true
  query.value = props.modelValue
  dirtyQuery.value = false
  activeIdx.value = 0
}

function onInput(ev: Event) {
  const val = (ev.target as HTMLInputElement).value
  query.value = val
  dirtyQuery.value = true
  emit('update:modelValue', val)
  open.value = true
  activeIdx.value = 0
}

function choose(opt: ComboOption) {
  emit('update:modelValue', opt.value)
  emit('select', opt)
  query.value = opt.value
  dirtyQuery.value = false
  open.value = false
}

function chooseCustom() {
  const val = (dirtyQuery.value ? query.value : props.modelValue).trim()
  emit('update:modelValue', val)
  dirtyQuery.value = false
  open.value = false
}

function onKeydown(ev: KeyboardEvent) {
  if (!open.value && (ev.key === 'ArrowDown' || ev.key === 'ArrowUp')) {
    open.value = true
    return
  }
  if (!open.value) return
  if (ev.key === 'ArrowDown') {
    ev.preventDefault()
    if (filtered.value.length > 0) {
      activeIdx.value = (activeIdx.value + 1) % filtered.value.length
    }
  } else if (ev.key === 'ArrowUp') {
    ev.preventDefault()
    if (filtered.value.length > 0) {
      activeIdx.value = (activeIdx.value - 1 + filtered.value.length) % filtered.value.length
    }
  } else if (ev.key === 'Enter') {
    if (filtered.value.length > 0 && filtered.value[activeIdx.value]) {
      ev.preventDefault()
      choose(filtered.value[activeIdx.value])
    } else {
      chooseCustom()
    }
  } else if (ev.key === 'Escape') {
    ev.preventDefault()
    open.value = false
    dirtyQuery.value = false
  }
}

function onDocClick(ev: MouseEvent) {
  if (!rootRef.value) return
  if (!rootRef.value.contains(ev.target as Node)) {
    open.value = false
    dirtyQuery.value = false
  }
}

onMounted(() => document.addEventListener('mousedown', onDocClick))
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocClick))
</script>

<template>
  <div ref="rootRef" class="combo-wrap">
    <div class="combo-input-row">
      <input
        type="text"
        :value="displayText"
        :placeholder="placeholder"
        :maxlength="maxlength || 120"
        :aria-label="ariaLabel"
        autocomplete="off"
        @focus="onFocus"
        @input="onInput"
        @keydown="onKeydown"
      />
      <button
        type="button"
        class="combo-caret"
        tabindex="-1"
        :aria-label="ariaLabel"
        @click="open = !open"
      >
        ▾
      </button>
    </div>
    <div v-if="open" class="combo-menu" role="listbox">
      <button
        v-for="(opt, idx) in filtered"
        :key="opt.value + ':' + idx"
        type="button"
        role="option"
        :aria-selected="idx === activeIdx"
        class="combo-option"
        :class="{ active: idx === activeIdx, selected: opt.value === modelValue }"
        @mousedown.prevent="choose(opt)"
        @mouseenter="activeIdx = idx"
      >
        <span class="combo-opt-label">{{ opt.label }}</span>
        <span v-if="opt.sub" class="combo-opt-sub">{{ opt.sub }}</span>
      </button>
      <button
        v-if="!hasExactMatch && displayText.trim()"
        type="button"
        class="combo-option combo-custom"
        @mousedown.prevent="chooseCustom"
      >
        <span class="combo-opt-label">{{ customLabel || '+' }}: {{ displayText.trim() }}</span>
      </button>
      <div v-if="filtered.length === 0 && hasExactMatch" class="combo-empty">
        {{ emptyLabel || '—' }}
      </div>
    </div>
  </div>
</template>
