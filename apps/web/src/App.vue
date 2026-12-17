<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  Activity,
  Check,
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
import deviceLaptopImg from '@/assets/device-laptop.png'
import devicePcImg from '@/assets/device-pc.png'
import TopologyCanvas, { type MeshNode } from '@/components/TopologyCanvas.vue'
import Badge from '@/components/ui/Badge.vue'
import Button from '@/components/ui/Button.vue'
import Card from '@/components/ui/Card.vue'
import CardContent from '@/components/ui/CardContent.vue'
import CardHeader from '@/components/ui/CardHeader.vue'
import CardTitle from '@/components/ui/CardTitle.vue'
import Input from '@/components/ui/Input.vue'
import Progress from '@/components/ui/Progress.vue'
import Slider from '@/components/ui/Slider.vue'

type NavSection = 'mesh' | 'storage' | 'cli' | 'security'

const isDark = ref(true)
const activeNav = ref<NavSection>('mesh')

function randInt(min: number, max: number) {
  return Math.floor(Math.random() * (max - min + 1)) + min
}

function createSandboxMesh(): MeshNode[] {
  const specs: Array<{ id: string; name: string; type: 'laptop' | 'pc'; role: 'Host' | 'Peer'; ip: string; ramTotal: number }> = [
    { id: 'local-host', name: 'MacBook Pro M4', type: 'laptop', role: 'Host', ip: '127.0.0.1:47822', ramTotal: 64 },
    { id: 'sb-1', name: 'Studio PC', type: 'pc', role: 'Peer', ip: '192.168.1.12:47822', ramTotal: 64 },
    { id: 'sb-2', name: 'Workstation', type: 'pc', role: 'Peer', ip: '192.168.1.18:47822', ramTotal: 128 },
    { id: 'sb-3', name: 'ThinkPad X1', type: 'laptop', role: 'Peer', ip: '192.168.1.24:47822', ramTotal: 32 },
    { id: 'sb-4', name: 'Render Rig', type: 'pc', role: 'Peer', ip: '192.168.1.31:47822', ramTotal: 128 },
    { id: 'sb-5', name: 'Compute PC', type: 'pc', role: 'Peer', ip: '192.168.1.42:47822', ramTotal: 64 },
    { id: 'sb-6', name: 'MacBook Air', type: 'laptop', role: 'Peer', ip: '192.168.1.55:47822', ramTotal: 24 },
  ]
  const allIds = specs.map((s) => s.id)
  return specs.map((s) => ({
    id: s.id,
    name: s.name,
    deviceType: s.type,
    role: s.role,
    address: s.ip,
    status: 'online',
    cpuPct: randInt(15, 88),
    ramUsedGb: randInt(6, Math.max(8, Math.floor(s.ramTotal * 0.8))),
    ramTotalGb: s.ramTotal,
    gpuPct: randInt(10, 92),
    tempC: randInt(42, 78),
    connectedTo: allIds.filter((id) => id !== s.id),
  }))
}

const nodes = ref<MeshNode[]>(createSandboxMesh())
const selectedNodeId = ref<string | null>('local-host')
const deviceInputRef = ref<HTMLElement | null>(null)

// Share Pin state (generated on demand)
const sharePin = ref<string | null>(null)
const pinTtlSec = ref(0)
const copiedKey = ref<string | null>(null)

// Connect / Join form state
const newNodeName = ref('')
const newDeviceType = ref<'laptop' | 'pc'>('laptop')
const joinPeer = ref('')
const joinPin = ref('')
const formError = ref<string | null>(null)

const selectedNode = computed(
  () => nodes.value.find((n) => n.id === selectedNodeId.value) ?? null,
)
const isEditingNode = ref(false)

const cliCommands = computed(() => [
  { label: 'Start Host', cmd: 'cargo run -p nex-cli -- start --discovery-port 47822' },
  { label: 'Create Pin', cmd: 'cargo run -p nex-cli -- pin create' },
  {
    label: 'Join Mesh',
    cmd: `cargo run -p nex-cli -- join --pin ${sharePin.value ?? '<PIN>'} --peer ${joinPeer.value || '127.0.0.1:47822'}`,
  },
  { label: 'Status', cmd: 'cargo run -p nex-cli -- status' },
  { label: 'Probe', cmd: 'cargo run -p nex-cli -- probe' },
])

function toggleTheme() {
  isDark.value = !isDark.value
  document.documentElement.classList.toggle('dark', isDark.value)
}

