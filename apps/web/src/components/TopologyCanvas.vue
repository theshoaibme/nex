<script setup lang="ts">
import { computed, ref } from 'vue'
import { Plus } from '@lucide/vue'
import deviceLaptopImg from '@/assets/device-laptop.png'
import devicePcImg from '@/assets/device-pc.png'
import Badge from '@/components/ui/Badge.vue'
import Button from '@/components/ui/Button.vue'

export interface MeshNode {
  id: string
  name: string
  deviceType: 'laptop' | 'pc' | 'server'
  role: 'Host' | 'Peer'
  address: string
  status: 'online' | 'offline'
  cpuPct: number | null
  ramUsedGb: number | null
  ramTotalGb: number | null
  gpuPct: number | null
  tempC: number | null
  isCustom?: boolean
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

interface PositionedNode {
  node: MeshNode
  x: number
  y: number
}

const positioned = computed<PositionedNode[]>(() => {
  const list = props.nodes
  if (list.length === 0) return []

  const hostIdx = list.findIndex((n) => n.role === 'Host')
  const centerIdx = hostIdx >= 0 ? hostIdx : 0
  const centerNode = list[centerIdx]!

  if (list.length === 1) {
    return [{ node: centerNode, x: 50, y: 46 }]
  }

  const peers = list.filter((_, i) => i !== centerIdx)
  const result: PositionedNode[] = [{ node: centerNode, x: 50, y: 52 }]
  const radiusX = 33
  const radiusY = 29

  peers.forEach((peer, idx) => {
    const angle = (idx / peers.length) * Math.PI * 2 - Math.PI / 2
    result.push({
      node: peer,
      x: 50 + Math.cos(angle) * radiusX,
      y: 52 + Math.sin(angle) * radiusY,
    })
  })

  return result
})

const links = computed(() => {
  const posMap = new Map(positioned.value.map((p) => [p.node.id, p]))
  const edges: { id: string; a: string; b: string; x1: number; y1: number; x2: number; y2: number; active: boolean }[] = []
  const seen = new Set<string>()

  for (const item of positioned.value) {
    for (const targetId of item.node.connectedTo) {
      const target = posMap.get(targetId)
      if (!target) continue
      const key = [item.node.id, targetId].sort().join('--')
      if (seen.has(key)) continue
      seen.add(key)
      edges.push({
        id: key,
        a: item.node.id,
        b: targetId,
        x1: item.x,
        y1: item.y,
        x2: target.x,
        y2: target.y,
        active: item.node.status === 'online' && target.node.status === 'online',
      })
    }
  }
  return edges
})

const peerCount = computed(() => Math.max(0, props.nodes.length - 1))

const zoomedId = ref<string | null>(null)

function handleNodeClick(id: string) {
  emit('select', id)
  zoomedId.value = zoomedId.value === id ? null : id
}

function deviceImage(type: MeshNode['deviceType']) {
  if (type === 'laptop') return deviceLaptopImg
  return devicePcImg
}
</script>

<template>
  <div
    class="relative flex h-full min-h-[420px] w-full items-center justify-center overflow-hidden rounded-lg bg-transparent"
    @click.self="zoomedId = null"
  >
    <!-- Mesh Connection Lines (thin wires with 3D depth zoom effect) -->
    <svg
      :class="[
        'pointer-events-none absolute inset-0 size-full transition-[scale,opacity] duration-500 ease-[cubic-bezier(0.16,1,0.3,1)]',
        zoomedId ? 'scale-110' : 'scale-100',
      ]"
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
    >
      <line
        v-for="edge in links"
        :key="edge.id"
        :x1="edge.x1"
        :y1="edge.y1"
        :x2="edge.x2"
        :y2="edge.y2"
        stroke="currentColor"
        :class="[
          'transition-opacity duration-500',
          zoomedId
            ? edge.a === zoomedId || edge.b === zoomedId
              ? 'text-primary/75 opacity-100'
              : 'text-muted-foreground/20 opacity-20'
            : edge.active
              ? 'text-primary/45'
              : 'text-muted-foreground/25',
        ]"
        stroke-width="0.6"
        stroke-dasharray="1.4 1"
      />
    </svg>

    <!-- Nodes (Local Host + Connected Peers) -->
    <button
      v-for="item in positioned"
      :key="item.node.id"
      type="button"
      @click="handleNodeClick(item.node.id)"
      :style="{ left: `${item.x}%`, top: `${item.y}%` }"
      :class="[
        'absolute -translate-x-1/2 -translate-y-1/2 flex aspect-square w-56 flex-col items-center justify-center gap-0 rounded-lg bg-transparent p-2 text-foreground cursor-pointer transition-[scale,opacity] duration-500 ease-[cubic-bezier(0.16,1,0.3,1)]',
        zoomedId === item.node.id
          ? 'z-20 scale-[0.8] sm:scale-100'
          : zoomedId !== null
            ? 'z-0 scale-[0.35] opacity-40 sm:scale-[0.45]'
            : 'z-10 scale-[0.42] sm:scale-[0.58]',
      ]"
    >
      <div class="relative flex items-center justify-center">
        <img
          :src="deviceImage(item.node.deviceType)"
          :alt="item.node.name"
          class="size-40 object-contain"
        />
        <!-- Live Telemetry Inside Screen (native 1x resolution when zoomed, zero blur) -->
        <div
          v-if="item.node.cpuPct !== null"
          :class="[
            'pointer-events-none absolute flex flex-col justify-center gap-1 overflow-hidden bg-transparent px-2 font-mono text-[10px] leading-none text-slate-100',
            item.node.deviceType === 'laptop' ? 'top-[29%] h-[38%] w-[64%]' : 'top-[19%] h-[42%] w-[70%]',
          ]"
        >
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">CPU</span>
              <span>{{ item.node.cpuPct }}%</span>
            </div>
            <div class="h-1 w-full bg-white/15">
              <div class="h-full bg-sky-400 transition-all" :style="{ width: `${item.node.cpuPct}%` }" />
            </div>
          </div>
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">RAM</span>
              <span>{{ item.node.ramUsedGb }}G</span>
            </div>
            <div class="h-1 w-full bg-white/15">
              <div
                class="h-full bg-violet-400 transition-all"
                :style="{ width: `${Math.min(100, Math.round(((item.node.ramUsedGb ?? 0) / (item.node.ramTotalGb || 1)) * 100))}%` }"
              />
            </div>
          </div>
          <div class="flex flex-col gap-0.5">
            <div class="flex justify-between">
              <span class="text-slate-300">GPU</span>
              <span>{{ item.node.gpuPct ?? 0 }}%</span>
            </div>
            <div class="h-1 w-full bg-white/15">
              <div class="h-full bg-emerald-400 transition-all" :style="{ width: `${item.node.gpuPct ?? 0}%` }" />
            </div>
          </div>
        </div>
      </div>
      <span class="-mt-1 max-w-[180px] truncate text-lg leading-tight font-medium">{{ item.node.name }}</span>
      <Badge
        variant="outline"
        class="mt-1 px-2.5 py-0.5 text-sm"
      >
        {{ item.node.role }}
      </Badge>
    </button>

    <!-- Node Status + Connect Node Button -->
    <div class="absolute left-3 top-3">
      <Badge :variant="peerCount > 0 ? 'success' : 'outline'" class="bg-background/75">
        {{ nodes.length }} Node{{ nodes.length === 1 ? '' : 's' }} · {{ peerCount }} Peer{{ peerCount === 1 ? '' : 's' }}
      </Badge>
    </div>
    <div class="absolute right-3 top-3">
      <Button size="sm" @click="emit('connect')">
        <Plus class="size-4" />
        Connect Node
      </Button>
    </div>
  </div>
</template>
