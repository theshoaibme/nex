<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  Activity,
  Check,
  Cloud,
  Copy,
  Cpu,
  Database,
  HardDrive,
  KeyRound,
  Lock,
  Moon,
  Network,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sun,
  Terminal,
  Thermometer,
  Trash2,
} from '@lucide/vue'
import deviceCloudImg from '@/assets/device-cloud.svg'
import deviceLaptopImg from '@/assets/device-laptop.png'
import devicePcImg from '@/assets/device-pc.png'
import DeviceEditDialog, { type DeviceEditPayload } from '@/components/DeviceEditDialog.vue'
import TopologyCanvas, { type MeshNode } from '@/components/TopologyCanvas.vue'
import Badge from '@/components/ui/Badge.vue'
import Button from '@/components/ui/Button.vue'
import Card from '@/components/ui/Card.vue'
import CardContent from '@/components/ui/CardContent.vue'
import CardHeader from '@/components/ui/CardHeader.vue'
import CardTitle from '@/components/ui/CardTitle.vue'
import Input from '@/components/ui/Input.vue'
import Progress from '@/components/ui/Progress.vue'

type NavSection = 'mesh' | 'storage' | 'cli' | 'security'

interface ApiNodeSnapshot {
  node_id: string
  display_name: string | null
  device_type: 'laptop' | 'pc' | 'cloud'
  cloud_provider: string | null
  auto_control: boolean
  cpu_quota_pct: number
  ram_quota_mb: number | null
  os_name: string
  io_backend: string
  gpu_backend: string
  role: 'Admin' | 'Operator' | 'Worker' | 'StorageOnly'
  mode: 'Eco' | 'Balanced' | 'Turbo' | 'RamFocus' | 'GpuFocus'
  resources: {
    cpu_cores: number
    total_ram_mb: number
    available_ram_mb: number
    gpu_name: string | null
    vram_mb: number
  }
  max_temp_celsius: number | null
  health: 'Healthy' | 'WarmThrottled' | 'OverheatedDraining'
}

interface ApiPeerInfo {
  node_id: string
  quic_addr: string
  snapshot: ApiNodeSnapshot
  last_seen_unix: number
}

interface ApiStatusResponse {
  node_id: string
  quic_addr: string
  discovery_addr: string
  http_addr: string
  active_pin: string | null
  pin_expires_at_unix: number | null
  local: ApiNodeSnapshot
  peers: ApiPeerInfo[]
}

interface StorageBackendInfo {
  name: string
  cipher: string
  status: string
}

interface ApiStorageResponse {
  store_path: string
  chunk_count: number
  total_bytes: number
  auto_sync: boolean
  cipher: string
  backends: StorageBackendInfo[]
}

interface IssuedTokenInfo {
  subject: string
  role: string
  scope: string
  expires_at_unix: number
  mac_hex: string
  verified: boolean
}

interface ApiSecurityResponse {
  node_id: string
  identity: string
  transport: string
  integrity: string
  issued_tokens: IssuedTokenInfo[]
}

const API_BASE = import.meta.env.VITE_NEX_API_URL || ''

const isDark = ref(true)
const activeNav = ref<NavSection>('mesh')
const daemonConnected = ref(false)
const daemonError = ref<string | null>(null)
const discoveryAddr = ref('127.0.0.1:47822')

const nodes = ref<MeshNode[]>([])
const selectedNodeId = ref<string | null>(null)
const deviceInputRef = ref<HTMLElement | null>(null)

// Share Pin state (synced with daemon)
const sharePin = ref<string | null>(null)
const pinExpiresAtUnix = ref<number | null>(null)
const nowUnixSec = ref(Math.floor(Date.now() / 1000))
const copiedKey = ref<string | null>(null)

const pinTtlSec = computed(() => {
  if (!pinExpiresAtUnix.value) return 0
  return Math.max(0, pinExpiresAtUnix.value - nowUnixSec.value)
})

// Connect / Join form state
const newNodeName = ref('')
const newDeviceType = ref<'laptop' | 'pc' | 'cloud'>('laptop')
const newCloudProvider = ref('Google Colab')
const joinPeer = ref('')
const joinPin = ref('')
const formError = ref<string | null>(null)
const isConnecting = ref(false)

