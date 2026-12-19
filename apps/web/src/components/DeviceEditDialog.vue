<script setup lang="ts">
import { ref, watch } from 'vue'
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from 'reka-ui'
import { Cloud, Laptop, Monitor, Sliders, X } from '@lucide/vue'
import type { MeshNode } from '@/components/TopologyCanvas.vue'
import Badge from '@/components/ui/Badge.vue'
import Button from '@/components/ui/Button.vue'
import Input from '@/components/ui/Input.vue'
import Slider from '@/components/ui/Slider.vue'

export interface DeviceEditPayload {
  id: string
  display_name: string
  device_type: 'laptop' | 'pc' | 'cloud'
  cloud_provider: string | null
  auto_control: boolean
  cpu_quota_pct: number
  ram_quota_mb: number | null
  role: 'Admin' | 'Operator' | 'Worker' | 'StorageOnly'
  mode: 'Eco' | 'Balanced' | 'Turbo' | 'RamFocus' | 'GpuFocus'
}

const props = defineProps<{
  open: boolean
  node: MeshNode | null
  saving?: boolean
}>()

const emit = defineEmits<{
  'update:open': [value: boolean]
  save: [payload: DeviceEditPayload]
}>()

const name = ref('')
const deviceType = ref<'laptop' | 'pc' | 'cloud'>('pc')
const cloudProvider = ref('Google Colab')
const autoControl = ref(true)
const cpuQuotaPct = ref(100)
const ramQuotaGb = ref(16)
const nodeRole = ref<'Admin' | 'Operator' | 'Worker' | 'StorageOnly'>('Worker')
const mode = ref<'Eco' | 'Balanced' | 'Turbo' | 'RamFocus' | 'GpuFocus'>('Balanced')

const cloudProviders = ['Google Colab', 'Kaggle', 'RunPod', 'Cloud VM']
const roles: Array<'Admin' | 'Operator' | 'Worker' | 'StorageOnly'> = [
  'Admin',
  'Operator',
  'Worker',
  'StorageOnly',
]
const modes: Array<'Eco' | 'Balanced' | 'Turbo' | 'RamFocus' | 'GpuFocus'> = [
  'Eco',
  'Balanced',
  'Turbo',
  'RamFocus',
  'GpuFocus',
]

watch(
  () => [props.open, props.node] as const,
  ([isOpen, node]) => {
    if (!isOpen || !node) return
    name.value = node.name
    deviceType.value = node.deviceType
    cloudProvider.value = node.cloudProvider || 'Google Colab'
    autoControl.value = node.autoControl ?? true
    cpuQuotaPct.value = node.cpuQuotaPct ?? 100
    const maxRam = Math.max(4, node.ramTotalGb ?? 32)
    ramQuotaGb.value = node.ramQuotaMb
      ? Math.min(maxRam, Math.max(4, Math.round(node.ramQuotaMb / 1024)))
      : maxRam
    nodeRole.value = node.nodeRole ?? (node.role === 'Host' ? 'Admin' : 'Worker')
    mode.value = node.mode ?? 'Balanced'
  },
  { immediate: true },
)

function handleSave() {
  if (!props.node) return
  emit('save', {
    id: props.node.id,
    display_name: name.value.trim() || props.node.name,
    device_type: deviceType.value,
    cloud_provider: deviceType.value === 'cloud' ? cloudProvider.value : null,
    auto_control: autoControl.value,
    cpu_quota_pct: cpuQuotaPct.value,
    ram_quota_mb: autoControl.value ? null : ramQuotaGb.value * 1024,
    role: nodeRole.value,
    mode: mode.value,
  })
}
</script>

