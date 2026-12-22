<script setup lang="ts">
import { Shapes } from "lucide-vue-next";
import type { ShapeKind } from "@drawteam/contract";
import ComponentPalette from "../toolbar/ComponentPalette.vue";

defineProps<{
  collapsed: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{ (e: "add-shape", kind: ShapeKind): void }>();
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[260px] shrink-0 flex-col border-r border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div
      class="flex h-10 shrink-0 items-center gap-1.5 border-b border-[var(--border-default)] px-3 text-xs font-semibold"
    >
      <Shapes class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
      Khối thành phần
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto">
      <ComponentPalette :can-edit="canEdit" @add-shape="emit('add-shape', $event)" />
    </div>
  </aside>
</template>
