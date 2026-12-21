import { ref } from 'vue'

export type BgMode = 'none' | 'builtin' | 'upload' | 'url'
export type BgPosition = 'cover' | 'center' | 'repeat'
export type DensityMode = 'compact' | 'normal' | 'comfortable'
export type SanwangDefaultFamily = 'ipv4' | 'ipv6'

export type WallpaperItem = {
  id: string
  name_zh: string
  name_en: string
  url: string
  source: 'builtin' | 'local'
  resolution: string
  license: string
}

export type BackgroundConfig = {
  mode: BgMode
  url: string
  upload_id: string | null
  builtin_id?: string | null
  blur_px: number
  overlay_opacity: number
  position: BgPosition
}

export type ColorConfig = {
  accent: string
  online: string
  warn: string
  danger: string
  chart_line: string
}

export type LayoutConfig = {
  density: DensityMode
  radius_px: number
  font_size_px: number
  max_width_px: number
}

export type VisibilityConfig = {
  show_region: boolean
  show_provider: boolean
  show_expiry: boolean
  show_remaining_value: boolean
  show_sanwang: boolean
  show_uptime_90d: boolean
  default_expand_nodes: boolean
  default_sanwang_family: SanwangDefaultFamily
}

export type SavedPreset = {
  name: string
  base: string
  colors: ColorConfig
  layout: LayoutConfig
}

export type AppearanceConfig = {
  preset: string
  background: BackgroundConfig
  colors: ColorConfig
  layout: LayoutConfig
  visibility: VisibilityConfig
  custom_css: string
  saved_presets: SavedPreset[]
}

export const APPEARANCE_BUILTIN_PRESETS = ['dark', 'kurumi', 'light', 'black'] as const

export function defaultAppearance(): AppearanceConfig {
  return {
    preset: 'dark',
    background: {
      mode: 'none',
      url: '',
      upload_id: null,
      builtin_id: null,
      blur_px: 4,
      overlay_opacity: 0.54,
      position: 'cover',
    },
    colors: {
      accent: '',
      online: '',
      warn: '',
      danger: '',
      chart_line: '',
    },
    layout: {
      density: 'normal',
      radius_px: 14,
      font_size_px: 13,
      max_width_px: 1360,
    },
    visibility: {
      show_region: true,
      show_provider: true,
      show_expiry: true,
      show_remaining_value: true,
      show_sanwang: true,
      show_uptime_90d: true,
      default_expand_nodes: false,
      default_sanwang_family: 'ipv4',
    },
    custom_css: '',
    saved_presets: [],
  }
}

export const appearanceConfig = ref<AppearanceConfig>(defaultAppearance())
export const appearanceLoaded = ref(false)

export function cloneAppearance(cfg: AppearanceConfig): AppearanceConfig {
  return JSON.parse(JSON.stringify(cfg)) as AppearanceConfig
}

function hexToRgb(hex: string): [number, number, number] | null {
  if (!/^#[0-9a-fA-F]{6}$/.test(hex)) return null
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ]
}

