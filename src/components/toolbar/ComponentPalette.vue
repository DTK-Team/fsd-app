<script setup lang="ts">
import type { Component } from "vue";
import {
  Frame,
  Image,
  PanelTop,
  RectangleHorizontal,
  Square,
  TextCursorInput,
  Type,
} from "lucide-vue-next";
import { toast } from "vue-sonner";
import { SHAPE_KINDS, type ShapeKind } from "@drawteam/contract";
import { DRAG_DATA_TYPE } from "../../lib/canvas/tokens";

const props = defineProps<{ canEdit: boolean }>();
const emit = defineEmits<{ (e: "add-shape", kind: ShapeKind): void }>();

interface PaletteMeta {
  label: string;
  hint: string;
  icon: Component;
}

const PALETTE_META: Record<ShapeKind, PaletteMeta> = {
  frame: { label: "Khung (Frame)", hint: "Vùng màn hình / trang", icon: Frame },
  rect: { label: "Hình chữ nhật", hint: "Khối bố cục cơ bản", icon: Square },
  text: { label: "Văn bản", hint: "Tiêu đề, đoạn chữ", icon: Type },
  button: { label: "Nút bấm", hint: "Hành động chính / phụ", icon: RectangleHorizontal },
  input: { label: "Ô nhập liệu", hint: "Trường nhập biểu mẫu", icon: TextCursorInput },
  image: { label: "Hình ảnh", hint: "Khung ảnh giữ chỗ", icon: Image },
  navbar: { label: "Thanh điều hướng", hint: "Thanh menu đầu trang", icon: PanelTop },
};

function handleClick(kind: ShapeKind) {
  if (!props.canEdit) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  emit("add-shape", kind);
}

function handleDragStart(e: DragEvent, kind: ShapeKind) {
  if (!props.canEdit) {
    e.preventDefault();
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  e.dataTransfer?.setData(DRAG_DATA_TYPE, kind);
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = "copy";
  }
}
</script>

<template>
  <div class="space-y-1.5 p-3">
    <p class="px-1 text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
      7 khối cơ bản (v1)
    </p>
    <p class="px-1 pb-1 text-xs text-[var(--text-secondary)]">
      Nhấn để thêm vào tâm hoặc kéo thả trực tiếp lên Canvas.
    </p>

    <div class="grid grid-cols-1 gap-1.5">
      <button
        v-for="kind in SHAPE_KINDS"
        :key="kind"
        type="button"
        :draggable="canEdit"
        class="group flex w-full items-center gap-2.5 rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] px-3 py-2 text-left transition"
        :class="
          canEdit
            ? 'cursor-grab hover:border-[var(--accent-primary)] hover:bg-[var(--accent-soft)] active:cursor-grabbing'
            : 'cursor-not-allowed opacity-60'
        "
        @click="handleClick(kind)"
        @dragstart="handleDragStart($event, kind)"
      >
        <div
          class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-[var(--bg-surface)] text-[var(--accent-primary)] group-hover:bg-[var(--bg-app)]"
        >
          <component :is="PALETTE_META[kind].icon" class="h-4 w-4" />
        </div>
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm font-medium text-[var(--text-primary)]">
            {{ PALETTE_META[kind].label }}
          </p>
          <p class="truncate text-[11px] text-[var(--text-secondary)]">
            {{ PALETTE_META[kind].hint }}
          </p>
        </div>
      </button>
    </div>
  </div>
</template>
