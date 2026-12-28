<script setup lang="ts">
import { computed, ref, toRef, watch } from "vue";
import { Eye, Frame, GitMerge, Lock, ShieldOff } from "lucide-vue-next";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { useProperties } from "../../composables/useProperties";
import { useLocale } from "../../composables/useLocale";
import { MAX_FRAME_NAME_LENGTH } from "../../lib/inspector/propertyUtils";
import InspectorStyleTab from "./InspectorStyleTab.vue";
import InspectorTextTab from "./InspectorTextTab.vue";
import InspectorArrangeTab from "./InspectorArrangeTab.vue";

const { t } = useLocale();

export type InspectorReadOnlyReason = "view" | "kicked" | "conflict";

const props = defineProps<{
  adapter: BackendAdapter;
  boardId: string;
  selectedIds: string[];
  canEdit: boolean;
  readOnlyReason?: InspectorReadOnlyReason;
}>();

const readOnlyNotice = computed(() => {
  if (props.readOnlyReason === "kicked") {
    return {
      title: "Đã thu hồi quyền",
      description: "Chủ phòng đã mời bạn rời khỏi phòng cộng tác.",
      icon: ShieldOff,
      cardClass:
        "border-[color-mix(in_srgb,var(--danger)_28%,transparent)] bg-[var(--danger-soft)]/80",
      iconClass: "text-[var(--danger-text)]",
      titleClass: "text-[var(--danger-text)]",
      descClass: "text-[var(--text-secondary)]",
      role: "alert" as const,
    };
  }
  if (props.readOnlyReason === "conflict") {
    return {
      title: "Tạm khóa do xung đột",
      description: "Hoàn tất đối chiếu trước khi chỉnh sửa tiếp.",
      icon: GitMerge,
      cardClass:
        "border-[color-mix(in_srgb,var(--warning)_32%,transparent)] bg-[var(--warning-soft)]/80",
      iconClass: "text-[var(--warning-text)]",
      titleClass: "text-[var(--warning-text)]",
      descClass: "text-[var(--text-secondary)]",
      role: "status" as const,
    };
  }
  return {
    title: "Chỉ xem",
    description: "Liên hệ chủ phòng nếu bạn cần quyền chỉnh sửa.",
    icon: Eye,
    cardClass: "border-[var(--border-default)] bg-[var(--bg-surface)]/75",
    iconClass: "text-[var(--text-secondary)]",
    titleClass: "text-[var(--text-primary)]",
    descClass: "text-[var(--text-secondary)]",
    role: "status" as const,
  };
});

type InspectorTab = "style" | "text" | "arrange";
const activeTab = ref<InspectorTab>("style");

const TABS = computed<{ key: InspectorTab; label: string }[]>(() => [
  { key: "style", label: t("props.style") },
  { key: "text", label: t("props.text") },
  { key: "arrange", label: t("props.arrange") },
]);

const {
  selectedNodes,
  allLocked,
  isReadOnly,
  errorMessage,
  commitTransform,
  updateStyle,
  updateText,
  updateName,
  reorderLayer,
} = useProperties(
  props.adapter,
  toRef(props, "boardId"),
  toRef(props, "selectedIds"),
  toRef(props, "canEdit")
);

const selectedFrame = computed(() => {
  const frames = selectedNodes.value.filter((n) => n.kind === "frame");
  return frames.length === 1 ? frames[0] : null;
});
const frameNameDisabled = computed(() => isReadOnly.value || Boolean(selectedFrame.value?.locked));
const frameNameDraft = ref("");
const frameNameFocused = ref(false);
const editingFrameId = ref<string | null>(null);
const frameNameComposing = ref(false);

watch(
  () => [selectedFrame.value?.id, selectedFrame.value?.name] as const,
  ([nextId, name]) => {
    if (frameNameFocused.value && editingFrameId.value && editingFrameId.value !== nextId) {
      commitFrameName();
    }
    if (!frameNameFocused.value) {
      frameNameDraft.value = name ?? "";
    }
  },
  { immediate: true }
);

