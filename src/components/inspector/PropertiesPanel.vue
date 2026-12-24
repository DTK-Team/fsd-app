<script setup lang="ts">
import { ref, toRef } from "vue";
import { Eye, Lock } from "lucide-vue-next";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { useProperties } from "../../composables/useProperties";
import InspectorStyleTab from "./InspectorStyleTab.vue";
import InspectorTextTab from "./InspectorTextTab.vue";
import InspectorArrangeTab from "./InspectorArrangeTab.vue";

const props = defineProps<{
  adapter: BackendAdapter;
  boardId: string;
  selectedIds: string[];
  canEdit: boolean;
}>();

type InspectorTab = "style" | "text" | "arrange";
const activeTab = ref<InspectorTab>("style");

const TABS: { key: InspectorTab; label: string }[] = [
  { key: "style", label: "Style" },
  { key: "text", label: "Text" },
  { key: "arrange", label: "Arrange" },
];

const {
  selectedNodes,
  allLocked,
  isReadOnly,
  errorMessage,
  commitTransform,
  updateStyle,
  updateText,
  reorderLayer,
} = useProperties(
  props.adapter,
  toRef(props, "boardId"),
  toRef(props, "selectedIds"),
  toRef(props, "canEdit")
);
</script>

<template>
  <div class="flex flex-col">
    <!-- Segmented tab control (Figma / Notion style) -->
    <div class="border-b border-[var(--border-default)] px-3 py-2">
      <div
        class="grid grid-cols-3 gap-0.5 rounded-lg bg-[var(--bg-surface)] p-0.5 text-[11px] font-medium"
        role="tablist"
      >
        <button
          v-for="tab in TABS"
          :key="tab.key"
          type="button"
          role="tab"
          :aria-selected="activeTab === tab.key"
          class="cursor-pointer rounded-md py-1.5 text-center transition"
          :class="
            activeTab === tab.key
              ? 'bg-[var(--bg-app)] font-semibold text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="activeTab = tab.key"
        >
          {{ tab.label }}
        </button>
      </div>
    </div>

    <p
      v-if="errorMessage"
      role="alert"
      class="mx-3 mt-2.5 rounded-md border border-[var(--danger)]/30 bg-[var(--danger-soft)] px-2.5 py-1.5 text-[11px] text-[var(--danger)]"
    >
      {{ errorMessage }}
    </p>

    <div
      v-if="!canEdit"
      class="mx-3 mt-2.5 flex items-center gap-1.5 rounded-md border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--warning)]"
    >
      <Eye class="h-3.5 w-3.5 shrink-0" />
      <span>Chế độ Chỉ xem (Can view)</span>
    </div>

    <div
      v-else-if="allLocked"
      class="mx-3 mt-2.5 flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-secondary)]"
    >
      <Lock class="h-3.5 w-3.5 shrink-0" />
      <span>Khối đang bị khóa</span>
    </div>

    <template v-if="selectedNodes.length > 0">
      <InspectorStyleTab
        v-if="activeTab === 'style'"
        :nodes="selectedNodes"
        :disabled="isReadOnly"
        @update-style="updateStyle"
      />

      <InspectorTextTab
        v-else-if="activeTab === 'text'"
        :nodes="selectedNodes"
        :disabled="isReadOnly"
        @update-text="updateText"
        @update-style="updateStyle"
      />

      <InspectorArrangeTab
        v-else
        :nodes="selectedNodes"
        :disabled="isReadOnly"
        @commit="(field, value, constrain) => commitTransform(field, value, constrain)"
        @update-style="updateStyle"
        @reorder="reorderLayer"
      />
    </template>
  </div>
</template>
