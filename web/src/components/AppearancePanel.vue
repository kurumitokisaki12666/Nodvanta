<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import {
  appearanceConfig,
  applyAppearance,
  cloneAppearance,
  defaultAppearance,
  evaluateBgReadability,
  resolveBaseTheme,
  validateCustomCssClient,
  validateHttpsUrlClient,
  type AppearanceConfig,
  type ColorConfig,
  type WallpaperItem,
} from '../appearance'
import { formatError, useI18n } from '../i18n'

const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
  csrf: string
}>()
const emit = defineEmits<{ updated: [cfg: AppearanceConfig] }>()
const { lang, t } = useI18n()

const draft = ref<AppearanceConfig>(cloneAppearance(appearanceConfig.value))
const busy = ref(false)
const uploading = ref(false)
const message = ref('')
const errorMsg = ref('')
const newPresetName = ref('')
const importInput = ref<HTMLInputElement | null>(null)
const wallpapers = ref<WallpaperItem[]>([])

const cssErrorKey = computed(() => validateCustomCssClient(draft.value.custom_css))
const urlValid = computed(
  () => draft.value.background.mode !== 'url' || validateHttpsUrlClient(draft.value.background.url),
)
const hasActiveBg = computed(
  () =>
    (draft.value.background.mode === 'builtin' && !!draft.value.background.builtin_id) ||
    (draft.value.background.mode === 'upload' && !!draft.value.background.upload_id) ||
    (draft.value.background.mode === 'url' && !!draft.value.background.url.trim()),
)
const contrast = computed(() => evaluateBgReadability(draft.value))

const colorFields: { key: keyof ColorConfig; labelKey: 'appearanceColorAccent' | 'appearanceColorOnline' | 'appearanceColorWarn' | 'appearanceColorDanger' | 'appearanceColorChart'; fallback: string }[] = [
  { key: 'accent', labelKey: 'appearanceColorAccent', fallback: '#3fb950' },
  { key: 'online', labelKey: 'appearanceColorOnline', fallback: '#3fb950' },
  { key: 'warn', labelKey: 'appearanceColorWarn', fallback: '#d29922' },
  { key: 'danger', labelKey: 'appearanceColorDanger', fallback: '#f85149' },
  { key: 'chart_line', labelKey: 'appearanceColorChart', fallback: '#3fb950' },
]

const builtinPresets: { id: string; labelKey: 'appearancePresetDark' | 'appearancePresetKurumi' | 'appearancePresetLight' | 'appearancePresetBlack' }[] = [
  { id: 'dark', labelKey: 'appearancePresetDark' },
  { id: 'kurumi', labelKey: 'appearancePresetKurumi' },
  { id: 'light', labelKey: 'appearancePresetLight' },
  { id: 'black', labelKey: 'appearancePresetBlack' },
]

watch(
  draft,
  (val) => {
    applyAppearance(val, false)
  },
  { deep: true },
)

async function loadFromServer() {
  try {
    const r = await props.request('/api/v1/appearance')
    const data = (await r.json()) as AppearanceConfig
    appearanceConfig.value = data
    draft.value = cloneAppearance(data)
    applyAppearance(data, false)
  } catch (e) {
    errorMsg.value = formatError(lang.value, e)
  }
}

function selectBuiltinPreset(id: string) {
  draft.value.preset = id
  draft.value.colors = { accent: '', online: '', warn: '', danger: '', chart_line: '' }
}

function applySavedPreset(name: string) {
  const found = draft.value.saved_presets.find((p) => p.name === name)
  if (!found) return
  draft.value.preset = found.name
  draft.value.colors = { ...found.colors }
  draft.value.layout = { ...found.layout }
}

function saveCurrentAsPreset() {
  errorMsg.value = ''
  const name = newPresetName.value.trim()
  const builtins = ['dark', 'kurumi', 'light', 'black', 'frost']
  if (!name || name.length > 40 || builtins.includes(name)) {
    errorMsg.value = t('appearancePresetNameErr')
    return
  }
  const base = resolveBaseTheme(draft.value)
  const existingIdx = draft.value.saved_presets.findIndex((p) => p.name === name)
  const item = {
    name,
    base,
    colors: { ...draft.value.colors },
    layout: { ...draft.value.layout },
  }
  if (existingIdx >= 0) draft.value.saved_presets.splice(existingIdx, 1, item)
  else draft.value.saved_presets.push(item)
  draft.value.preset = name
  newPresetName.value = ''
  message.value = t('appearancePresetSavedMsg', { name })
}

