<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    modelValue?: number
    min?: number
    max?: number
    step?: number
    class?: HTMLAttributes['class']
  }>(),
  {
    modelValue: 0,
    min: 0,
    max: 100,
    step: 1,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: number]
}>()
</script>

<template>
  <input
    type="range"
    :value="modelValue"
    :min="min"
    :max="max"
    :step="step"
    @input="emit('update:modelValue', Number(($event.target as HTMLInputElement).value))"
    :class="cn(
      'h-1.5 w-full cursor-pointer appearance-none rounded-lg bg-primary/20 accent-primary outline-none',
      props.class,
    )"
  />
</template>
