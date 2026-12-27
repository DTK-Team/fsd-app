<script setup lang="ts">
import ComponentPalette from "../toolbar/ComponentPalette.vue";

defineProps<{
  collapsed: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{ (e: "add-block", blockId: string): void }>();
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[260px] shrink-0 flex-col border-r border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div class="min-h-0 flex-1">
      <ComponentPalette :can-edit="canEdit" @add-block="emit('add-block', $event)" />
    </div>
  </aside>
</template>