function removeSavedPreset(name: string) {
  draft.value.saved_presets = draft.value.saved_presets.filter((p) => p.name !== name)
  if (draft.value.preset === name) draft.value.preset = 'dark'
}

function colorPickerValue(key: keyof ColorConfig, fallback: string): string {
  const v = draft.value.colors[key]
  return /^#[0-9a-fA-F]{6}$/.test(v) ? v : fallback
}

function onColorPick(key: keyof ColorConfig, ev: Event) {
  draft.value.colors[key] = (ev.target as HTMLInputElement).value
}

async function uploadBg(ev: Event) {
  const input = ev.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  errorMsg.value = ''
  message.value = t('appearanceBgUploading')
  uploading.value = true
  try {
    const resp = await fetch('/api/v1/appearance/background', {
      method: 'POST',
      credentials: 'include',
      headers: {
        'x-csrf-token': props.csrf,
        'x-filename': file.name.replace(/[^\x20-\x7e]/g, '_'),
      },
      body: await file.arrayBuffer(),
    })
    if (!resp.ok) {
      throw new Error(`${resp.status}`)
    }
    const updated = (await resp.json()) as AppearanceConfig
    appearanceConfig.value = updated
    draft.value.background.upload_id = updated.background.upload_id
    draft.value.background.mode = 'upload'
    message.value = t('appearanceBgUploadOk')
    emit('updated', updated)
  } catch {
    errorMsg.value = t('appearanceBgUploadErr')
    message.value = ''
  } finally {
    uploading.value = false
    input.value = ''
  }
}

async function clearBg() {
  busy.value = true
  errorMsg.value = ''
  try {
    const r = await props.request('/api/v1/appearance/background', { method: 'DELETE' })
    const updated = (await r.json()) as AppearanceConfig
    appearanceConfig.value = updated
    draft.value.background.mode = 'none'
    draft.value.background.url = ''
    draft.value.background.upload_id = null
    message.value = t('appearanceBgCleared')
    emit('updated', updated)
  } catch (e) {
    errorMsg.value = formatError(lang.value, e)
  } finally {
    busy.value = false
  }
}

async function saveAppearance() {
  errorMsg.value = ''
  message.value = ''
  if (cssErrorKey.value === 'css_too_large') {
    errorMsg.value = t('appearanceCssTooLargeErr')
    return
  }
  if (cssErrorKey.value === 'css_forbidden') {
    errorMsg.value = t('appearanceCssForbiddenErr')
    return
  }
  if (!urlValid.value) {
    errorMsg.value = t('appearanceBgUrlErr')
    return
  }
  busy.value = true
  try {
    const r = await props.request('/api/v1/appearance', {
      method: 'PUT',
      body: JSON.stringify(draft.value),
    })
    const saved = (await r.json()) as AppearanceConfig
    appearanceConfig.value = saved
    draft.value = cloneAppearance(saved)
    applyAppearance(saved, false)
    localStorage.setItem('nodvanta_theme', resolveBaseTheme(saved))
    message.value = t('appearanceSavedMsg')
    emit('updated', saved)
  } catch (e) {
    errorMsg.value = formatError(lang.value, e)
  } finally {
    busy.value = false
  }
}

async function resetDefaults() {
  if (!window.confirm(t('appearanceResetConfirm'))) return
  busy.value = true
  errorMsg.value = ''
  try {
    const r = await props.request('/api/v1/appearance/reset', { method: 'POST' })
    const resetCfg = (await r.json()) as AppearanceConfig
    appearanceConfig.value = resetCfg
    draft.value = cloneAppearance(resetCfg)
    applyAppearance(resetCfg, false)
    localStorage.setItem('nodvanta_theme', 'dark')
    message.value = t('appearanceResetDone')
    emit('updated', resetCfg)
  } catch (e) {
    errorMsg.value = formatError(lang.value, e)
  } finally {
    busy.value = false
  }
}

