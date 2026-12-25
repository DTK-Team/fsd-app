<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { TextEditingState } from "../../composables/useTextEditor";

const props = defineProps<{
  state: TextEditingState;
  /** Trả về false nếu nội dung chưa hợp lệ và ô nhập phải ở lại. */
  commit: (text: string) => boolean;
}>();
const emit = defineEmits<{ (e: "cancel"): void }>();

const IME_KEY_CODE = 229;
const inputRef = ref<HTMLTextAreaElement | null>(null);
let composing = false;
let closed = false;

const frameStyle = computed(() => {
  const { left, top, width, height, scale, rotation } = props.state.layout;
  return {
    left: `${left}px`,
    top: `${top}px`,
    width: `${width * scale}px`,
    height: `${height * scale}px`,
    transform: rotation ? `rotate(${rotation}deg)` : undefined,
  };
});

const inputStyle = computed(() => {
  const { fontSize, scale, fontFamily, fontStyle, color, background, align, wrap } =
    props.state.layout;
  return {
    fontSize: `${fontSize * scale}px`,
    fontFamily,
    fontWeight: fontStyle.includes("bold") ? "700" : "400",
    fontStyle: fontStyle.includes("italic") ? "italic" : "normal",
    color,
    caretColor: color,
    // Ô tự nới có thể lan sang chữ bên cạnh: che bằng màu nền của khối.
    background: props.state.autoWidth ? background : "transparent",
    textAlign: align,
    whiteSpace: wrap ? "pre-wrap" : "pre",
  } as const;
});

/** Nới ô nhập theo nội dung và canh dọc giống chữ trên canvas. */
function fit() {
  const el = inputRef.value;
  if (!el) return;
  const { height, width, scale, fontSize, verticalAlign } = props.state.layout;
  if (props.state.autoWidth) {
    el.style.width = "0";
    el.style.width = `${Math.max(width * scale, el.scrollWidth) + fontSize * scale}px`;
  }
  el.style.height = "0";
  el.style.height = `${el.scrollHeight}px`;
  const free = height * scale - el.scrollHeight;
  const offset = verticalAlign === "middle" ? free / 2 : verticalAlign === "bottom" ? free : 0;
  el.style.top = `${offset}px`;
}

function setComposing(value: boolean) {
  composing = value;
}

function save() {
  const el = inputRef.value;
  if (!el || closed) return;
  closed = props.commit(el.value);
  if (!closed) setTimeout(() => el.focus({ preventScroll: true }));
}

function onKeyDown(e: KeyboardEvent) {
  // Enter/Esc khi bộ gõ đang bỏ dấu là để chốt chữ, không phải lệnh lưu/hủy.
  if (composing || e.isComposing || e.keyCode === IME_KEY_CODE) return;
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    closed = true;
    emit("cancel");
  } else if (e.key === "Tab" || (e.key === "Enter" && !(e.shiftKey && props.state.multiline))) {
    e.preventDefault();
    save();
  }
}

function onOutside(e: Event) {
  if (e.target !== inputRef.value) save();
}

function onBlur() {
  if (document.hasFocus()) save(); // chuyển sang cửa sổ khác thì giữ ô nhập
}

onMounted(() => {
  const el = inputRef.value;
  if (!el) return;
  el.value = props.state.value; // không bind value: gán lại lúc đang gõ sẽ phá chuỗi của bộ gõ
  fit();
  el.focus({ preventScroll: true });
  el.select();
  window.addEventListener("pointerdown", onOutside, true);
  window.addEventListener("wheel", save, { capture: true, passive: true });
  window.addEventListener("resize", save);
});
onBeforeUnmount(() => {
  closed = true;
  window.removeEventListener("pointerdown", onOutside, true);
  window.removeEventListener("wheel", save, true);
  window.removeEventListener("resize", save);
});
</script>

<template>
  <div class="text-editor" :style="frameStyle">
    <textarea
      ref="inputRef"
      class="text-editor-input"
      :style="inputStyle"
      rows="1"
      spellcheck="false"
      aria-label="Sửa nội dung chữ"
      @input="fit"
      @compositionstart="setComposing(true)"
      @compositionend="setComposing(false)"
      @keydown="onKeyDown"
      @blur="onBlur"
    />
  </div>
</template>

<style scoped>
.text-editor {
  position: fixed;
  z-index: 20;
  transform-origin: left top;
  pointer-events: none;
}
.text-editor-input {
  position: absolute;
  left: 0;
  display: block;
  width: 100%;
  margin: 0;
  padding: 0;
  border: 0;
  outline: none; /* chỉ con trỏ nhấp nháy, không vẽ khung quanh chữ */
  line-height: 1;
  resize: none;
  overflow: hidden;
  pointer-events: auto;
}
</style>
