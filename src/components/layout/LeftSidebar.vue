<script setup lang="ts">
import { ref } from "vue";
import { Layers, Shapes } from "lucide-vue-next";
import type { ShapeKind } from "@drawteam/contract";
import ComponentPalette from "../toolbar/ComponentPalette.vue";

defineProps<{
  collapsed: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{ (e: "add-shape", kind: ShapeKind): void }>();

const activeTab = ref<"components" | "layers">("components");
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[260px] shrink-0 flex-col border-r border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <!-- Tabs: Khối | Layers (chừa cho DRA-24) -->
    <div class="grid grid-cols-2 border-b border-[var(--border-default)] text-xs font-medium">
      <button
        type="button"
        class="inline-flex cursor-pointer items-center justify-center gap-1.5 py-2.5 transition"
        :class="
          activeTab === 'components'
            ? 'border-b-2 border-[var(--accent-primary)] text-[var(--accent-primary)]'
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
        "
        @click="activeTab = 'components'"
      >
        <Shapes class="h-3.5 w-3.5" />
        Khối
      </button>
      <button
        type="button"
        class="inline-flex cursor-pointer items-center justify-center gap-1.5 py-2.5 transition"
        :class="
          activeTab === 'layers'
            ? 'border-b-2 border-[var(--accent-primary)] text-[var(--accent-primary)]'
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
        "
        @click="activeTab = 'layers'"
      >
        <Layers class="h-3.5 w-3.5" />
        Layers
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto">
      <ComponentPalette
        v-if="activeTab === 'components'"
        :can-edit="canEdit"
        @add-shape="emit('add-shape', $event)"
      />
      <!-- TODO(DRA-24): Minh Khoa & Thư Lâm ghép Layer Panel (Lock/Unlock, Group/Ungroup) vào tab này. -->
      <div v-else class="p-4 text-center text-xs text-[var(--text-secondary)]">
        <Layers class="mx-auto mb-2 h-6 w-6 opacity-60" />
        <p class="font-medium text-[var(--text-primary)]">Danh sách Layers</p>
        <p class="mt-1">Sẽ được tích hợp cùng tính năng Lock/Group ở DRA-24.</p>
      </div>
    </div>
  </aside>
</template>
