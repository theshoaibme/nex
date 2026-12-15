<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    value?: number
    max?: number
    class?: HTMLAttributes['class']
    indicatorClass?: HTMLAttributes['class']
  }>(),
  { value: 0, max: 100 },
)
</script>

<template>
  <div :class="cn('bg-primary/15 relative h-2 w-full overflow-hidden rounded-md', props.class)">
    <div
      :class="cn('bg-primary h-full transition-all duration-300', props.indicatorClass)"
      :style="{ width: `${Math.min(100, Math.max(0, (value / max) * 100))}%` }"
    />
  </div>
</template>