// Full Edit Dialog state
const editDialogOpen = ref(false)
const isSavingEdit = ref(false)

// Storage state
const storageInfo = ref<ApiStorageResponse | null>(null)
const chunkInput = ref('')
const lastStoredHash = ref<string | null>(null)

// Security state
const securityInfo = ref<ApiSecurityResponse | null>(null)
const tokenSubject = ref('colab-worker')
const tokenScope = ref('cluster:compute')
const tokenRole = ref<'Admin' | 'Operator' | 'Worker' | 'StorageOnly'>('Worker')

const selectedNode = computed(
  () => nodes.value.find((n) => n.id === selectedNodeId.value) ?? null,
)

const cliCommands = computed(() => [
  { label: 'Start Host', cmd: 'cargo run -p nex-cli -- start --discovery-port 47822' },
  { label: 'Create Pin', cmd: 'cargo run -p nex-cli -- pin create' },
  {
    label: 'Join Mesh',
    cmd: `cargo run -p nex-cli -- join --pin ${sharePin.value ?? '<PIN>'} --peer ${joinPeer.value || discoveryAddr.value}`,
  },
  {
    label: 'Cloud Join (Colab / Kaggle)',
    cmd: `nex join --pin ${sharePin.value ?? '<PIN>'} --peer ${discoveryAddr.value} --device-type cloud --provider colab`,
  },
  { label: 'Status', cmd: 'cargo run -p nex-cli -- status' },
  { label: 'Probe', cmd: 'cargo run -p nex-cli -- probe' },
])

function toMeshNode(
  snap: ApiNodeSnapshot,
  role: 'Host' | 'Peer',
  address: string,
  allIds: string[],
): MeshNode {
  const totalGb = Math.max(1, Math.round(snap.resources.total_ram_mb / 1024))
  const availGb = Math.min(totalGb, Math.round(snap.resources.available_ram_mb / 1024))
  const usedGb = Math.max(0, totalGb - availGb)
  const cpuUsed = snap.auto_control
    ? Math.min(100, Math.max(5, Math.round((usedGb / totalGb) * 100)))
    : snap.cpu_quota_pct
  return {
    id: snap.node_id,
    name: snap.display_name || (role === 'Host' ? `${snap.os_name} Host` : snap.node_id),
    deviceType: snap.device_type,
    cloudProvider: snap.cloud_provider,
    autoControl: snap.auto_control,
    cpuQuotaPct: snap.cpu_quota_pct,
    ramQuotaMb: snap.ram_quota_mb,
    nodeRole: snap.role,
    mode: snap.mode,
    role,
    address,
    status: snap.health === 'OverheatedDraining' ? 'offline' : 'online',
    cpuPct: cpuUsed,
    ramUsedGb: usedGb,
    ramTotalGb: totalGb,
    gpuPct: snap.resources.vram_mb > 0 ? 45 : null,
    tempC: snap.max_temp_celsius !== null ? Math.round(snap.max_temp_celsius) : null,
    connectedTo: allIds.filter((id) => id !== snap.node_id),
  }
}

async function fetchStatus() {
  try {
    const res = await fetch(`${API_BASE}/api/status`)
    if (!res.ok) throw new Error(`HTTP ${res.status}`)
    const data: ApiStatusResponse = await res.json()
    daemonConnected.value = true
    daemonError.value = null
    discoveryAddr.value = data.discovery_addr
    sharePin.value = data.active_pin
    pinExpiresAtUnix.value = data.pin_expires_at_unix

    const allIds = [data.local.node_id, ...data.peers.map((p) => p.node_id)]
    const hostNode = toMeshNode(data.local, 'Host', data.quic_addr, allIds)
    const peerNodes = data.peers.map((p) => toMeshNode(p.snapshot, 'Peer', p.quic_addr, allIds))
    nodes.value = [hostNode, ...peerNodes]

    if (!selectedNodeId.value || !allIds.includes(selectedNodeId.value)) {
      selectedNodeId.value = hostNode.id
    }
  } catch {
    daemonConnected.value = false
    daemonError.value = 'Daemon offline — run: cargo run -p nex-cli -- start'
  }
}

