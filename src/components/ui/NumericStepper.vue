<script setup lang="ts">
import { ChevronDown, ChevronUp } from "lucide-vue-next";

defineProps<{
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "step", delta: 1 | -1): void;
}>();
</script>

<template>
  <div class="flex shrink-0 flex-col border-l border-[var(--border-default)]/60 pl-0.5">
    <button
      type="button"
      tabindex="-1"
      aria-label="Increase"
      :disabled="disabled"
      class="inline-flex h-3 w-3.5 cursor-pointer items-center justify-center rounded-xs text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
      @mousedown.prevent
      @click="emit('step', 1)"
    >
      <ChevronUp class="h-2.5 w-2.5" />
    </button>
    <button
      type="button"
      tabindex="-1"
      aria-label="Decrease"
      :disabled="disabled"
      class="inline-flex h-3 w-3.5 cursor-pointer items-center justify-center rounded-xs text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
      @mousedown.prevent
      @click="emit('step', -1)"
    >
      <ChevronDown class="h-2.5 w-2.5" />
    </button>
  </div>
</template>
