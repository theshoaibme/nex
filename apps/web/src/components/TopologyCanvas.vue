<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useResizeObserver } from '@vueuse/core'
import { Plus } from '@lucide/vue'
import deviceCloudImg from '@/assets/device-cloud.svg'
import deviceLaptopImg from '@/assets/device-laptop.png'
import devicePcImg from '@/assets/device-pc.png'
import Badge from '@/components/ui/Badge.vue'
import Button from '@/components/ui/Button.vue'

export interface MeshNode {
  id: string
  name: string
  deviceType: 'laptop' | 'pc' | 'cloud'
  cloudProvider?: string | null
  autoControl?: boolean
  cpuQuotaPct?: number
  ramQuotaMb?: number | null
  nodeRole?: 'Admin' | 'Operator' | 'Worker' | 'StorageOnly'
  mode?: 'Eco' | 'Balanced' | 'Turbo' | 'RamFocus' | 'GpuFocus'
  role: 'Host' | 'Peer'
  address: string
  status: 'online' | 'offline'
  cpuPct: number | null
  ramUsedGb: number | null
  ramTotalGb: number | null
  gpuPct: number | null
  tempC: number | null
  connectedTo: string[]
}

const props = defineProps<{
  nodes: MeshNode[]
  selectedId: string | null
}>()

const emit = defineEmits<{
  select: [id: string]
  connect: []
}>()

const containerRef = ref<HTMLElement | null>(null)
const canvasW = ref(920)
const canvasH = ref(680)

function syncCanvasSize(width: number, height: number) {
  if (width > 0 && height > 0) {
    canvasW.value = Math.round(width)
    canvasH.value = Math.round(height)
  }
}

useResizeObserver(containerRef, (entries) => {
  const rect = entries[0]?.contentRect
  if (rect) syncCanvasSize(rect.width, rect.height)
})

onMounted(() => {
  if (containerRef.value) {
    const rect = containerRef.value.getBoundingClientRect()
    syncCanvasSize(rect.width, rect.height)
  }
})

const zoomedId = ref<string | null>(null)
const hoveredId = ref<string | null>(null)

interface PositionedNode {
  node: MeshNode
  x: number
  y: number
  scale: number
}

const baseScale = computed(() => {
  const minDim = Math.min(canvasW.value, canvasH.value)
  const countFactor = props.nodes.length > 7 ? Math.max(0.74, Math.sqrt(7 / props.nodes.length)) : 1
  return Math.min(0.62, Math.max(0.4, minDim * 0.00082)) * countFactor
})

function nodeScaleFor(id: string, base: number): number {
  if (!zoomedId.value) return base
  if (zoomedId.value === id) return Math.min(1, Math.max(0.76, base * 1.58))
  return base * 0.76
}

const positioned = computed<PositionedNode[]>(() => {
  const list = props.nodes
  if (list.length === 0) return []

  const w = canvasW.value
  const h = canvasH.value
  const s = baseScale.value

  const hostIdx = list.findIndex((n) => n.role === 'Host')
  const centerIdx = hostIdx >= 0 ? hostIdx : 0
  const centerNode = list[centerIdx]!

  // Reserve space for top toolbar pills and bottom node labels/badges
  const padTop = Math.max(54 + 62 * s, 88)
  const padBottom = 118 * s + 18
  const padX = 82 * s + 22

  const cx = w / 2
  const cy = (padTop + (h - padBottom)) / 2

  if (list.length === 1) {
    return [{ node: centerNode, x: cx, y: cy, scale: nodeScaleFor(centerNode.id, s) }]
  }

  const peers = list.filter((_, i) => i !== centerIdx)

  // 2-node case: clean horizontal 0-degree alignment centered on canvas
  if (peers.length === 1) {
    const peer = peers[0]!
    const halfSpan = Math.max(70, Math.min((w - padX * 2) * 0.34, 170))
    return [
      { node: centerNode, x: cx - halfSpan, y: cy, scale: nodeScaleFor(centerNode.id, s) },
      { node: peer, x: cx + halfSpan, y: cy, scale: nodeScaleFor(peer.id, s) },
    ]
  }

  // Compute exact peer angles (horizontal pair for 2 peers; regular N-gon starting at -90 deg for 3+ peers)
  const angles =
    peers.length === 2
      ? [Math.PI, 0]
      : peers.map((_, idx) => (idx / peers.length) * Math.PI * 2 - Math.PI / 2)

  let maxCos = 0.25
  let maxSinTop = 0.25
  let maxSinBot = 0.25
  for (const a of angles) {
    maxCos = Math.max(maxCos, Math.abs(Math.cos(a)))
    const sinA = Math.sin(a)
    if (sinA < 0) maxSinTop = Math.max(maxSinTop, -sinA)
    if (sinA > 0) maxSinBot = Math.max(maxSinBot, sinA)
  }

  const availHalfW = Math.max(70, cx - padX)
  const availTop = Math.max(70, cy - padTop)
  const availBot = Math.max(70, h - padBottom - cy)

  // Single uniform circular radius preserves exact geometric angles across all viewports
  const radius = Math.max(
    72,
    Math.min(availHalfW / maxCos, availTop / maxSinTop, availBot / maxSinBot),
  )

  const result: PositionedNode[] = [
    { node: centerNode, x: cx, y: cy, scale: nodeScaleFor(centerNode.id, s) },
  ]

  peers.forEach((peer, idx) => {
    const angle = angles[idx]!
    result.push({
      node: peer,
      x: cx + Math.cos(angle) * radius,
      y: cy + Math.sin(angle) * radius,
      scale: nodeScaleFor(peer.id, s),
    })
  })

  return result
})