function startFrameNameEdit() {
  frameNameFocused.value = true;
  editingFrameId.value = selectedFrame.value?.id ?? null;
}

function commitFrameName() {
  const targetId = editingFrameId.value ?? selectedFrame.value?.id ?? null;
  frameNameFocused.value = false;
  editingFrameId.value = null;
  if (!targetId) return;

  const isSameFrame = selectedFrame.value?.id === targetId;
  if (isSameFrame && frameNameDisabled.value) {
    frameNameDraft.value = selectedFrame.value?.name ?? "";
    return;
  }

  const trimmed = frameNameDraft.value.trim().slice(0, MAX_FRAME_NAME_LENGTH);
  if (trimmed) {
    if (!isSameFrame || trimmed !== selectedFrame.value?.name) {
      void updateName(trimmed, targetId);
    }
  }
  frameNameDraft.value = isSameFrame
    ? trimmed || (selectedFrame.value?.name ?? "")
    : (selectedFrame.value?.name ?? "");
}

function onFrameNameKeydown(e: KeyboardEvent) {
  if (e.isComposing || frameNameComposing.value) return;
  if (e.key === "Enter") {
    e.preventDefault();
    (e.target as HTMLInputElement).blur();
  } else if (e.key === "Escape") {
    e.preventDefault();
    frameNameDraft.value = selectedFrame.value?.name ?? "";
    frameNameFocused.value = false;
    editingFrameId.value = null;
    (e.target as HTMLInputElement).blur();
  }
}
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
      class="mx-3 mt-2.5 rounded-md border border-[var(--danger)]/30 bg-[var(--danger-soft)] px-2.5 py-1.5 text-[11px] text-[var(--danger-text)]"
    >
      {{ errorMessage }}
    </p>

    <div
      v-if="!canEdit && (readOnlyReason === 'kicked' || readOnlyReason === 'conflict')"
      :role="readOnlyNotice.role"
      class="mx-3 mt-3 flex items-start gap-2 rounded-lg border px-2.5 py-2"
      :class="readOnlyNotice.cardClass"
    >
      <component
        :is="readOnlyNotice.icon"
        class="mt-[1px] h-3.5 w-3.5 shrink-0"
        :stroke-width="1.8"
        :class="readOnlyNotice.iconClass"
        aria-hidden="true"
      />
      <div class="min-w-0">
        <p class="text-[12px] font-medium leading-tight" :class="readOnlyNotice.titleClass">
          {{ readOnlyNotice.title }}
        </p>
        <p class="mt-0.5 text-[11px] leading-[1.4]" :class="readOnlyNotice.descClass">
          {{ readOnlyNotice.description }}
        </p>
      </div>
    </div>

    <div
      v-else-if="canEdit && allLocked"
      class="mx-3 mt-2.5 flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-secondary)]"
    >
      <Lock class="h-3.5 w-3.5 shrink-0" />
      <span>{{ t("props.locked") }}</span>
    </div>

    <div v-if="selectedFrame" class="border-b border-[var(--border-default)] px-3.5 py-2.5">
      <label class="block space-y-1">
        <span
          class="flex items-center gap-1.5 text-[11px] font-medium text-[var(--text-secondary)]"
        >
          <Frame class="h-3 w-3 shrink-0" aria-hidden="true" />
          <span>{{ t("props.frameName") }}</span>
        </span>
        <input
          v-model="frameNameDraft"
          type="text"
          :maxlength="MAX_FRAME_NAME_LENGTH"
          :disabled="frameNameDisabled"
          :placeholder="t('props.frameNamePlaceholder')"
          class="h-7 w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-medium text-[var(--text-primary)] outline-none transition hover:border-[var(--border-strong)] focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-55"
          @focus="startFrameNameEdit"
          @compositionstart="frameNameComposing = true"
          @compositionend="frameNameComposing = false"
          @blur="commitFrameName"
          @keydown="onFrameNameKeydown"
        />
      </label>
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
        @commit="(field, value) => commitTransform(field, value, false)"
        @update-style="updateStyle"
        @reorder="reorderLayer"
      />
    </template>
  </div>
</template>