function generatePin() {
  sharePin.value = String(Math.floor(100000 + Math.random() * 900000))
  pinTtlSec.value = 300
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

function connectNode() {
  formError.value = null
  const name = newNodeName.value.trim()
  const peer = joinPeer.value.trim() || '127.0.0.1:47822'

  if (!name) {
    formError.value = 'Device name required'
    return
  }
  if (nodes.value.length > 0 && joinPin.value.trim() && !/^\d{6}$/.test(joinPin.value.trim())) {
    formError.value = 'Invalid 6-digit pin'
    return
  }

  const id = `node-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`
  const existingIds = nodes.value.map((n) => n.id)

  const ramTotal = newDeviceType.value === 'pc' ? 64 : 32
  const created: MeshNode = {
    id,
    name,
    deviceType: newDeviceType.value,
    role: 'Peer',
    address: peer,
    status: 'online',
    cpuPct: randInt(15, 75),
    ramUsedGb: randInt(4, Math.floor(ramTotal * 0.7)),
    ramTotalGb: ramTotal,
    gpuPct: randInt(10, 80),
    tempC: randInt(42, 72),
    connectedTo: [...existingIds],
  }

  for (const existing of nodes.value) {
    existing.connectedTo.push(id)
  }

  nodes.value.push(created)
  selectedNodeId.value = id
  newNodeName.value = ''
  joinPin.value = ''
  activeNav.value = 'mesh'
}

function focusConnect() {
  activeNav.value = 'mesh'
  const input = deviceInputRef.value?.querySelector('input') ?? (deviceInputRef.value as HTMLInputElement | null)
  input?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  input?.focus()
}

function removeNode(id: string) {
  nodes.value = nodes.value
    .filter((n) => n.id !== id)
    .map((n) => ({
      ...n,
      connectedTo: n.connectedTo.filter((t) => t !== id),
    }))
  if (selectedNodeId.value === id) {
    selectedNodeId.value = nodes.value[0]?.id ?? null
  }
}

function deviceImage(type: MeshNode['deviceType']) {
  if (type === 'laptop') return deviceLaptopImg
  return devicePcImg
}

let timer: ReturnType<typeof setInterval> | null = null
let telemetryTimer: ReturnType<typeof setInterval> | null = null
onMounted(() => {
  document.documentElement.classList.toggle('dark', isDark.value)
  timer = setInterval(() => {
    if (pinTtlSec.value > 0) pinTtlSec.value -= 1
    if (pinTtlSec.value === 0 && sharePin.value !== null) sharePin.value = null
  }, 1000)
  telemetryTimer = setInterval(() => {
    for (const node of nodes.value) {
      if (node.isCustom) continue
      if (node.cpuPct !== null) {
        node.cpuPct = Math.min(98, Math.max(8, node.cpuPct + randInt(-3, 3)))
      }
      if (node.gpuPct !== null) {
        node.gpuPct = Math.min(98, Math.max(5, node.gpuPct + randInt(-4, 4)))
      }
      if (node.tempC !== null) {
        node.tempC = Math.min(85, Math.max(38, node.tempC + randInt(-1, 1)))
      }
    }
  }, 2000)
})
onUnmounted(() => {
  if (timer) clearInterval(timer)
  if (telemetryTimer) clearInterval(telemetryTimer)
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
              @click="activeNav = 'storage'"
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
              @click="activeNav = 'security'"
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
              No devices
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
      <main class="flex min-w-0 flex-1 flex-col overflow-y-auto">
        <TopologyCanvas
          v-if="activeNav === 'mesh'"
          :nodes="nodes"
          :selected-id="selectedNodeId"
          @select="selectedNodeId = $event"
          @connect="focusConnect"
        />

        <div v-else-if="activeNav === 'storage'" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <Card v-for="item in [
            { name: 'Local CAS', cipher: 'AES-256-GCM', icon: Database },
            { name: 'S3 Store', cipher: 'XChaCha20', icon: HardDrive },
            { name: 'Hugging Face', cipher: 'Client AEAD', icon: Lock },
          ]" :key="item.name">
            <CardHeader class="flex flex-row items-center justify-between">
              <div class="flex items-center gap-2">
                <component :is="item.icon" class="size-4 text-primary" />
                <CardTitle class="text-sm">{{ item.name }}</CardTitle>
              </div>
              <Badge variant="outline">{{ item.cipher }}</Badge>
            </CardHeader>
          </Card>
        </div>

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

        <div v-else class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <Card v-for="sec in [
            { title: 'Ed25519', tag: 'Identity' },
            { title: 'X25519 mTLS', tag: 'Transport' },
            { title: 'BLAKE3', tag: 'Integrity' },
          ]" :key="sec.title">
            <CardHeader class="flex flex-row items-center justify-between">
              <div class="flex items-center gap-2">
                <ShieldCheck class="size-4 text-primary" />
                <CardTitle class="text-sm">{{ sec.title }}</CardTitle>
              </div>
              <Badge variant="secondary">{{ sec.tag }}</Badge>
            </CardHeader>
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
              <Button
                variant="outline"
                @click="isEditingNode = !isEditingNode"
              >
                {{ isEditingNode ? 'Done' : 'Edit' }}
              </Button>
            </div>
          </CardHeader>
          <CardContent class="flex flex-col gap-2 px-4 text-xs">
            <template v-if="isEditingNode">
              <div class="grid grid-cols-2 gap-1.5">
                <Button
                  :variant="selectedNode.deviceType === 'laptop' ? 'default' : 'outline'"
                  size="sm"
                  class="h-7"
                  @click="selectedNode.deviceType = 'laptop'"
                >
                  Laptop
                </Button>
                <Button
                  :variant="selectedNode.deviceType === 'pc' ? 'default' : 'outline'"
                  size="sm"
                  class="h-7"
                  @click="selectedNode.deviceType = 'pc'"
                >
                  PC
                </Button>
              </div>
              <Input v-model="selectedNode.name" placeholder="Device name" class="h-7 text-xs" />
              <Input v-model="selectedNode.address" placeholder="Address" class="h-7 font-mono text-xs" />
              <div class="flex flex-col gap-2">
                <div class="flex flex-col gap-1">
                  <div class="flex justify-between text-[11px]">
                    <span class="text-muted-foreground">CPU</span>
                    <span class="font-mono">{{ selectedNode.cpuPct ?? 0 }}%</span>
                  </div>
                  <Slider
                    :model-value="selectedNode.cpuPct ?? 0"
                    :min="0"
                    :max="100"
                    @update:model-value="selectedNode.cpuPct = $event; selectedNode.isCustom = true"
                  />
                </div>
                <div class="flex flex-col gap-1">
                  <div class="flex justify-between text-[11px]">
                    <span class="text-muted-foreground">GPU</span>
                    <span class="font-mono">{{ selectedNode.gpuPct ?? 0 }}%</span>
                  </div>
                  <Slider
                    :model-value="selectedNode.gpuPct ?? 0"
                    :min="0"
                    :max="100"
                    @update:model-value="selectedNode.gpuPct = $event; selectedNode.isCustom = true"
                  />
                </div>
                <div class="flex flex-col gap-1">
                  <div class="flex justify-between text-[11px]">
                    <span class="text-muted-foreground">RAM Used</span>
                    <span class="font-mono">{{ selectedNode.ramUsedGb ?? 0 }} / {{ selectedNode.ramTotalGb ?? 64 }} GB</span>
                  </div>
                  <Slider
                    :model-value="selectedNode.ramUsedGb ?? 0"
                    :min="0"
                    :max="selectedNode.ramTotalGb ?? 64"
                    @update:model-value="selectedNode.ramUsedGb = $event; selectedNode.isCustom = true"
                  />
                </div>
                <div class="flex flex-col gap-1">
                  <div class="flex justify-between text-[11px]">
                    <span class="text-muted-foreground">RAM Total</span>
                    <span class="font-mono">{{ selectedNode.ramTotalGb ?? 64 }} GB</span>
                  </div>
                  <Slider
                    :model-value="selectedNode.ramTotalGb ?? 64"
                    :min="8"
                    :max="256"
                    :step="8"
                    @update:model-value="selectedNode.ramTotalGb = $event; if ((selectedNode.ramUsedGb ?? 0) > $event) selectedNode.ramUsedGb = $event; selectedNode.isCustom = true"
                  />
                </div>
              </div>
            </template>
            <div class="flex items-center justify-between text-muted-foreground">
              <span>Address</span>
              <span class="font-mono text-foreground">{{ selectedNode.address }}</span>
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
            <div class="grid grid-cols-2 gap-2">
              <Button
                :variant="newDeviceType === 'laptop' ? 'default' : 'outline'"
                size="sm"
                class="h-7"
                @click="newDeviceType = 'laptop'"
              >
                <img :src="deviceLaptopImg" alt="Laptop" class="size-4 scale-110 object-contain" />
                Laptop
              </Button>
              <Button
                :variant="newDeviceType === 'pc' ? 'default' : 'outline'"
                size="sm"
                class="h-7"
                @click="newDeviceType = 'pc'"
              >
                <img :src="devicePcImg" alt="PC" class="size-4 object-contain" />
                PC
              </Button>
            </div>
            <div ref="deviceInputRef">
              <Input v-model="newNodeName" placeholder="Device name" class="h-7 text-xs" />
            </div>
            <div class="grid grid-cols-[1.6fr_1fr] gap-1.5">
              <Input v-model="joinPeer" placeholder="127.0.0.1:47822" class="h-7 font-mono text-xs" />
              <Input v-model="joinPin" placeholder="Pin" maxlength="6" class="h-7 font-mono text-xs" />
            </div>
            <span v-if="formError" class="text-xs text-destructive">{{ formError }}</span>
            <Button size="sm" class="h-7" @click="connectNode">
              <Plus class="size-4" />
              Connect Node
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
  </div>
</template>
