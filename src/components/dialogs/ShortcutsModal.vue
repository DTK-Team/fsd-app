<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import { X } from "lucide-vue-next";

interface ShortcutRow {
  label: string;
  keys: string;
}

const FSD_SHORTCUTS: readonly ShortcutRow[] = [
  { label: "Tạo board mới", keys: "Ctrl+N" },
  { label: "Mở file .fsd", keys: "Ctrl+O" },
  { label: "Lưu file / Lưu như mới", keys: "Ctrl+S / Ctrl+Shift+S" },
  { label: "Xuất file (Export)", keys: "Ctrl+E" },
  { label: "Đóng board", keys: "Ctrl+W" },
  { label: "Tìm kiếm nhanh", keys: "Ctrl+K" },
  { label: "Chọn tất cả khối", keys: "Ctrl+A" },
  { label: "Sao chép / Dán khối", keys: "Ctrl+C / Ctrl+V" },
  { label: "Nhân bản (Duplicate)", keys: "Ctrl+D" },
  { label: "Gom nhóm / Tách nhóm", keys: "Ctrl+G / Ctrl+Shift+G" },
  { label: "Khóa / Mở khóa", keys: "Ctrl+Shift+L" },
  { label: "Đưa lên / Đẩy xuống lớp", keys: "Ctrl+] / Ctrl+[" },
  { label: "Xóa khối đang chọn", keys: "Delete / Backspace" },
  { label: "Xem bảng phím tắt", keys: "Ctrl+/" },
];

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

function handleKeydown(e: KeyboardEvent) {
  if (!props.open || e.key !== "Escape") return;
  e.preventDefault();
  e.stopPropagation();
  emit("close");
}

onMounted(() => window.addEventListener("keydown", handleKeydown, true));
onBeforeUnmount(() => window.removeEventListener("keydown", handleKeydown, true));
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/25 p-4"
      @click.self="emit('close')"
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="shortcuts-modal-title"
        class="w-full max-w-[440px] rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-5 text-[var(--text-primary)] shadow-[0_20px_48px_-12px_rgba(9,9,11,0.2)]"
      >
        <div class="flex items-center justify-between border-b border-[var(--border-default)] pb-3">
          <h2 id="shortcuts-modal-title" class="text-[15px] font-bold tracking-[-0.01em]">
            Phím tắt FSD Desktop
          </h2>
          <button
            type="button"
            aria-label="Đóng"
            class="-mr-1 inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <ul class="mt-3 max-h-[65vh] space-y-2.5 overflow-y-auto pr-0.5">
          <li
            v-for="item in FSD_SHORTCUTS"
            :key="item.label"
            class="flex items-center justify-between gap-4 text-[13px]"
          >
            <span class="text-[var(--text-primary)]">{{ item.label }}</span>
            <kbd
              class="shrink-0 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0.5 font-mono text-[11.5px] font-medium text-[var(--text-secondary)]"
            >
              {{ item.keys }}
            </kbd>
          </li>
        </ul>
      </div>
    </div>
  </Teleport>
</template>