async function fetchStorage() {
  try {
    const res = await fetch(`${API_BASE}/api/storage`)
    if (!res.ok) return
    storageInfo.value = await res.json()
  } catch {
    // Daemon offline handled by fetchStatus
  }
}

async function fetchSecurity() {
  try {
    const res = await fetch(`${API_BASE}/api/security`)
    if (!res.ok) return
    securityInfo.value = await res.json()
  } catch {
    // Daemon offline handled by fetchStatus
  }
}

async function toggleStorageAutoSync(autoSync: boolean) {
  try {
    const res = await fetch(`${API_BASE}/api/storage`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ auto_sync: autoSync }),
    })
    if (res.ok) await fetchStorage()
  } catch {
    // Ignore
  }
}

async function storeEncryptedChunk() {
  const text = chunkInput.value.trim()
  if (!text) return
  try {
    const res = await fetch(`${API_BASE}/api/storage`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ data: text }),
    })
    if (res.ok) {
      const data = await res.json()
      lastStoredHash.value = data.stored_hash ?? null
      chunkInput.value = ''
      await fetchStorage()
    }
  } catch {
    // Ignore
  }
}

async function issueCapabilityToken() {
  try {
    const res = await fetch(`${API_BASE}/api/security/token`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        subject: tokenSubject.value.trim() || 'worker-node',
        role: tokenRole.value,
        scope: tokenScope.value.trim() || 'cluster:compute',
        ttl_secs: 300,
      }),
    })
    if (res.ok) await fetchSecurity()
  } catch {
    // Ignore
  }
}

function toggleTheme() {
  isDark.value = !isDark.value
  document.documentElement.classList.toggle('dark', isDark.value)
}

async function generatePin() {
  try {
    const res = await fetch(`${API_BASE}/api/pin`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ ttl_secs: 300 }),
    })
    if (!res.ok) return
    const data = await res.json()
    sharePin.value = data.code
    pinExpiresAtUnix.value = data.expires_at_unix
  } catch {
    daemonError.value = 'Failed to create pin — daemon offline'
  }
}

async function copyText(key: string, text: string) {
  try {
    await navigator.clipboard.writeText(text)
    copiedKey.value = key
    setTimeout(() => {
      if (copiedKey.value === key) copiedKey.value = null
    }, 1500)
  } catch {
    copiedKey.value = null
  }
}

async function connectNode() {
  formError.value = null
  const name = newNodeName.value.trim()
  const peer = joinPeer.value.trim() || discoveryAddr.value

  if (!name) {
    formError.value = 'Device name required'
    return
  }
  if (joinPin.value.trim() && !/^\d{6}$/.test(joinPin.value.trim())) {
    formError.value = 'Invalid 6-digit pin'
    return
  }

  isConnecting.value = true
  try {
    const res = await fetch(`${API_BASE}/api/nodes`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        name,
        device_type: newDeviceType.value,
        cloud_provider: newDeviceType.value === 'cloud' ? newCloudProvider.value : null,
        address: peer,
        pin: joinPin.value.trim() || null,
      }),
    })
    const data = await res.json()
    if (!res.ok) {
      formError.value = data.error || 'Failed to connect node'
      return
    }
    newNodeName.value = ''
    joinPin.value = ''
    await fetchStatus()
    selectedNodeId.value = data.node_id
    activeNav.value = 'mesh'
  } catch {
    formError.value = 'Daemon offline'
  } finally {
    isConnecting.value = false
  }
}

async function saveNodeEdit(payload: DeviceEditPayload) {
  isSavingEdit.value = true
  try {
    const res = await fetch(`${API_BASE}/api/nodes/${encodeURIComponent(payload.id)}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        display_name: payload.display_name,
        device_type: payload.device_type,
        cloud_provider: payload.cloud_provider,
        auto_control: payload.auto_control,
        cpu_quota_pct: payload.cpu_quota_pct,
        ram_quota_mb: payload.ram_quota_mb,
        role: payload.role,
        mode: payload.mode,
      }),
    })
    if (res.ok) {
      editDialogOpen.value = false
      await fetchStatus()
    }
  } finally {
    isSavingEdit.value = false
  }
}

function focusConnect() {
  activeNav.value = 'mesh'
  const input =
    deviceInputRef.value?.querySelector('input') ??
    (deviceInputRef.value as HTMLInputElement | null)
  input?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  input?.focus()
}

async function removeNode(id: string) {
  try {
    const res = await fetch(`${API_BASE}/api/nodes/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    })
    if (res.ok) await fetchStatus()
  } catch {
    // Ignore
  }
}