// Smooth superellipse clearance around normalized (160x112 + bottom title/badge) node footprint
function clearanceRadius(ux: number, uy: number, scale: number): number {
  const rx = 78 * scale
  const ry = (uy < 0 ? 64 : 118) * scale
  const p = 2.6
  const denom = Math.pow(Math.abs(ux) / rx, p) + Math.pow(Math.abs(uy) / ry, p)
  return denom > 0 ? 1 / Math.pow(denom, 1 / p) : rx
}

interface RenderEdge {
  id: string
  x1: number
  y1: number
  x2: number
  y2: number
  active: boolean
  highlighted: boolean
  dimmed: boolean
}

const links = computed<RenderEdge[]>(() => {
  const items = positioned.value
  const posMap = new Map(items.map((p) => [p.node.id, p]))
  const rawEdges: Array<{ a: string; b: string; active: boolean }> = []
  const seenLogical = new Set<string>()

  for (const item of items) {
    for (const targetId of item.node.connectedTo) {
      const target = posMap.get(targetId)
      if (!target || targetId === item.node.id) continue
      const key = [item.node.id, targetId].sort().join('--')
      if (seenLogical.has(key)) continue
      seenLogical.add(key)
      rawEdges.push({
        a: item.node.id,
        b: targetId,
        active: item.node.status === 'online' && target.node.status === 'online',
      })
    }
  }

  // Split collinear pass-through edges at intermediate nodes so segments never double-stroke or cross over nodes
  const segmentMap = new Map<
    string,
    { u: string; v: string; owners: Array<{ a: string; b: string; active: boolean }> }
  >()

  for (const edge of rawEdges) {
    const pA = posMap.get(edge.a)!
    const pB = posMap.get(edge.b)!
    const dx = pB.x - pA.x
    const dy = pB.y - pA.y
    const lenSq = dx * dx + dy * dy
    const len = Math.sqrt(lenSq)
    if (len < 1) continue

    const intermediates: Array<{ id: string; t: number }> = []
    for (const candidate of items) {
      const cid = candidate.node.id
      if (cid === edge.a || cid === edge.b) continue
      const t = ((candidate.x - pA.x) * dx + (candidate.y - pA.y) * dy) / lenSq
      if (t <= 0.04 || t >= 0.96) continue
      const perp = Math.abs((candidate.x - pA.x) * dy - (candidate.y - pA.y) * dx) / len
      if (perp <= 3) {
        intermediates.push({ id: cid, t })
      }
    }

    intermediates.sort((m, n) => m.t - n.t)
    const chain = [edge.a, ...intermediates.map((m) => m.id), edge.b]

    for (let i = 0; i < chain.length - 1; i++) {
      const u = chain[i]!
      const v = chain[i + 1]!
      const segKey = [u, v].sort().join('--')
      let entry = segmentMap.get(segKey)
      if (!entry) {
        entry = { u, v, owners: [] }
        segmentMap.set(segKey, entry)
      }
      entry.owners.push(edge)
    }
  }

  const focusId = zoomedId.value ?? hoveredId.value
  const rendered: RenderEdge[] = []

  for (const [segKey, seg] of segmentMap.entries()) {
    const pU = posMap.get(seg.u)!
    const pV = posMap.get(seg.v)!
    const dx = pV.x - pU.x
    const dy = pV.y - pU.y
    const dist = Math.hypot(dx, dy)
    if (dist < 4) continue

    const ux = dx / dist
    const uy = dy / dist

    let dStart = clearanceRadius(ux, uy, pU.scale)
    let dEnd = clearanceRadius(-ux, -uy, pV.scale)
    if (dStart + dEnd > dist - 8) {
      const ratio = Math.max(0, (dist - 8) / (dStart + dEnd))
      dStart *= ratio
      dEnd *= ratio
    }

    const active = seg.owners.some((o) => o.active)
    const touchesFocus =
      focusId !== null && seg.owners.some((o) => o.a === focusId || o.b === focusId)

    rendered.push({
      id: segKey,
      x1: pU.x + ux * dStart,
      y1: pU.y + uy * dStart,
      x2: pV.x - ux * dEnd,
      y2: pV.y - uy * dEnd,
      active,
      highlighted: focusId !== null && touchesFocus,
      dimmed: focusId !== null && !touchesFocus,
    })
  }

  return rendered
})

