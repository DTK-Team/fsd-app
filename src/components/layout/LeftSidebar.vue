<script setup lang="ts">
import ComponentPalette from "../toolbar/ComponentPalette.vue";
import ResizableAside from "./ResizableAside.vue";

defineProps<{
  collapsed: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{ (e: "add-block", blockId: string): void }>();
</script>

<template>
  <ResizableAside
    v-if="!collapsed"
    side="left"
    :default-width="260"
    :min-width="240"
    :max-width="480"
  >
    <div class="min-h-0 flex-1">
      <ComponentPalette :can-edit="canEdit" @add-block="emit('add-block', $event)" />
    </div>
  </ResizableAside>
</template>