function deviceImage(type: MeshNode['deviceType']) {
  if (type === 'laptop') return deviceLaptopImg
  if (type === 'cloud') return deviceCloudImg
  return devicePcImg
}

let pollTimer: ReturnType<typeof setInterval> | null = null
let clockTimer: ReturnType<typeof setInterval> | null = null

onMounted(() => {
  document.documentElement.classList.toggle('dark', isDark.value)
  fetchStatus()
  fetchStorage()
  fetchSecurity()
  pollTimer = setInterval(() => {
    fetchStatus()
    if (activeNav.value === 'storage') fetchStorage()
    if (activeNav.value === 'security') fetchSecurity()
  }, 2500)
  clockTimer = setInterval(() => {
    nowUnixSec.value = Math.floor(Date.now() / 1000)
  }, 1000)
})

onUnmounted(() => {
  if (pollTimer) clearInterval(pollTimer)
  if (clockTimer) clearInterval(clockTimer)
})
</script>

<template>
  <div class="flex min-h-screen flex-col bg-background text-foreground lg:h-screen lg:overflow-hidden">
    <!-- Main 3-Side Workspace (Left + Center + Right) -->
    <div class="flex flex-1 flex-col gap-4 p-4 lg:flex-row lg:overflow-hidden">
      <!-- LEFT SIDE: Navigation & Connected Devices -->
      <aside class="flex w-full shrink-0 flex-col gap-2.5 lg:w-64 lg:overflow-y-auto">
        <Card class="gap-2 py-3">
          <CardHeader class="flex flex-row items-center justify-between px-4">
            <div class="flex items-center gap-2.5">
              <div class="flex size-7 items-center justify-center rounded-lg bg-primary text-primary-foreground">
                <Network class="size-4" />
              </div>
              <CardTitle class="text-sm">Nex</CardTitle>
              <Badge :variant="daemonConnected ? 'success' : 'secondary'" class="px-1.5 py-0 text-[10px]">
                {{ daemonConnected ? 'Live' : 'Offline' }}
              </Badge>
            </div>
            <Button variant="ghost" size="icon" class="size-7" @click="toggleTheme" aria-label="Toggle theme">
              <Sun v-if="isDark" class="size-4" />
              <Moon v-else class="size-4" />
            </Button>
          </CardHeader>
          <CardContent class="grid grid-cols-2 gap-1 px-3 sm:grid-cols-4 lg:flex lg:flex-col">
            <Button
              :variant="activeNav === 'mesh' ? 'default' : 'ghost'"
              size="sm"
              class="justify-start"
              @click="activeNav = 'mesh'"
            >
              <Activity class="size-4" />
              Device
            </Button>
            <Button
              :variant="activeNav === 'storage' ? 'default' : 'ghost'"
              size="sm"
              class="justify-start"
              @click="activeNav = 'storage'; fetchStorage()"
            >
              <HardDrive class="size-4" />
              Storage
            </Button>
            <Button
              :variant="activeNav === 'cli' ? 'default' : 'ghost'"
              size="sm"
              class="justify-start"
              @click="activeNav = 'cli'"
            >
              <Terminal class="size-4" />
              CLI
            </Button>
            <Button
              :variant="activeNav === 'security' ? 'default' : 'ghost'"
              size="sm"
              class="justify-start"
              @click="activeNav = 'security'; fetchSecurity()"
            >
              <ShieldCheck class="size-4" />
              Security
            </Button>
          </CardContent>
        </Card>

        <Card class="gap-2 py-3 lg:flex-1">
          <CardHeader class="flex flex-row items-center justify-between px-4">
            <CardTitle class="text-sm">Devices</CardTitle>
            <Badge variant="outline">{{ nodes.length }}</Badge>
          </CardHeader>
          <CardContent class="flex flex-row gap-1 overflow-x-auto px-3 lg:flex-col lg:overflow-x-visible">
            <div
              v-if="nodes.length === 0"
              class="rounded-xl bg-background/50 px-3 py-4 text-center text-xs text-muted-foreground"
            >
              {{ daemonError || 'Waiting for daemon...' }}
            </div>
            <Button
              v-for="node in nodes"
              :key="node.id"
              :variant="selectedNodeId === node.id ? 'secondary' : 'ghost'"
              size="sm"
              class="h-7 justify-between px-2"
              @click="selectedNodeId = node.id; activeNav = 'mesh'"
            >
              <span class="flex items-center gap-2 truncate">
                <img
                  :src="deviceImage(node.deviceType)"
                  :alt="node.name"
                  :class="['size-5 shrink-0 object-contain', node.deviceType === 'laptop' ? 'scale-110' : '']"
                />
                <span class="truncate">{{ node.name }}</span>
              </span>
              <Badge
                :variant="node.status === 'online' ? 'success' : 'secondary'"
                class="px-1.5 py-0 text-[10px]"
              >
                {{ node.status === 'online' ? 'Active' : 'Deactive' }}
              </Badge>
            </Button>
          </CardContent>
        </Card>
      </aside>

      <!-- CENTER: Visual Mesh Topology Canvas / Active View -->
      <main class="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto">
        <div
          v-if="!daemonConnected && daemonError"
          class="flex items-center justify-between rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
        >
          <span>{{ daemonError }}</span>
          <Button variant="outline" size="sm" class="h-6 text-[11px]" @click="fetchStatus">
            Retry
          </Button>
        </div>

        <TopologyCanvas
          v-if="activeNav === 'mesh'"
          :nodes="nodes"
          :selected-id="selectedNodeId"
          @select="selectedNodeId = $event"
          @connect="focusConnect"
        />

        <!-- STORAGE VIEW (Live Local CAS + Auto/Manual Control) -->
        <div v-else-if="activeNav === 'storage'" class="flex flex-col gap-4">
          <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <Card
              v-for="item in storageInfo?.backends ?? [
                { name: 'Local CAS', cipher: 'AES-256-GCM', status: 'Offline' },
                { name: 'S3 Store', cipher: 'XChaCha20', status: 'Standby' },
                { name: 'Hugging Face', cipher: 'Client AEAD', status: 'Standby' },
              ]"
              :key="item.name"
            >
              <CardHeader class="flex flex-row items-center justify-between">
                <div class="flex items-center gap-2">
                  <Database v-if="item.name === 'Local CAS'" class="size-4 text-primary" />
                  <HardDrive v-else-if="item.name === 'S3 Store'" class="size-4 text-primary" />
                  <Lock v-else class="size-4 text-primary" />
                  <CardTitle class="text-sm">{{ item.name }}</CardTitle>
                </div>
                <Badge :variant="item.status === 'Active' ? 'success' : 'outline'">
                  {{ item.status }}
                </Badge>
              </CardHeader>
              <CardContent class="text-xs text-muted-foreground">
                Cipher: <span class="font-mono text-foreground">{{ item.cipher }}</span>
              </CardContent>
            </Card>
          </div>

          <Card>
            <CardHeader class="flex flex-row items-center justify-between">
              <CardTitle class="text-sm">Storage Control (Manual & Automatic)</CardTitle>
              <div class="flex gap-1">
                <Button
                  :variant="storageInfo?.auto_sync ? 'default' : 'outline'"
                  size="sm"
                  class="h-7 text-xs"
                  @click="toggleStorageAutoSync(true)"
                >
                  Automatic
                </Button>
                <Button
                  :variant="!storageInfo?.auto_sync ? 'default' : 'outline'"
                  size="sm"
                  class="h-7 text-xs"
                  @click="toggleStorageAutoSync(false)"
                >
                  Manual
                </Button>
              </div>
            </CardHeader>
            <CardContent class="flex flex-col gap-3 text-xs">
              <div class="flex flex-wrap gap-4 text-muted-foreground">
                <span>Chunks: <strong class="font-mono text-foreground">{{ storageInfo?.chunk_count ?? 0 }}</strong></span>
                <span>Total Size: <strong class="font-mono text-foreground">{{ storageInfo?.total_bytes ?? 0 }} B</strong></span>
                <span class="truncate">Path: <code class="font-mono text-foreground">{{ storageInfo?.store_path ?? '-' }}</code></span>
              </div>
              <div class="flex gap-2">
                <Input v-model="chunkInput" placeholder="Enter data to encrypt & verify in Local CAS..." class="h-8 text-xs" />
                <Button size="sm" class="h-8 shrink-0" @click="storeEncryptedChunk">
                  Store Chunk
                </Button>
              </div>
              <div v-if="lastStoredHash" class="rounded-md bg-background/70 px-3 py-1.5 font-mono text-[11px]">
                BLAKE3 Verified: {{ lastStoredHash }}
              </div>
            </CardContent>
          </Card>
        </div>

        <!-- CLI VIEW -->
        <div v-else-if="activeNav === 'cli'" class="grid gap-3 sm:grid-cols-2">
          <Card v-for="item in cliCommands" :key="item.label">
            <CardHeader class="pb-1">
              <div class="flex items-center gap-2">
                <Terminal class="size-4 text-primary" />
                <CardTitle class="text-sm">{{ item.label }}</CardTitle>
              </div>
            </CardHeader>
            <CardContent class="flex items-center justify-between gap-2">
              <code class="truncate rounded-lg bg-background/70 px-3 py-2 font-mono text-xs">
                {{ item.cmd }}
              </code>
              <Button variant="outline" size="icon" @click="copyText(item.label, item.cmd)">
                <Check v-if="copiedKey === item.label" class="size-4" />
                <Copy v-else class="size-4" />
              </Button>
            </CardContent>
          </Card>
        </div>

        <!-- SECURITY VIEW (Live Identity + Capability Tokens) -->
        <div v-else class="flex flex-col gap-4">
          <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <Card
              v-for="sec in [
                { title: securityInfo?.identity ?? 'Ed25519', tag: securityInfo?.node_id ?? 'Identity' },
                { title: securityInfo?.transport ?? 'X25519 mTLS', tag: 'Transport' },
                { title: securityInfo?.integrity ?? 'BLAKE3', tag: 'Integrity' },
              ]"
              :key="sec.title"
            >
              <CardHeader class="flex flex-row items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <ShieldCheck class="size-4 text-primary" />
                  <CardTitle class="text-sm">{{ sec.title }}</CardTitle>
                </div>
                <Badge variant="secondary" class="max-w-[130px] truncate font-mono text-[10px]">
                  {{ sec.tag }}
                </Badge>
              </CardHeader>
            </Card>
          </div>

          <Card>
            <CardHeader>
              <CardTitle class="text-sm">Issue Scoped RBAC Capability Token</CardTitle>
            </CardHeader>
            <CardContent class="flex flex-col gap-3 text-xs">
              <div class="grid gap-2 sm:grid-cols-3">
                <Input v-model="tokenSubject" placeholder="Subject node" class="h-8 text-xs" />
                <Input v-model="tokenScope" placeholder="Scope (e.g. cluster:compute)" class="h-8 text-xs" />
                <div class="flex gap-1">
                  <Button
                    v-for="r in (['Worker', 'Operator', 'Admin'] as const)"
                    :key="r"
                    :variant="tokenRole === r ? 'default' : 'outline'"
                    size="sm"
                    class="h-8 flex-1 text-[11px]"
                    @click="tokenRole = r"
                  >
                    {{ r }}
                  </Button>
                </div>
              </div>
              <div class="flex justify-end">
                <Button size="sm" class="h-8" @click="issueCapabilityToken">
                  Issue & Verify Token
                </Button>
              </div>
              <div
                v-for="tok in securityInfo?.issued_tokens ?? []"
                :key="tok.mac_hex"
                class="flex items-center justify-between rounded-md border bg-background/60 px-3 py-2 font-mono text-[11px]"
              >
                <span class="truncate">{{ tok.subject }} · {{ tok.role }} · {{ tok.scope }}</span>
                <Badge :variant="tok.verified ? 'success' : 'secondary'">
                  {{ tok.verified ? 'Verified' : 'Invalid' }}
                </Badge>
              </div>
            </CardContent>
          </Card>
        </div>
      </main>

      <!-- RIGHT SIDE: Inspector, Connect Node & Share Pin -->
      <aside class="grid w-full shrink-0 gap-2.5 sm:grid-cols-2 lg:flex lg:w-72 lg:flex-col lg:overflow-y-auto">
        <!-- Selected Node Inspector -->
        <Card v-if="selectedNode" class="gap-2 py-3">
          <CardHeader class="flex flex-row items-center justify-between px-4">
            <div class="flex items-center gap-2 truncate">
              <img
                :src="deviceImage(selectedNode.deviceType)"
                :alt="selectedNode.name"
                :class="['size-5 shrink-0 object-contain', selectedNode.deviceType === 'laptop' ? 'scale-110' : '']"
              />
              <CardTitle class="truncate text-sm">{{ selectedNode.name }}</CardTitle>
            </div>
            <div class="flex items-center gap-1">
              <Badge variant="secondary">{{ selectedNode.role }}</Badge>
              <Button variant="outline" size="sm" class="h-7 px-2 text-xs" @click="editDialogOpen = true">
                Edit
              </Button>
            </div>
          </CardHeader>
          <CardContent class="flex flex-col gap-2 px-4 text-xs">
            <div class="flex items-center justify-between text-muted-foreground">
              <span>Address</span>
              <span class="font-mono text-foreground">{{ selectedNode.address }}</span>
            </div>
            <div v-if="selectedNode.cloudProvider" class="flex items-center justify-between text-muted-foreground">
              <span>Cloud</span>
              <Badge variant="outline" class="text-[10px]">{{ selectedNode.cloudProvider }}</Badge>
            </div>
            <div class="flex items-center justify-between text-muted-foreground">
              <span>Control</span>
              <span class="font-mono text-foreground">
                {{ selectedNode.autoControl ? 'Auto' : `Manual (${selectedNode.cpuQuotaPct ?? 100}%)` }} · {{ selectedNode.mode ?? 'Balanced' }}
              </span>
            </div>
            <div v-if="selectedNode.cpuPct !== null" class="grid grid-cols-2 gap-x-3 gap-y-1.5">
              <div class="flex flex-col gap-1">
                <div class="flex justify-between">
                  <span class="flex items-center gap-1 text-muted-foreground"><Cpu class="size-3" /> CPU</span>
                  <span class="font-mono">{{ selectedNode.cpuPct }}%</span>
                </div>
                <Progress :value="selectedNode.cpuPct" :max="100" />
              </div>
              <div v-if="selectedNode.gpuPct !== null" class="flex flex-col gap-1">
                <div class="flex justify-between">
                  <span class="flex items-center gap-1 text-muted-foreground"><Database class="size-3" /> GPU</span>
                  <span class="font-mono">{{ selectedNode.gpuPct }}%</span>
                </div>
                <Progress :value="selectedNode.gpuPct" :max="100" />
              </div>
            </div>
            <div v-if="selectedNode.ramUsedGb !== null && selectedNode.ramTotalGb !== null" class="flex flex-col gap-1">
              <div class="flex justify-between">
                <span class="flex items-center gap-1 text-muted-foreground"><Activity class="size-3" /> RAM</span>
                <span class="font-mono">{{ selectedNode.ramUsedGb }} / {{ selectedNode.ramTotalGb }} GB</span>
              </div>
              <Progress :value="selectedNode.ramUsedGb" :max="selectedNode.ramTotalGb" />
            </div>
            <div v-if="selectedNode.tempC !== null" class="flex items-center justify-between">
              <span class="flex items-center gap-1 text-muted-foreground"><Thermometer class="size-3" /> Thermal</span>
              <span class="font-mono">{{ selectedNode.tempC }}°C</span>
            </div>
            <Button
              v-if="selectedNode.role !== 'Host'"
              variant="outline"
              size="sm"
              class="h-7"
              @click="removeNode(selectedNode.id)"
            >
              <Trash2 class="size-3.5" />
              Disconnect
            </Button>
          </CardContent>
        </Card>

        <!-- Connect / Add Node -->
        <Card class="gap-2 py-3">
          <CardHeader class="flex flex-row items-center gap-2 px-4">
            <Plus class="size-4 text-primary" />
            <CardTitle class="text-sm">Connect</CardTitle>
          </CardHeader>
          <CardContent class="flex flex-col gap-1.5 px-4">
            <div class="grid grid-cols-3 gap-1.5">
              <Button
                :variant="newDeviceType === 'laptop' ? 'default' : 'outline'"
                size="sm"
                class="h-7 px-2 text-xs"
                @click="newDeviceType = 'laptop'"
              >
                <img :src="deviceLaptopImg" alt="Laptop" class="size-4 scale-110 object-contain" />
                Laptop
              </Button>
              <Button
                :variant="newDeviceType === 'pc' ? 'default' : 'outline'"
                size="sm"
                class="h-7 px-2 text-xs"
                @click="newDeviceType = 'pc'"
              >
                <img :src="devicePcImg" alt="PC" class="size-4 object-contain" />
                PC
              </Button>
              <Button
                :variant="newDeviceType === 'cloud' ? 'default' : 'outline'"
                size="sm"
                class="h-7 px-2 text-xs"
                @click="newDeviceType = 'cloud'"
              >
                <Cloud class="size-3.5" />
                Cloud
              </Button>
            </div>
            <div v-if="newDeviceType === 'cloud'" class="grid grid-cols-2 gap-1">
              <Button
                v-for="cp in ['Google Colab', 'Kaggle', 'RunPod', 'Cloud VM']"
                :key="cp"
                :variant="newCloudProvider === cp ? 'secondary' : 'outline'"
                size="sm"
                class="h-6 text-[10px]"
                @click="newCloudProvider = cp"
              >
                {{ cp }}
              </Button>
            </div>
            <div ref="deviceInputRef">
              <Input v-model="newNodeName" placeholder="Device name" class="h-7 text-xs" />
            </div>
            <div class="grid grid-cols-[1.6fr_1fr] gap-1.5">
              <Input v-model="joinPeer" :placeholder="discoveryAddr" class="h-7 font-mono text-xs" />
              <Input v-model="joinPin" placeholder="Pin" maxlength="6" class="h-7 font-mono text-xs" />
            </div>
            <span v-if="formError" class="text-xs text-destructive">{{ formError }}</span>
            <Button size="sm" class="h-7" :disabled="isConnecting" @click="connectNode">
              <Plus class="size-4" />
              {{ isConnecting ? 'Connecting...' : 'Connect Node' }}
            </Button>
          </CardContent>
        </Card>

        <!-- Share Pin -->
        <Card class="gap-2 py-3">
          <CardHeader class="flex flex-row items-center justify-between px-4">
            <div class="flex items-center gap-2">
              <KeyRound class="size-4 text-primary" />
              <CardTitle class="text-sm">Share Pin</CardTitle>
            </div>
            <Badge v-if="sharePin" variant="outline" class="font-mono">{{ pinTtlSec }}s</Badge>
          </CardHeader>
          <CardContent class="flex flex-col gap-1.5 px-4">
            <div
              v-if="sharePin"
              class="flex items-center justify-between rounded-lg bg-background/70 px-3 py-1.5"
            >
              <span class="font-mono text-lg font-bold tracking-[0.2em]">{{ sharePin }}</span>
              <Button variant="ghost" size="icon" class="size-7" @click="copyText('pin', sharePin)">
                <Check v-if="copiedKey === 'pin'" class="size-3.5" />
                <Copy v-else class="size-3.5" />
              </Button>
            </div>
            <Button variant="secondary" size="sm" class="h-7" @click="generatePin">
              <RefreshCw class="size-3.5" />
              {{ sharePin ? 'Regenerate' : 'Create Pin' }}
            </Button>
          </CardContent>
        </Card>
      </aside>
    </div>

    <DeviceEditDialog
      :open="editDialogOpen"
      :node="selectedNode"
      :saving="isSavingEdit"
      @update:open="editDialogOpen = $event"
      @save="saveNodeEdit"
    />
  </div>
</template>
