<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { AlignCenter, AlignLeft, AlignRight } from "lucide-vue-next";
import type { ShapeNode, ShapeStylePatch, TextAlign } from "@drawteam/contract";
import {
  hasTextSupport,
  MAX_TEXT_LENGTH,
  readSharedValue,
  validatePositiveFontSize,
  validateTextContent,
} from "../../lib/inspector/propertyUtils";
import { COLOR_DEBOUNCE_MS, normalizeHexColor, toColorPickerHex } from "../../lib/format";

const props = defineProps<{
  nodes: ShapeNode[];
  disabled: boolean;
}>();

const emit = defineEmits<{
  (e: "update-text", text: string): void;
  (e: "update-style", patch: ShapeStylePatch): void;
}>();

const FONT_FAMILIES = [
  "Inter",
  "Arial",
  "Georgia",
  "Times New Roman",
  "Courier New",
  "Verdana",
] as const;

const textNodes = computed(() => props.nodes.filter((n) => hasTextSupport(n.kind)));
const sharedText = computed(() => readSharedValue(textNodes.value, (n) => n.text ?? ""));
const sharedFontFamily = computed(() =>
  readSharedValue(textNodes.value, (n) => n.style.fontFamily ?? "Inter")
);
const sharedFontSize = computed(() => readSharedValue(textNodes.value, (n) => n.style.fontSize));
const sharedBold = computed(() =>
  readSharedValue(textNodes.value, (n) => Boolean(n.style.fontBold))
);
const sharedItalic = computed(() =>
  readSharedValue(textNodes.value, (n) => Boolean(n.style.fontItalic))
);
const sharedUnderline = computed(() =>
  readSharedValue(textNodes.value, (n) => Boolean(n.style.textUnderline))
);
const sharedStrike = computed(() =>
  readSharedValue(textNodes.value, (n) => Boolean(n.style.textStrikethrough))
);
const sharedAlign = computed(() =>
  readSharedValue<TextAlign>(
    textNodes.value,
    (n) => n.style.textAlign ?? (n.kind === "button" ? "center" : "left")
  )
);
const sharedWordWrap = computed(() =>
  readSharedValue(textNodes.value, (n) => n.style.wordWrap ?? n.kind === "text")
);
const sharedColor = computed(() =>
  readSharedValue(textNodes.value, (n) => n.style.color ?? "#09090B")
);
const sharedTextBg = computed(() =>
  readSharedValue(textNodes.value, (n) => n.style.textBgColor ?? "")
);
const sharedTextBorder = computed(() =>
  readSharedValue(textNodes.value, (n) => n.style.textBorderColor ?? "")
);

const isBold = computed(() => !sharedBold.value.mixed && sharedBold.value.value);
const isItalic = computed(() => !sharedItalic.value.mixed && sharedItalic.value.value);
const isUnderline = computed(() => !sharedUnderline.value.mixed && sharedUnderline.value.value);
const isStrike = computed(() => !sharedStrike.value.mixed && sharedStrike.value.value);
const isWordWrap = computed(() => !sharedWordWrap.value.mixed && sharedWordWrap.value.value);
const hasTextBg = computed(() => !sharedTextBg.value.mixed && sharedTextBg.value.value !== "");
const hasTextBorder = computed(
  () => !sharedTextBorder.value.mixed && sharedTextBorder.value.value !== ""
);

const textDraft = ref("");
const fontSizeDraft = ref("");
const colorDraft = ref("");
const textError = ref<string | null>(null);
const isComposing = ref(false);

type TextFocusField = "text" | "fontSize" | "color";
const focused = ref<TextFocusField | null>(null);

function syncFromNodes() {
  if (!isComposing.value && focused.value !== "text") {
    textDraft.value = sharedText.value.mixed ? "" : sharedText.value.value;
  }
  if (focused.value !== "fontSize") {
    fontSizeDraft.value = sharedFontSize.value.mixed ? "" : String(sharedFontSize.value.value);
  }
  if (focused.value !== "color") {
    colorDraft.value = sharedColor.value.mixed ? "" : sharedColor.value.value;
  }
}

watch([sharedText, sharedFontSize, sharedColor], syncFromNodes, {
  immediate: true,
  deep: true,
});

let colorTimer: ReturnType<typeof setTimeout> | null = null;
function clearPendingColorTimer() {
  if (colorTimer) {
    clearTimeout(colorTimer);
    colorTimer = null;
  }
}

function emitDebouncedColor(patch: ShapeStylePatch) {
  clearPendingColorTimer();
  colorTimer = setTimeout(() => {
    colorTimer = null;
    emit("update-style", patch);
  }, COLOR_DEBOUNCE_MS);
}

