<script setup lang="ts">
import { onMounted, ref } from "vue";

const props = defineProps<{
  value: string;
  label: string;
  left: number;
  top: number;
  width: number;
  height: number;
  fontSize: number;
}>();
const emit = defineEmits<{ preview: [value: string]; save: [value: string]; cancel: [] }>();

const draft = ref(props.value);
const input = ref<HTMLInputElement>();
let isDone = false;

function finish(save: boolean) {
  if (isDone) return;
  isDone = true;
  if (save) emit("save", draft.value.trim().normalize("NFC"));
  else emit("cancel");
}

// Đang gõ tiếng Việt thì Enter là chốt chữ, chưa phải lưu.
function onEnter(event: KeyboardEvent) {
  if (!event.isComposing) finish(true);
}

onMounted(() => {
  input.value?.focus();
  input.value?.select();
});
</script>

<template>
  <input
    ref="input"
    v-model="draft"
    :aria-label="label"
    maxlength="80"
    class="absolute z-40 box-border rounded border border-[var(--accent-primary)] bg-white px-1 text-black outline-none"
    :style="{
      left: `${left}px`,
      top: `${top}px`,
      width: `${width}px`,
      height: `${height}px`,
      fontSize: `${fontSize}px`,
    }"
    @input="emit('preview', draft)"
    @blur="finish(true)"
    @keydown.stop
    @keydown.enter.prevent="onEnter"
    @keydown.esc="finish(false)"
    @wheel.stop
    @dblclick.stop
  />
</template>