<template>
  <DialogRoot :open="open" @update:open="emit('update:open', $event)">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-50 bg-background/80 backdrop-blur-xs data-[state=open]:animate-in data-[state=closed]:animate-out"
      />
      <DialogContent
        class="fixed left-1/2 top-1/2 z-50 flex max-h-[90vh] w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 flex-col gap-4 overflow-y-auto rounded-xl border bg-card p-5 text-card-foreground shadow-xl"
      >
        <div class="flex items-start justify-between gap-3">
          <div class="flex flex-col gap-1">
            <div class="flex items-center gap-2">
              <Sliders class="size-4 text-primary" />
              <DialogTitle class="text-base font-semibold">
                Configure Device
              </DialogTitle>
              <Badge v-if="node" variant="outline" class="font-mono text-[11px]">
                {{ node.role }}
              </Badge>
            </div>
            <DialogDescription class="text-xs text-muted-foreground">
              Manage device identity, cloud runtime, RBAC role, and manual/automatic resource quotas.
            </DialogDescription>
          </div>
          <DialogClose as-child>
            <Button variant="ghost" size="icon" class="size-7" aria-label="Close">
              <X class="size-4" />
            </Button>
          </DialogClose>
        </div>

        <div v-if="node" class="flex flex-col gap-4 text-xs">
          <!-- Device Name & Address -->
          <div class="grid gap-2 sm:grid-cols-2">
            <div class="flex flex-col gap-1">
              <span class="text-muted-foreground">Device Name</span>
              <Input v-model="name" placeholder="Device name" class="h-8 text-xs" />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-muted-foreground">Endpoint</span>
              <Input :model-value="node.address" disabled class="h-8 font-mono text-xs opacity-70" />
            </div>
          </div>

          <!-- Device Type -->
          <div class="flex flex-col gap-1.5">
            <span class="text-muted-foreground">Device Type</span>
            <div class="grid grid-cols-3 gap-2">
              <Button
                :variant="deviceType === 'laptop' ? 'default' : 'outline'"
                size="sm"
                class="h-8"
                @click="deviceType = 'laptop'"
              >
                <Laptop class="size-3.5" />
                Laptop
              </Button>
              <Button
                :variant="deviceType === 'pc' ? 'default' : 'outline'"
                size="sm"
                class="h-8"
                @click="deviceType = 'pc'"
              >
                <Monitor class="size-3.5" />
                PC
              </Button>
              <Button
                :variant="deviceType === 'cloud' ? 'default' : 'outline'"
                size="sm"
                class="h-8"
                @click="deviceType = 'cloud'"
              >
                <Cloud class="size-3.5" />
                Cloud
              </Button>
            </div>
          </div>

          <!-- Cloud Provider -->
          <div v-if="deviceType === 'cloud'" class="flex flex-col gap-1.5">
            <span class="text-muted-foreground">Cloud Platform</span>
            <div class="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
              <Button
                v-for="cp in cloudProviders"
                :key="cp"
                :variant="cloudProvider === cp ? 'default' : 'outline'"
                size="sm"
                class="h-7 text-[11px]"
                @click="cloudProvider = cp"
              >
                {{ cp }}
              </Button>
            </div>
          </div>

          <!-- Automatic vs Manual Control -->
          <div class="flex flex-col gap-2 rounded-lg border bg-background/50 p-3">
            <div class="flex items-center justify-between gap-2">
              <div class="flex flex-col">
                <span class="font-medium">Resource Control</span>
                <span class="text-[11px] text-muted-foreground">
                  {{ autoControl ? 'Automatic headroom & thermal balancing' : 'Manual CPU & RAM quota limits' }}
                </span>
              </div>
              <div class="flex gap-1">
                <Button
                  :variant="autoControl ? 'default' : 'outline'"
                  size="sm"
                  class="h-7 px-2.5 text-[11px]"
                  @click="autoControl = true"
                >
                  Automatic
                </Button>
                <Button
                  :variant="!autoControl ? 'default' : 'outline'"
                  size="sm"
                  class="h-7 px-2.5 text-[11px]"
                  @click="autoControl = false"
                >
                  Manual
                </Button>
              </div>
            </div>

            <div v-if="!autoControl" class="mt-2 flex flex-col gap-3 border-t pt-3">
              <div class="flex flex-col gap-1">
                <div class="flex justify-between text-[11px]">
                  <span class="text-muted-foreground">CPU Quota</span>
                  <span class="font-mono">{{ cpuQuotaPct }}%</span>
                </div>
                <Slider
                  :model-value="cpuQuotaPct"
                  :min="10"
                  :max="100"
                  :step="5"
                  @update:model-value="cpuQuotaPct = $event"
                />
              </div>
              <div class="flex flex-col gap-1">
                <div class="flex justify-between text-[11px]">
                  <span class="text-muted-foreground">RAM Quota</span>
                  <span class="font-mono">{{ ramQuotaGb }} / {{ node.ramTotalGb ?? 32 }} GB</span>
                </div>
                <Slider
                  :model-value="ramQuotaGb"
                  :min="4"
                  :max="Math.max(4, node.ramTotalGb ?? 32)"
                  :step="2"
                  @update:model-value="ramQuotaGb = $event"
                />
              </div>
            </div>
          </div>

          <!-- RBAC Role & Operational Mode -->
          <div class="grid gap-3 sm:grid-cols-2">
            <div class="flex flex-col gap-1.5">
              <span class="text-muted-foreground">RBAC Role</span>
              <div class="grid grid-cols-2 gap-1.5">
                <Button
                  v-for="r in roles"
                  :key="r"
                  :variant="nodeRole === r ? 'secondary' : 'outline'"
                  size="sm"
                  class="h-7 text-[11px]"
                  @click="nodeRole = r"
                >
                  {{ r }}
                </Button>
              </div>
            </div>
            <div class="flex flex-col gap-1.5">
              <span class="text-muted-foreground">Operational Mode</span>
              <div class="grid grid-cols-2 gap-1.5">
                <Button
                  v-for="m in modes"
                  :key="m"
                  :variant="mode === m ? 'secondary' : 'outline'"
                  size="sm"
                  class="h-7 text-[11px]"
                  @click="mode = m"
                >
                  {{ m }}
                </Button>
              </div>
            </div>
          </div>
        </div>

        <div class="flex justify-end gap-2 border-t pt-3">
          <DialogClose as-child>
            <Button variant="outline" size="sm">Cancel</Button>
          </DialogClose>
          <Button size="sm" :disabled="saving" @click="handleSave">
            {{ saving ? 'Saving...' : 'Save Changes' }}
          </Button>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
