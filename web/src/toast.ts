import { ref } from 'vue'

export type ToastKind = 'info' | 'success' | 'warn' | 'error'
export type ToastItem = {
  id: number
  text: string
  kind: ToastKind
}

let seq = 1
export const toasts = ref<ToastItem[]>([])

export function pushToast(text: string, kind: ToastKind = 'info', durationMs = 3600) {
  if (!text) return
  const id = seq++
  toasts.value = [...toasts.value.slice(-4), { id, text, kind }]
  window.setTimeout(() => {
    dismissToast(id)
  }, durationMs)
}

export function dismissToast(id: number) {
  toasts.value = toasts.value.filter((t) => t.id !== id)
}