function exportJson() {
  const payload = cloneAppearance(draft.value)
  payload.background.upload_id = null
  const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = 'nodvanta-appearance.json'
  a.click()
  URL.revokeObjectURL(url)
}

async function importJson(ev: Event) {
  const input = ev.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  errorMsg.value = ''
  try {
    const raw = JSON.parse(await file.text()) as Partial<AppearanceConfig>
    const base = defaultAppearance()
    const merged: AppearanceConfig = {
      preset: typeof raw.preset === 'string' ? raw.preset : base.preset,
      background: {
        ...base.background,
        ...(raw.background || {}),
        upload_id: draft.value.background.upload_id,
      },
      colors: { ...base.colors, ...(raw.colors || {}) },
      layout: { ...base.layout, ...(raw.layout || {}) },
      visibility: { ...base.visibility, ...(raw.visibility || {}) },
      custom_css: typeof raw.custom_css === 'string' ? raw.custom_css : '',
      saved_presets: Array.isArray(raw.saved_presets) ? raw.saved_presets : [],
    }
    if (merged.background.mode === 'upload' && !merged.background.upload_id) {
      merged.background.mode = 'none'
    }
    if (validateCustomCssClient(merged.custom_css)) {
      throw new Error('css')
    }
    draft.value = merged
    message.value = t('appearanceImportDone')
  } catch {
    errorMsg.value = t('appearanceImportErr')
  } finally {
    input.value = ''
  }
}

async function loadWallpapers() {
  try {
    const r = await fetch('/api/v1/wallpapers')
    if (r.ok) {
      wallpapers.value = (await r.json()) as WallpaperItem[]
    }
  } catch {
    wallpapers.value = []
  }
}

function selectBuiltinWallpaper(item: WallpaperItem) {
  draft.value.background.mode = 'builtin'
  draft.value.background.builtin_id = item.id
  message.value = t('appearanceWallpaperSelected', { name: lang.value === 'zh' ? item.name_zh : item.name_en })
}

onMounted(() => {
  void loadFromServer()
  void loadWallpapers()
})
</script>

