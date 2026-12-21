<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from 'vue'
import { useI18n } from '../i18n'

const props = defineProps<{
  open: boolean
  hasPrev: boolean
  hasNext: boolean
  ariaLabel?: string
}>()

const emit = defineEmits<{
  close: []
  prev: []
  next: []
}>()

const { t } = useI18n()
const drawerRef = ref<HTMLElement | null>(null)
let lastFocused: HTMLElement | null = null

function focusableInside(root: HTMLElement | null): HTMLElement[] {
  if (!root) return []
  return Array.from(
    root.querySelectorAll<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((el) => el.offsetParent !== null)
}

function onKeyDown(e: KeyboardEvent) {
  if (!props.open) return
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
    return
  }
  if (e.key === 'Tab') {
    const items = focusableInside(drawerRef.value)
    if (!items.length) return
    const first = items[0]
    const last = items[items.length - 1]
    const active = document.activeElement as HTMLElement | null
    if (e.shiftKey) {
      if (active === first || !drawerRef.value?.contains(active)) {
        e.preventDefault()
        last.focus()
      }
    } else if (active === last || !drawerRef.value?.contains(active)) {
      e.preventDefault()
      first.focus()
    }
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      lastFocused = document.activeElement as HTMLElement | null
      document.addEventListener('keydown', onKeyDown)
      document.body.style.overflow = 'hidden'
      void nextTick(() => {
        const items = focusableInside(drawerRef.value)
        if (items.length) items[0].focus()
        else drawerRef.value?.focus()
      })
    } else {
      document.removeEventListener('keydown', onKeyDown)
      document.body.style.overflow = ''
      if (lastFocused && typeof lastFocused.focus === 'function') {
        lastFocused.focus()
        lastFocused = null
      }
    }
  },
  { immediate: true },
)

onUnmounted(() => {
  document.removeEventListener('keydown', onKeyDown)
  document.body.style.overflow = ''
})
</script>

<template>
  <Teleport to="body">
    <Transition name="nd-fade">
      <div
        v-if="open"
        class="nd-backdrop"
        @click.self="emit('close')"
      >
        <aside
          ref="drawerRef"
          class="nd-drawer"
          role="dialog"
          aria-modal="true"
          :aria-label="ariaLabel || t('details')"
          tabindex="-1"
        >
          <header class="nd-drawer-head">
            <div class="nd-drawer-title">
              <slot name="header" />
            </div>
            <div class="nd-drawer-nav">
              <button
                type="button"
                class="mini"
                :disabled="!hasPrev"
                :title="t('drawerPrev')"
                @click="emit('prev')"
              >
                ←
              </button>
              <button
                type="button"
                class="mini"
                :disabled="!hasNext"
                :title="t('drawerNext')"
                @click="emit('next')"
              >
                →
              </button>
              <button
                type="button"
                class="mini nd-close-btn"
                :aria-label="t('close')"
                @click="emit('close')"
              >
                ✕
              </button>
            </div>
          </header>
          <div class="nd-drawer-body">
            <slot />
          </div>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>