onBeforeUnmount(clearPendingColorTimer);

function emitTextIfValid(value: string) {
  const err = validateTextContent(value);
  if (err) {
    textError.value = err;
    return;
  }
  textError.value = null;
  emit("update-text", value);
}

function handleTextInput(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLTextAreaElement).value;
  textDraft.value = value;
  // Bảo toàn bộ gõ tiếng Việt (Telex / VNI) trong quá trình composition.
  if (isComposing.value) return;
  emitTextIfValid(value);
}

function handleCompositionEnd(e: CompositionEvent) {
  isComposing.value = false;
  if (props.disabled) return;
  const value = (e.target as HTMLTextAreaElement).value;
  textDraft.value = value;
  emitTextIfValid(value);
}

function handleFontFamily(e: Event) {
  if (props.disabled) return;
  emit("update-style", { fontFamily: (e.target as HTMLSelectElement).value });
}

function commitFontSize() {
  focused.value = null;
  if (props.disabled) return;
  if (!fontSizeDraft.value.trim() && sharedFontSize.value.mixed) return;
  const res = validatePositiveFontSize(fontSizeDraft.value);
  if (!res.ok) {
    textError.value = res.error;
    syncFromNodes();
    return;
  }
  textError.value = null;
  emit("update-style", { fontSize: res.value });
}

function handleColorPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  colorDraft.value = value;
  emitDebouncedColor({ color: value });
}

function commitColorHex() {
  focused.value = null;
  if (props.disabled) return;
  clearPendingColorTimer();
  const trimmed = colorDraft.value.trim();
  if (!trimmed) {
    syncFromNodes();
    return;
  }
  const normalized = normalizeHexColor(trimmed);
  if (!normalized) {
    textError.value = "Mã màu không hợp lệ (vd: #09090B).";
    syncFromNodes();
    return;
  }
  textError.value = null;
  colorDraft.value = normalized;
  emit("update-style", { color: normalized });
}

function toggleTextBg(checked: boolean) {
  if (props.disabled) return;
  clearPendingColorTimer();
  emit("update-style", { textBgColor: checked ? "#FEF8E5" : null });
}

function handleTextBgPicker(e: Event) {
  if (props.disabled) return;
  emitDebouncedColor({ textBgColor: (e.target as HTMLInputElement).value.toUpperCase() });
}

function toggleTextBorder(checked: boolean) {
  if (props.disabled) return;
  clearPendingColorTimer();
  emit("update-style", { textBorderColor: checked ? "#2563EB" : null });
}

function handleTextBorderPicker(e: Event) {
  if (props.disabled) return;
  emitDebouncedColor({ textBorderColor: (e.target as HTMLInputElement).value.toUpperCase() });
}
</script>