const peerCount = computed(() => Math.max(0, props.nodes.length - 1))

function handleNodeClick(id: string) {
  emit('select', id)
  zoomedId.value = zoomedId.value === id ? null : id
}

function deviceImage(type: MeshNode['deviceType']) {
  if (type === 'laptop') return deviceLaptopImg
  if (type === 'cloud') return deviceCloudImg
  return devicePcImg
}
</script>

<template>
  <div
    ref="containerRef"
    class="relative flex h-full min-h-[440px] w-full select-none items-center justify-center overflow-hidden rounded-lg bg-transparent sm:min-h-[520px]"
    @click.self="zoomedId = null"
  >
    <!-- 1:1 Pixel Mesh Connection Paths (uniform crisp stroke & angle-true coordinates across all viewports) -->
    <svg
      class="pointer-events-none absolute inset-0 size-full"
      :viewBox="`0 0 ${canvasW} ${canvasH}`"
    >
      <g v-for="edge in links" :key="edge.id">
        <line
          :x1="edge.x1"
          :y1="edge.y1"
          :x2="edge.x2"
          :y2="edge.y2"
          stroke="currentColor"
          :stroke-width="edge.highlighted ? 1.75 : 1.35"
          stroke-dasharray="4 5"
          stroke-linecap="round"
          :class="[
            'transition-[opacity,color] duration-300',
            edge.highlighted
              ? 'text-primary dark:text-rose-400 opacity-95'
              : edge.dimmed
                ? 'text-muted-foreground/30 opacity-25'
                : edge.active
                  ? 'text-primary/60 dark:text-rose-500/55'
                  : 'text-muted-foreground/35',
          ]"
        />
        <circle
          :cx="edge.x1"
          :cy="edge.y1"
          :r="edge.highlighted ? 2.2 : 1.75"
          fill="currentColor"
          :class="[
            'transition-[opacity,color] duration-300',
            edge.highlighted
              ? 'text-primary dark:text-rose-400 opacity-95'
              : edge.dimmed
                ? 'text-muted-foreground/30 opacity-20'
                : edge.active
                  ? 'text-primary/65 dark:text-rose-500/60'
                  : 'text-muted-foreground/35',
          ]"
        />
        <circle
          :cx="edge.x2"
          :cy="edge.y2"
          :r="edge.highlighted ? 2.2 : 1.75"
          fill="currentColor"
          :class="[
            'transition-[opacity,color] duration-300',
            edge.highlighted
              ? 'text-primary dark:text-rose-400 opacity-95'
              : edge.dimmed
                ? 'text-muted-foreground/30 opacity-20'
                : edge.active
                  ? 'text-primary/65 dark:text-rose-500/60'
                  : 'text-muted-foreground/35',
          ]"
        />
      </g>
    </svg>

    <!-- Normalized Device Nodes (exact center anchor at (x, y); uniform Laptop & PC screen geometry) -->
    <button
      v-for="item in positioned"
      :key="item.node.id"
      type="button"
      @click="handleNodeClick(item.node.id)"
      @mouseenter="hoveredId = item.node.id"
      @mouseleave="hoveredId = null"
      :style="{
        left: `${item.x}px`,
        top: `${item.y}px`,
        transform: `translate(-50%, -50%) scale(${item.scale})`,
      }"
      :class="[
        'absolute h-28 w-40 origin-center cursor-pointer rounded-lg bg-transparent p-0 text-foreground transition-[transform,opacity] duration-500 ease-[cubic-bezier(0.16,1,0.3,1)]',
        zoomedId === item.node.id
          ? 'z-20 opacity-100'
          : zoomedId !== null
            ? 'z-0 opacity-45'
            : 'z-10 opacity-100',
      ]"
    >
      <!-- Normalized 160x112 Hardware Stage (both Laptop and PC match ~120x78px screen dimensions) -->
      <div class="relative h-28 w-40">
        <img
          :src="deviceImage(item.node.deviceType)"
          :alt="item.node.name"
          :class="[
            'pointer-events-none absolute max-w-none object-contain',
            item.node.deviceType === 'laptop'
              ? '-left-[7px] -top-[31px] size-[174px]'
              : 'left-0 -top-[23px] size-40',
          ]"
        />
        <!-- Live Telemetry Inside Screen -->
        <div
          v-if="item.node.cpuPct !== null && item.node.deviceType !== 'cloud'"
          :class="[
            'pointer-events-none absolute flex flex-col justify-center gap-1.5 overflow-hidden bg-transparent px-2.5 font-mono text-[10px] leading-none text-slate-100',
            item.node.deviceType === 'laptop'
              ? 'left-[12.7%] top-[12.2%] h-[71%] w-[74.5%]'
              : 'left-[11.9%] top-[2%] h-[68.9%] w-[76%]',
          ]"
        >
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">CPU</span>
              <span>{{ item.node.cpuPct }}%</span>
            </div>
            <div class="h-1 w-full rounded-full bg-white/15">
              <div
                class="h-full rounded-full bg-sky-400 transition-all"
                :style="{ width: `${item.node.cpuPct}%` }"
              />
            </div>
          </div>
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">RAM</span>
              <span>{{ item.node.ramUsedGb }}G</span>
            </div>
            <div class="h-1 w-full rounded-full bg-white/15">
              <div
                class="h-full rounded-full bg-violet-400 transition-all"
                :style="{ width: `${Math.min(100, Math.round(((item.node.ramUsedGb ?? 0) / (item.node.ramTotalGb || 1)) * 100))}%` }"
              />
            </div>
          </div>
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">GPU</span>
              <span>{{ item.node.gpuPct ?? 0 }}%</span>
            </div>
            <div class="h-1 w-full rounded-full bg-white/15">
              <div
                class="h-full rounded-full bg-emerald-400 transition-all"
                :style="{ width: `${item.node.gpuPct ?? 0}%` }"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- Label + Role Badge anchored cleanly below hardware stage without shifting center (x, y) -->
      <div class="pointer-events-none absolute left-1/2 top-full flex w-48 -translate-x-1/2 flex-col items-center pt-1.5">
        <span class="max-w-[184px] truncate text-[17px] leading-tight font-semibold tracking-tight">
          {{ item.node.name }}
        </span>
        <Badge
          :variant="selectedId === item.node.id ? 'secondary' : 'outline'"
          :class="[
            'mt-1 px-2.5 py-0.5 text-xs',
            selectedId === item.node.id ? 'ring-1 ring-primary/50' : '',
          ]"
        >
          {{ item.node.cloudProvider ? `${item.node.role} · ${item.node.cloudProvider}` : item.node.role }}
        </Badge>
      </div>
    </button>

    <!-- Node Status + Connect Node Button -->
    <div class="absolute left-3 top-3 z-30">
      <Badge :variant="peerCount > 0 ? 'success' : 'outline'" class="bg-background/80 backdrop-blur-xs">
        {{ nodes.length }} Node{{ nodes.length === 1 ? '' : 's' }} · {{ peerCount }} Peer{{ peerCount === 1 ? '' : 's' }}
      </Badge>
    </div>
    <div class="absolute right-3 top-3 z-30">
      <Button size="sm" @click="emit('connect')">
        <Plus class="size-4" />
        Connect Node
      </Button>
    </div>
  </div>
</template>