export function validateCustomCssClient(css: string): string | null {
  if (!css) return null
  if (new TextEncoder().encode(css).length > 16384) return 'css_too_large'
  const stripped = css
    .replace(/\/\*[\s\S]*?\*\//g, ' ')
    .replace(/\\([0-9a-fA-F]{1,6})\s?/g, (_, h: string) => {
      const cp = parseInt(h, 16)
      return cp > 0 && cp <= 0x10ffff ? String.fromCodePoint(cp) : ''
    })
    .replace(/\\(.)/g, '$1')
    .toLowerCase()
  const compact = stripped.replace(/\s+/g, '')
  for (const bad of [
    '@import',
    'url(',
    'image-set(',
    '@font-face',
    'expression(',
    'javascript:',
    'vbscript:',
    'behavior:',
    '-moz-binding',
    '</style',
    '<script',
  ]) {
    if (stripped.includes(bad) || compact.includes(bad)) return 'css_forbidden'
  }
  return null
}

export function validateHttpsUrlClient(raw: string): boolean {
  const s = raw.trim()
  if (!s) return true
  if (s.length > 1024 || /[\s"'()<>\\]/.test(s)) return false
  try {
    const u = new URL(s)
    return u.protocol === 'https:' && !!u.hostname
  } catch {
    return false
  }
}

export type ContrastAssessment = {
  level: 'ok' | 'warn' | 'danger'
  estimatedRatio: number
}

/**
 * Evaluates text readability over a custom background image using worst-case
 * bright/dark image pixels blended under the configured overlay opacity.
 */
export function evaluateBgReadability(cfg: AppearanceConfig): ContrastAssessment {
  const baseTheme = resolveBaseTheme(cfg)
  const isLight = baseTheme === 'light'
  const alpha = Math.max(0, Math.min(0.95, cfg.background.overlay_opacity))
  // Worst-case underlying image luminance blended through overlay + blurred/dimmed backdrop
  const worstOverlayLum = isLight ? 1 - (1 - alpha) * 0.65 : (1 - alpha) * 0.65
  const textLum = isLight ? 0.02 : 0.88
  const hi = Math.max(worstOverlayLum, textLum)
  const lo = Math.min(worstOverlayLum, textLum)
  const ratio = Number(((hi + 0.05) / (lo + 0.05)).toFixed(1))
  if (ratio >= 4.5) return { level: 'ok', estimatedRatio: ratio }
  if (ratio >= 3.0) return { level: 'warn', estimatedRatio: ratio }
  return { level: 'danger', estimatedRatio: ratio }
}

export function resolveBaseTheme(cfg: AppearanceConfig): string {
  const builtins = ['dark', 'kurumi', 'light', 'black', 'frost']
  if (builtins.includes(cfg.preset)) return cfg.preset
  const saved = cfg.saved_presets.find((p) => p.name === cfg.preset)
  if (saved && builtins.includes(saved.base)) return saved.base
  return 'dark'
}

export function activeBackgroundImageUrl(cfg: AppearanceConfig): string | null {
  if (cfg.background.mode === 'builtin' && cfg.background.builtin_id) {
    const bid = cfg.background.builtin_id
    if (bid.startsWith('local/')) {
      return `/api/v1/wallpapers/local/${encodeURIComponent(bid.slice('local/'.length))}`
    }
    return `/wallpapers/${encodeURIComponent(bid)}.jpg`
  }
  if (cfg.background.mode === 'upload' && cfg.background.upload_id) {
    return `/api/v1/public/appearance/background?v=${encodeURIComponent(cfg.background.upload_id)}`
  }
  if (cfg.background.mode === 'url' && cfg.background.url.trim() && validateHttpsUrlClient(cfg.background.url)) {
    return cfg.background.url.trim()
  }
  return null
}

function ensureStyleElement(): HTMLStyleElement {
  let el = document.getElementById('nodvanta-custom-css') as HTMLStyleElement | null
  if (!el) {
    el = document.createElement('style')
    el.id = 'nodvanta-custom-css'
    document.head.appendChild(el)
  }
  return el
}

export function applyAppearance(cfg: AppearanceConfig, respectVisitorTheme = false) {
  const root = document.documentElement
  const body = document.body

  // 1. Base theme
  if (!respectVisitorTheme || !localStorage.getItem('nodvanta_theme')) {
    root.dataset.theme = resolveBaseTheme(cfg)
  }

  // 2. Colors
  const setOrRemove = (prop: string, val: string) => {
    if (val && /^#[0-9a-fA-F]{6}$/.test(val)) root.style.setProperty(prop, val)
    else root.style.removeProperty(prop)
  }
  setOrRemove('--accent', cfg.colors.accent)
  setOrRemove('--bar-cpu', cfg.colors.online || cfg.colors.accent)
  setOrRemove('--online', cfg.colors.online)
  setOrRemove('--warn', cfg.colors.warn)
  setOrRemove('--danger', cfg.colors.danger)
  setOrRemove('--chart-line', cfg.colors.chart_line)

  const accentRgb = hexToRgb(cfg.colors.accent)
  if (accentRgb) {
    root.style.setProperty('--accent-muted', `rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, 0.14)`)
    root.style.setProperty('--accent-border', `rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, 0.42)`)
  } else {
    root.style.removeProperty('--accent-muted')
    root.style.removeProperty('--accent-border')
  }

  // 3. Layout: density, radius, font size, max width
  root.dataset.density = cfg.layout.density || 'normal'
  const rad = Math.max(0, Math.min(20, Math.round(cfg.layout.radius_px ?? 14)))
  root.style.setProperty('--radius-sm', `${Math.max(4, rad - 4)}px`)
  root.style.setProperty('--radius-md', `${rad}px`)
  root.style.setProperty('--radius-lg', `${Math.min(24, rad + 2)}px`)
  const fs = Math.max(12, Math.min(16, Math.round(cfg.layout.font_size_px ?? 13)))
  root.style.setProperty('--base-font-size', `${fs}px`)
  const mw = Math.max(1040, Math.min(1680, Math.round(cfg.layout.max_width_px ?? 1360)))
  root.style.setProperty('--content-max-width', `${mw}px`)

  // 4. Custom background layer
  const bgUrl = activeBackgroundImageUrl(cfg)
  if (bgUrl) {
    body.classList.add('has-custom-bg')
    root.style.setProperty('--app-bg-image', `url("${bgUrl}")`)
    root.style.setProperty('--app-bg-blur', `${Math.max(0, Math.min(40, cfg.background.blur_px || 0))}px`)
    const alpha = Math.max(0, Math.min(0.95, cfg.background.overlay_opacity ?? 0.72))
    const isLight = root.dataset.theme === 'light'
    root.style.setProperty(
      '--app-bg-overlay',
      isLight ? `rgba(241, 244, 247, ${alpha})` : `rgba(10, 12, 16, ${alpha})`,
    )
    if (cfg.background.position === 'repeat') {
      root.style.setProperty('--app-bg-size', 'auto')
      root.style.setProperty('--app-bg-repeat', 'repeat')
      root.style.setProperty('--app-bg-pos', 'top left')
    } else if (cfg.background.position === 'center') {
      root.style.setProperty('--app-bg-size', 'contain')
      root.style.setProperty('--app-bg-repeat', 'no-repeat')
      root.style.setProperty('--app-bg-pos', 'center center')
    } else {
      root.style.setProperty('--app-bg-size', 'cover')
      root.style.setProperty('--app-bg-repeat', 'no-repeat')
      root.style.setProperty('--app-bg-pos', 'center center')
    }
  } else {
    body.classList.remove('has-custom-bg')
    root.style.removeProperty('--app-bg-image')
    root.style.removeProperty('--app-bg-blur')
    root.style.removeProperty('--app-bg-overlay')
    root.style.removeProperty('--app-bg-size')
    root.style.removeProperty('--app-bg-repeat')
    root.style.removeProperty('--app-bg-pos')
  }

  // 5. Safe custom CSS
  const styleEl = ensureStyleElement()
  if (cfg.custom_css && !validateCustomCssClient(cfg.custom_css)) {
    styleEl.textContent = cfg.custom_css
  } else {
    styleEl.textContent = ''
  }
}

export async function loadPublicAppearance(respectVisitorTheme = true): Promise<AppearanceConfig> {
  try {
    const r = await fetch('/api/v1/public/appearance')
    if (r.ok) {
      const data = (await r.json()) as AppearanceConfig
      appearanceConfig.value = data
      appearanceLoaded.value = true
      applyAppearance(data, respectVisitorTheme)
      return data
    }
  } catch {
    // fallback to defaults
  }
  appearanceLoaded.value = true
  applyAppearance(appearanceConfig.value, respectVisitorTheme)
  return appearanceConfig.value
}
