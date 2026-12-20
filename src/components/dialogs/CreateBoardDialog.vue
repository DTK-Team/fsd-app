<script setup lang="ts">
import { ref, watch } from "vue";
import { validateBoardName } from "../../lib/home/boardValidation";

const props = defineProps<{
  open: boolean;
  submitting?: boolean;
  externalError?: string | null;
  placeholder?: string;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "submit", title: string): void;
}>();

const boardName = ref("");
const localError = ref<string | null>(null);

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      boardName.value = "";
      localError.value = null;
    }
  }
);

function handleSubmit() {
  const err = validateBoardName(boardName.value);
  if (err) {
    localError.value = err;
    return;
  }
  localError.value = null;
  emit("submit", boardName.value.trim());
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
    @click.self="emit('close')"
  >
    <div
      class="w-full max-w-md rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] p-5 shadow-lg"
    >
      <h3 class="text-base font-semibold">Tạo trang wireframe mới</h3>
      <p class="mt-1 text-xs text-[var(--text-secondary)]">
        Tên tệp từ 1–100 ký tự, không chứa <code>\ / : * ? " &lt; &gt; |</code>.
      </p>
      <input
        v-model="boardName"
        type="text"
        :placeholder="placeholder ?? 'Ví dụ: Trang đăng nhập v1'"
        class="mt-3 w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
        @input="localError = null"
        @keydown.enter="handleSubmit"
      />
      <p
        v-if="localError || externalError"
        role="alert"
        class="mt-1.5 text-xs text-[var(--danger)]"
      >
        {{ localError || externalError }}
      </p>
      <div class="mt-4 flex justify-end gap-2">
        <button
          type="button"
          class="cursor-pointer rounded-md border border-[var(--border-default)] px-3 py-1.5 text-sm"
          @click="emit('close')"
        >
          Hủy
        </button>
        <button
          type="button"
          :disabled="submitting"
          class="cursor-pointer rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)] disabled:opacity-50"
          @click="handleSubmit"
        >
          {{ submitting ? "Đang tạo..." : "Tạo trang" }}
        </button>
      </div>
    </div>
  </div>
</template>
