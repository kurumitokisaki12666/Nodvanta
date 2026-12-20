import { ref } from 'vue'

export type SanwangIpVer = 'v4' | 'v6'

const STORAGE_KEY = 'nodvanta_sw_ver_by_node'

function loadStoredMap(): Record<string, SanwangIpVer> {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return {}
    const parsed = JSON.parse(raw) as Record<string, unknown>
    const clean: Record<string, SanwangIpVer> = {}
    for (const [k, v] of Object.entries(parsed)) {
      if (v === 'v4' || v === 'v6') clean[k] = v
    }
    return clean
  } catch {
    return {}
  }
}

export const nodeSanwangVer = ref<Record<string, SanwangIpVer>>(loadStoredMap())

function persist() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(nodeSanwangVer.value))
  } catch {
    // Ignore storage quota or private-mode errors
  }
}

export function getNodeSanwangVer(nodeId: string, fallback: SanwangIpVer = 'v4'): SanwangIpVer {
  return nodeSanwangVer.value[nodeId] ?? fallback
}

export function setNodeSanwangVer(nodeId: string, ver: SanwangIpVer) {
  if (nodeSanwangVer.value[nodeId] === ver) return
  nodeSanwangVer.value = { ...nodeSanwangVer.value, [nodeId]: ver }
  persist()
}

export function setAllNodesSanwangVer(nodeIds: string[], ver: SanwangIpVer) {
  const next = { ...nodeSanwangVer.value }
  for (const id of nodeIds) {
    next[id] = ver
  }
  nodeSanwangVer.value = next
  persist()
}
