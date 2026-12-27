<script setup lang="ts">
import { Shapes } from "lucide-vue-next";
import ComponentPalette from "../toolbar/ComponentPalette.vue";
import { useLocale } from "../../composables/useLocale";

const { t } = useLocale();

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
    <div
      class="flex h-10 shrink-0 items-center gap-1.5 border-b border-[var(--border-default)] px-3 text-xs font-semibold"
    >
      <Shapes class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
      {{ t("sidebar.components") }}
    </div>

    <div class="min-h-0 flex-1">
      <ComponentPalette :can-edit="canEdit" @add-block="emit('add-block', $event)" />
    </div>
  </aside>
</template>
