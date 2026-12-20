import fs from 'node:fs'
import path from 'node:path'

const webRoot = path.resolve(import.meta.dirname, '..')
const srcRoot = path.join(webRoot, 'src')
const i18nFile = path.join(srcRoot, 'i18n.ts')

// Proper-noun whitelist explicitly permitted in templates
const PROPER_NOUNS = new Set([
  'Nodvanta',
  'CPU',
  'IP',
  'IPv4',
  'IPv6',
  'ASN',
  'Telegram',
  'Webhook',
  'TOTP',
  'Docker',
  'PWA',
  'ntfy',
  'Gotify',
  'YAML',
  'JSON',
  'HTTP',
  'HTTPS',
  'TCP',
  'ICMP',
  'DNS',
  'SSL',
  'SSRF',
  'UTC',
  'ID',
  'ms',
])

const errors = []

// 1. Verify zh and en dictionary key parity in web/src/i18n.ts
const i18nSource = fs.readFileSync(i18nFile, 'utf8').replace(/\r\n/g, '\n')
function extractBlockKeys(source, startMarker, endMarker) {
  const start = source.indexOf(startMarker)
  if (start === -1) {
    errors.push(`i18n.ts: could not find marker "${startMarker}"`)
    return new Set()
  }
  const end = source.indexOf(endMarker, start + startMarker.length)
  if (end === -1) {
    errors.push(`i18n.ts: could not find end marker "${endMarker}"`)
    return new Set()
  }
  const block = source.slice(start + startMarker.length, end)
  const keys = new Set()
  for (const line of block.split(/\r?\n/)) {
    const m = line.match(/^\s{2}([a-zA-Z0-9_]+)\s*:/)
    if (m) keys.add(m[1])
  }
  return keys
}

const zhKeys = extractBlockKeys(i18nSource, 'const zh = {', '} as const')
const enKeys = extractBlockKeys(i18nSource, 'const en: Record<MessageKey, string> = {', '\n}\n')

for (const k of zhKeys) {
  if (!enKeys.has(k)) errors.push(`i18n parity: key "${k}" is in zh but missing in en`)
}
for (const k of enKeys) {
  if (!zhKeys.has(k)) errors.push(`i18n parity: key "${k}" is in en but missing in zh`)
}

// 2. Scan all web/src/**/*.vue templates for hardcoded English or Chinese UI text
function walkVueFiles(dir) {
  const out = []
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) out.push(...walkVueFiles(full))
    else if (entry.name.endsWith('.vue')) out.push(full)
  }
  return out
}

const TECHNICAL_PLACEHOLDERS = [
  /^\d+\.\d+\.\d+\.\d+(?::\d+)?$/,
  /^version:\s*1/,
  /^\{"format_version":/,
]

function isAllowedText(text) {
  const trimmed = text.trim()
  if (!trimmed) return true
  if (/[\u4e00-\u9fff]/.test(trimmed)) return false
  const words = trimmed.match(/[A-Za-z]{2,}/g) || []
  for (const w of words) {
    if (!PROPER_NOUNS.has(w)) return false
  }
  return true
}

const vueFiles = walkVueFiles(srcRoot)
for (const file of vueFiles) {
  const rel = path.relative(webRoot, file).replace(/\\/g, '/')
  const content = fs.readFileSync(file, 'utf8')
  const tplMatch = content.match(/<template>([\s\S]*?)<\/template>/)
  if (!tplMatch) continue
  const tpl = tplMatch[1].replace(/<!--[\s\S]*?-->/g, '')

  // 2a. Check static UI attributes (placeholder, title, aria-label, alt) without leading ':'
  const attrRe = /(?:^|[\s<])(placeholder|title|aria-label|alt)=(["'])([\s\S]*?)\2/g
  let am
  while ((am = attrRe.exec(tpl)) !== null) {
    const [, attrName, , val] = am
    if (TECHNICAL_PLACEHOLDERS.some((re) => re.test(val.trim()))) continue
    if (!isAllowedText(val)) {
      errors.push(`${rel}: hardcoded static ${attrName}="${val}"`)
    }
  }

  // 2b. Strip tags (quote-aware so `=>` in Vue attributes does not terminate tags) and mustache {{ ... }}
  const textOnly = tpl
    .replace(/<(?:[^"'<>]|"[^"]*"|'[^']*')*>/g, '\n')
    .replace(/\{\{[\s\S]*?\}\}/g, ' ')

  for (const rawLine of textOnly.split(/\r?\n/)) {
    const cleaned = rawLine.replace(/&nbsp;|&amp;|&lt;|&gt;/g, ' ').trim()
    if (!cleaned) continue
    if (!isAllowedText(cleaned)) {
      errors.push(`${rel}: hardcoded template text "${cleaned}"`)
    }
  }
}

if (errors.length) {
  console.error(`FAIL: i18n check found ${errors.length} issue(s):`)
  for (const e of errors) console.error(`  - ${e}`)
  process.exit(1)
}

console.log(
  `PASS: i18n check verified ${zhKeys.size} zh/en keys in parity and 0 hardcoded UI strings across ${vueFiles.length} Vue files.`,
)