<template>
  <section class="panel panel-body">
    <div class="appearance-toolbar">
      <div>
        <p class="eyebrow">{{ t('appearanceEyebrow') }}</p>
        <h2>{{ t('appearanceHeading') }}</h2>
        <p class="hint">{{ t('appearanceHint') }}</p>
      </div>
      <div class="appearance-actions">
        <button type="button" class="mini" :disabled="busy" @click="exportJson">{{ t('appearanceExportJson') }}</button>
        <button type="button" class="mini" :disabled="busy" @click="importInput?.click()">{{ t('appearanceImportJson') }}</button>
        <input ref="importInput" type="file" accept=".json,application/json" style="display: none" @change="importJson" />
        <button type="button" class="mini danger" :disabled="busy" @click="resetDefaults">{{ t('appearanceResetBtn') }}</button>
        <button type="button" class="primary" :disabled="busy || !!cssErrorKey || !urlValid" @click="saveAppearance">
          {{ busy ? t('appearanceSaving') : t('appearanceSaveBtn') }}
        </button>
      </div>
    </div>

    <p v-if="errorMsg" class="error">{{ errorMsg }}</p>
    <p v-if="message" class="status-msg">{{ message }}</p>

    <div class="appearance-grid">
      <!-- 1. Custom background -->
      <article class="appearance-card">
        <h3>{{ t('appearanceBgTitle') }}</h3>
        <label>
          {{ t('appearanceBgModeLabel') }}
          <select v-model="draft.background.mode">
            <option value="none">{{ t('appearanceBgModeNone') }}</option>
            <option value="builtin">{{ t('appearanceBgModeBuiltin') }}</option>
            <option value="upload">{{ t('appearanceBgModeUpload') }}</option>
            <option value="url">{{ t('appearanceBgModeUrl') }}</option>
          </select>
        </label>

        <div class="wallpaper-gallery-block">
          <div class="wallpaper-gallery-head">
            <span>{{ t('appearanceWallpaperGalleryTitle') }}</span>
            <span class="hint">{{ t('appearanceWallpaperGalleryHint') }}</span>
          </div>
          <div class="wallpaper-grid">
            <button
              v-for="wp in wallpapers"
              :key="wp.id"
              type="button"
              class="wallpaper-tile"
              :class="{ active: draft.background.mode === 'builtin' && draft.background.builtin_id === wp.id }"
              @click="selectBuiltinWallpaper(wp)"
            >
              <img :src="wp.url" :alt="lang === 'zh' ? wp.name_zh : wp.name_en" loading="lazy" />
              <div class="wallpaper-tile-meta">
                <span class="wallpaper-tile-name">{{ lang === 'zh' ? wp.name_zh : wp.name_en }}</span>
                <span class="wallpaper-tile-tag">{{ wp.source === 'local' ? t('appearanceWallpaperLocalTag') : wp.resolution }}</span>
              </div>
            </button>
          </div>
        </div>

        <div v-if="draft.background.mode === 'upload'" class="stack-sm">
          <label>
            {{ t('appearanceBgUploadLabel') }}
            <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" :disabled="uploading" @change="uploadBg" />
          </label>
          <p v-if="draft.background.upload_id" class="hint">{{ t('appearanceBgUploadedTip') }}</p>
        </div>

        <label v-if="draft.background.mode === 'url'">
          {{ t('appearanceBgUrlLabel') }}
          <input
            v-model="draft.background.url"
            type="url"
            :placeholder="t('appearanceBgUrlPlaceholder')"
          />
          <span v-if="!urlValid" class="error">{{ t('appearanceBgUrlErr') }}</span>
        </label>

        <div class="range-field">
          <div class="range-field-head">
            <span>{{ t('appearanceBgBlur') }}</span>
            <b>{{ `${draft.background.blur_px} px` }}</b>
          </div>
          <input v-model.number="draft.background.blur_px" type="range" min="0" max="40" step="1" />
        </div>

        <div class="range-field">
          <div class="range-field-head">
            <span>{{ t('appearanceBgOverlay') }}</span>
            <b>{{ Math.round(draft.background.overlay_opacity * 100) }}%</b>
          </div>
          <input v-model.number="draft.background.overlay_opacity" type="range" min="0" max="0.95" step="0.01" />
        </div>

        <label>
          {{ t('appearanceBgPos') }}
          <select v-model="draft.background.position">
            <option value="cover">{{ t('appearanceBgPosCover') }}</option>
            <option value="center">{{ t('appearanceBgPosCenter') }}</option>
            <option value="repeat">{{ t('appearanceBgPosRepeat') }}</option>
          </select>
        </label>

        <div v-if="hasActiveBg" class="contrast-banner" :class="contrast.level">
          {{
            contrast.level === 'ok'
              ? t('appearanceContrastOk', { ratio: contrast.estimatedRatio })
              : contrast.level === 'warn'
                ? t('appearanceContrastWarn', { ratio: contrast.estimatedRatio })
                : t('appearanceContrastDanger', { ratio: contrast.estimatedRatio })
          }}
        </div>

        <div class="appearance-actions">
          <button type="button" class="mini" :disabled="busy" @click="clearBg">{{ t('appearanceBgClearBtn') }}</button>
        </div>
      </article>

      <!-- 2. Presets & colors -->
      <article class="appearance-card">
        <h3>{{ t('appearanceColorsTitle') }}</h3>
        <div class="preset-chip-row">
          <button
            v-for="p in builtinPresets"
            :key="p.id"
            type="button"
            class="nav-pill"
            :class="{ active: draft.preset === p.id }"
            @click="selectBuiltinPreset(p.id)"
          >
            {{ t(p.labelKey) }}
          </button>
        </div>

        <div class="color-grid">
          <div v-for="cf in colorFields" :key="cf.key" class="color-field">
            <span>{{ t(cf.labelKey) }}</span>
            <div class="color-input-row">
              <input
                type="color"
                :value="colorPickerValue(cf.key, cf.fallback)"
                :aria-label="t(cf.labelKey)"
                @input="onColorPick(cf.key, $event)"
              />
              <input v-model="draft.colors[cf.key]" type="text" maxlength="7" :placeholder="cf.fallback" />
              <button type="button" class="mini" @click="draft.colors[cf.key] = ''">{{ t('appearanceColorReset') }}</button>
            </div>
          </div>
        </div>

        <div class="appearance-actions">
          <input
            v-model="newPresetName"
            type="text"
            maxlength="40"
            :placeholder="t('appearanceSavePresetPlaceholder')"
          />
          <button type="button" class="mini" @click="saveCurrentAsPreset">{{ t('appearanceSavePresetBtn') }}</button>
        </div>

        <div v-if="draft.saved_presets.length" class="preset-chip-row">
          <span v-for="sp in draft.saved_presets" :key="sp.name" class="saved-preset-item">
            <button
              type="button"
              class="mini"
              :class="{ active: draft.preset === sp.name }"
              @click="applySavedPreset(sp.name)"
            >
              {{ sp.name }}
            </button>
            <button type="button" class="mini danger" @click="removeSavedPreset(sp.name)">×</button>
          </span>
        </div>
      </article>

      <!-- 3. Density & geometry -->
      <article class="appearance-card">
        <h3>{{ t('appearanceLayoutTitle') }}</h3>
        <label>
          {{ t('appearanceDensityLabel') }}
          <select v-model="draft.layout.density">
            <option value="compact">{{ t('appearanceDensityCompact') }}</option>
            <option value="normal">{{ t('appearanceDensityNormal') }}</option>
            <option value="comfortable">{{ t('appearanceDensityComfortable') }}</option>
          </select>
        </label>

        <div class="range-field">
          <div class="range-field-head">
            <span>{{ t('appearanceRadiusLabel') }}</span>
            <b>{{ `${draft.layout.radius_px} px` }}</b>
          </div>
          <input v-model.number="draft.layout.radius_px" type="range" min="0" max="16" step="1" />
        </div>

        <div class="range-field">
          <div class="range-field-head">
            <span>{{ t('appearanceFontSizeLabel') }}</span>
            <b>{{ `${draft.layout.font_size_px} px` }}</b>
          </div>
          <input v-model.number="draft.layout.font_size_px" type="range" min="12" max="16" step="1" />
        </div>

        <div class="range-field">
          <div class="range-field-head">
            <span>{{ t('appearanceMaxWidthLabel') }}</span>
            <b>{{ `${draft.layout.max_width_px} px` }}</b>
          </div>
          <input v-model.number="draft.layout.max_width_px" type="range" min="1040" max="1680" step="20" />
        </div>
      </article>

      <!-- 4. Status page visibility & defaults -->
      <article class="appearance-card">
        <h3>{{ t('appearanceVisibilityTitle') }}</h3>
        <div class="toggle-grid">
          <label class="toggle-item">
            <input v-model="draft.visibility.show_region" type="checkbox" />
            <span>{{ t('appearanceShowRegion') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.show_provider" type="checkbox" />
            <span>{{ t('appearanceShowProvider') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.show_expiry" type="checkbox" />
            <span>{{ t('appearanceShowExpiry') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.show_remaining_value" type="checkbox" />
            <span>{{ t('appearanceShowRemainingValue') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.show_sanwang" type="checkbox" />
            <span>{{ t('appearanceShowSanwang') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.show_uptime_90d" type="checkbox" />
            <span>{{ t('appearanceShowUptime90d') }}</span>
          </label>
          <label class="toggle-item">
            <input v-model="draft.visibility.default_expand_nodes" type="checkbox" />
            <span>{{ t('appearanceDefaultExpand') }}</span>
          </label>
        </div>

        <label>
          {{ t('appearanceDefaultSanwangFamily') }}
          <select v-model="draft.visibility.default_sanwang_family">
            <option value="ipv4">{{ t('labelIpv4') }}</option>
            <option value="ipv6">{{ t('labelIpv6') }}</option>
          </select>
        </label>
      </article>

      <!-- 5. Custom CSS -->
      <article class="appearance-card full-span">
        <h3>{{ t('appearanceCssTitle') }}</h3>
        <p class="hint">{{ t('appearanceCssHint') }}</p>
        <textarea
          v-model="draft.custom_css"
          class="css-editor"
          :placeholder="t('appearanceCssPlaceholder')"
          spellcheck="false"
        />
        <p v-if="cssErrorKey === 'css_forbidden'" class="error">{{ t('appearanceCssForbiddenErr') }}</p>
        <p v-else-if="cssErrorKey === 'css_too_large'" class="error">{{ t('appearanceCssTooLargeErr') }}</p>
      </article>
    </div>
  </section>
</template>