<template>
  <div
    v-if="textNodes.length === 0"
    class="p-4 text-xs leading-relaxed text-[var(--text-secondary)]"
  >
    Khối hiện tại không có thuộc tính văn bản. Chọn <strong>Văn bản</strong>,
    <strong>Nút bấm</strong>, <strong>Ô nhập liệu</strong> hoặc <strong>Thanh điều hướng</strong>
    để chỉnh sửa.
  </div>

  <div v-else class="divide-y divide-[var(--border-default)]">
    <!-- NỘI DUNG VĂN BẢN -->
    <section class="space-y-2 p-3.5">
      <div class="flex items-center justify-between">
        <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
          Nội dung văn bản
        </h3>
        <span class="text-[10px] text-[var(--text-secondary)] tabular-nums">
          {{ textDraft.length }}/{{ MAX_TEXT_LENGTH }}
        </span>
      </div>
      <textarea
        :value="textDraft"
        rows="3"
        :disabled="disabled"
        :placeholder="sharedText.mixed ? 'Mixed' : 'Nhập nội dung chữ...'"
        class="w-full resize-none rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs outline-none focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-60"
        @focus="focused = 'text'"
        @blur="focused = null"
        @compositionstart="isComposing = true"
        @compositionend="handleCompositionEnd"
        @input="handleTextInput"
      />
      <p v-if="textError" role="alert" class="text-xs text-[var(--danger)]">
        {{ textError }}
      </p>
    </section>

    <!-- FONT -->
    <section class="space-y-2.5 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Font
      </h3>
      <div class="grid grid-cols-3 gap-2">
        <select
          :disabled="disabled"
          :value="sharedFontFamily.mixed ? 'Inter' : sharedFontFamily.value"
          class="col-span-2 h-8 cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs outline-none focus:border-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-60"
          @change="handleFontFamily"
        >
          <option v-for="font in FONT_FAMILIES" :key="font" :value="font">
            {{ font }}
          </option>
        </select>
        <label
          class="flex h-8 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="fontSizeDraft"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="sharedFontSize.mixed ? 'Mixed' : '14'"
            class="w-full min-w-0 bg-transparent text-xs tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'fontSize'"
            @blur="commitFontSize"
            @keydown.enter="commitFontSize"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">pt</span>
        </label>
      </div>

      <!-- B / I / U / S -->
      <div class="grid grid-cols-4 gap-1.5">
        <button
          type="button"
          title="In đậm (Bold)"
          :aria-pressed="isBold"
          :disabled="disabled"
          class="h-7 cursor-pointer rounded border text-xs font-bold transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isBold
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { fontBold: !isBold })"
        >
          B
        </button>
        <button
          type="button"
          title="In nghiêng (Italic)"
          :aria-pressed="isItalic"
          :disabled="disabled"
          class="h-7 cursor-pointer rounded border text-xs italic transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isItalic
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { fontItalic: !isItalic })"
        >
          I
        </button>
        <button
          type="button"
          title="Gạch chân (Underline)"
          :aria-pressed="isUnderline"
          :disabled="disabled"
          class="h-7 cursor-pointer rounded border text-xs underline transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isUnderline
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { textUnderline: !isUnderline })"
        >
          U
        </button>
        <button
          type="button"
          title="Gạch ngang (Strikethrough)"
          :aria-pressed="isStrike"
          :disabled="disabled"
          class="h-7 cursor-pointer rounded border text-xs line-through transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isStrike
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { textStrikethrough: !isStrike })"
        >
          S
        </button>
      </div>
    </section>

    <!-- CĂN LỀ & NGẮT DÒNG -->
    <section class="space-y-2.5 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Căn lề &amp; Ngắt dòng
      </h3>
      <div class="grid grid-cols-3 gap-1.5">
        <button
          type="button"
          title="Căn trái"
          :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'left'"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center rounded border transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            !sharedAlign.mixed && sharedAlign.value === 'left'
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { textAlign: 'left' })"
        >
          <AlignLeft class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Căn giữa"
          :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'center'"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center rounded border transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            !sharedAlign.mixed && sharedAlign.value === 'center'
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { textAlign: 'center' })"
        >
          <AlignCenter class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          title="Căn phải"
          :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'right'"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center rounded border transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            !sharedAlign.mixed && sharedAlign.value === 'right'
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-app)]'
          "
          @click="emit('update-style', { textAlign: 'right' })"
        >
          <AlignRight class="h-3.5 w-3.5" />
        </button>
      </div>
      <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs">
        <input
          type="checkbox"
          :checked="isWordWrap"
          :disabled="disabled"
          class="accent-[var(--accent-primary)]"
          @change="emit('update-style', { wordWrap: ($event.target as HTMLInputElement).checked })"
        />
        <span>Word Wrap (Tự xuống dòng)</span>
      </label>
    </section>

    <!-- MÀU SẮC CHỮ -->
    <section class="space-y-2.5 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Màu sắc chữ
      </h3>

      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-medium">Font Color</span>
        <div class="flex items-center gap-1.5">
          <input
            type="color"
            :disabled="disabled"
            :value="toColorPickerHex(colorDraft, '#09090B')"
            class="h-7 w-8 shrink-0 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
            @input="handleColorPicker"
          />
          <input
            v-model="colorDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedColor.mixed ? 'Mixed' : '#09090B'"
            class="h-7 w-24 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-mono outline-none focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-60"
            @focus="focused = 'color'"
            @blur="commitColorHex"
            @keydown.enter="commitColorHex"
          />
        </div>
      </div>

      <div class="flex items-center justify-between text-xs">
        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="hasTextBg"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleTextBg(($event.target as HTMLInputElement).checked)"
          />
          <span>Background Color</span>
        </label>
        <input
          type="color"
          :disabled="disabled"
          :value="toColorPickerHex(sharedTextBg.mixed ? '#FEF8E5' : sharedTextBg.value, '#FEF8E5')"
          class="h-7 w-8 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
          @input="handleTextBgPicker"
        />
      </div>

      <div class="flex items-center justify-between text-xs">
        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="hasTextBorder"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleTextBorder(($event.target as HTMLInputElement).checked)"
          />
          <span>Border Color</span>
        </label>
        <input
          type="color"
          :disabled="disabled"
          :value="
            toColorPickerHex(sharedTextBorder.mixed ? '#2563EB' : sharedTextBorder.value, '#2563EB')
          "
          class="h-7 w-8 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
          @input="handleTextBorderPicker"
        />
      </div>
    </section>
  </div>
</template>
