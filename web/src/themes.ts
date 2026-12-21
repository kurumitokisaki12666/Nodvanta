import { ref } from 'vue'
import { Unzip, UnzipInflate } from 'fflate'
export type Pack = { name: string; author: string; version: string; variables: Record<string, string> }
export const builtins = ['dark', 'light', 'kurumi', 'black', 'frost']
export const builtinMetadata = builtins.map((name) => ({ name, version: __APP_VERSION__, author: 'Nodvanta' }))
export const packs = ref<Pack[]>([])
const allow = [
  'bg-base',
  'surface',
  'surface-subtle',
  'surface-hover',
  'input-bg',
  'text-primary',
  'text-secondary',
  'text-muted',
  'border',
  'border-strong',
  'accent',
  'accent-muted',
  'accent-border',
  'bar-normal',
  'bar-cpu',
  'track-bg',
  'warn',
  'danger',
].map((k) => '--' + k)
export function validate(p: Pack) {
  if (
    !p ||
    Object.keys(p).sort().join() !== 'author,name,variables,version' ||
    ![p.name, p.author].every(
      (s) => typeof s === 'string' && /^[\p{L}\p{N} ._-]{1,40}$/u.test(s) && s.trim() === s,
    ) ||
    builtins.includes(p.name) ||
    typeof p.version !== 'string' ||
    !/^\d{1,4}\.\d{1,4}\.\d{1,4}$/.test(p.version)
  )
    throw Error('Invalid theme metadata')
  if (
    !p.variables ||
    !Object.keys(p.variables).length ||
    Object.entries(p.variables).some(
      ([k, v]) => !allow.includes(k) || typeof v !== 'string' || !/^#[a-f0-9]{6}$/i.test(v),
    )
  )
    throw Error('Only allowed #RRGGBB variables are accepted')
  return p
}
export async function parseTheme(file: File) {
  if (file.size > 65536) throw Error('64 KB maximum')
  const bytes = new Uint8Array(await file.arrayBuffer())
  if (!file.name.toLowerCase().endsWith('.zip')) return validate(JSON.parse(new TextDecoder().decode(bytes)))
  let text = '',
    count = 0,
    complete = false
  const reader = new Unzip((entry) => {
    if (++count !== 1 || entry.name !== 'theme.json') throw Error('ZIP must contain only theme.json')
    const decoder = new TextDecoder('utf-8', { fatal: true })
    entry.ondata = (error, data, final) => {
      if (error) throw error
      if (text.length + data.length > 8192) throw Error('Theme too large')
      text += decoder.decode(data, { stream: !final })
      complete = final
    }
    entry.start()
  })
  reader.register(UnzipInflate)
  reader.push(bytes, true)
  if (!complete) throw Error('Incomplete ZIP')
  return validate(JSON.parse(text))
}
export function applyTheme(name: string) {
  const el = document.documentElement
  allow.forEach((key) => el.style.removeProperty(key))
  const custom = packs.value.find((p) => p.name === name)
  el.dataset.theme = builtins.includes(name) ? name : 'dark'
  if (custom)
    for (const [key, value] of Object.entries(validate(custom).variables)) el.style.setProperty(key, value)
}
export async function loadThemes() {
  const r = await fetch('/api/v1/public/themes')
  if (!r.ok) return 'dark'
  const data = await r.json()
  packs.value = data.packs.map(validate)
  return data.active as string
}
