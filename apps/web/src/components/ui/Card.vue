<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>

<template>
  <div :class="cn('bg-muted/55 text-card-foreground flex flex-col gap-5 rounded-lg py-5 transition-colors', props.class)">
    <slot />
  </div>
</template>
