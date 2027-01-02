<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  ArrowDownToLine,
  ArrowUpToLine,
  FoldVertical,
} from "lucide-vue-next";
import type { ShapeNode, ShapeStylePatch, TextAlign, VerticalAlign } from "@fsd/contract";
import {
  hasTextSupport,
  MAX_TEXT_LENGTH,
  readSharedValue,
  validatePositiveFontSize,
  validateTextContent,
} from "../../lib/inspector/propertyUtils";
import { COLOR_DEBOUNCE_MS, normalizeHexColor, toColorPickerHex } from "../../lib/format";
import FlatSelect, { type FlatSelectOption } from "../ui/FlatSelect.vue";
import NumericStepper from "../ui/NumericStepper.vue";
import { useLocale } from "../../composables/useLocale";

const { t } = useLocale();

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
  "Be Vietnam Pro",
  "Roboto",
  "Plus Jakarta Sans",
  "Merriweather",
  "JetBrains Mono",
  "Patrick Hand",
  "Arial",
  "Georgia",
  "Times New Roman",
  "Courier New",
  "Verdana",
] as const;

const FONT_FAMILY_OPTIONS: readonly FlatSelectOption[] = FONT_FAMILIES.map((family) => ({
  value: family,
  label: family,
}));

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
const sharedVerticalAlign = computed(() =>
  readSharedValue<VerticalAlign>(
    textNodes.value,
    (n) => n.style.verticalAlign ?? (n.kind === "text" ? "top" : "middle")
  )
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
const hasTextBg = computed(() => !sharedTextBg.value.mixed && sharedTextBg.value.value !== "");
const hasTextBorder = computed(
  () => !sharedTextBorder.value.mixed && sharedTextBorder.value.value !== ""
);

const textDraft = ref("");
const fontSizeDraft = ref("");
const colorDraft = ref("");
const textBgDraft = ref("");
const textBorderDraft = ref("");
const textError = ref<string | null>(null);
const colorError = ref<{ field: "color" | "textBg" | "textBorder"; message: string } | null>(null);
const isComposing = ref(false);

function clearColorError(field?: "color" | "textBg" | "textBorder") {
  if (!field || colorError.value?.field === field) {
    colorError.value = null;
  }
}

type TextFocusField = "text" | "fontSize" | "color" | "textBg" | "textBorder";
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
  if (focused.value !== "textBg") {
    textBgDraft.value = sharedTextBg.value.mixed ? "" : sharedTextBg.value.value;
  }
  if (focused.value !== "textBorder") {
    textBorderDraft.value = sharedTextBorder.value.mixed ? "" : sharedTextBorder.value.value;
  }
}

watch([sharedText, sharedFontSize, sharedColor, sharedTextBg, sharedTextBorder], syncFromNodes, {
  immediate: true,
  deep: true,
});

const TEXT_DEBOUNCE_MS = 80;
let textTimer: ReturnType<typeof setTimeout> | null = null;
let pendingTextValue: string | null = null;

function clearPendingTextTimer() {
  if (textTimer) {
    clearTimeout(textTimer);
    textTimer = null;
  }
}

function flushPendingText() {
  clearPendingTextTimer();
  if (pendingTextValue === null || props.disabled) {
    pendingTextValue = null;
    return;
  }
  const value = pendingTextValue;
  pendingTextValue = null;
  emit("update-text", value);
}

function scheduleTextEmit(value: string) {
  pendingTextValue = value;
  clearPendingTextTimer();
  textTimer = setTimeout(() => {
    textTimer = null;
    flushPendingText();
  }, TEXT_DEBOUNCE_MS);
}

const selectedNodeIdsKey = computed(() => textNodes.value.map((n) => n.id).join("|"));
watch(selectedNodeIdsKey, (next, prev) => {
  if (prev && next !== prev) {
    pendingTextValue = null;
    clearPendingTextTimer();
    colorError.value = null;
    textError.value = null;
  }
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

onBeforeUnmount(() => {
  clearPendingColorTimer();
  flushPendingText();
});

function applyTextValue(el: HTMLTextAreaElement, raw: string, immediate: boolean) {
  let value = raw;
  if (value.length > MAX_TEXT_LENGTH) {
    value = value.slice(0, MAX_TEXT_LENGTH);
    el.value = value;
  }
  textDraft.value = value;
  const err = validateTextContent(value);
  if (err) {
    textError.value = err;
    pendingTextValue = null;
    clearPendingTextTimer();
    return;
  }
  textError.value = null;
  if (immediate) {
    pendingTextValue = value;
    flushPendingText();
  } else {
    scheduleTextEmit(value);
  }
}

function handleTextInput(e: Event) {
  const el = e.target as HTMLTextAreaElement;
  if (isComposing.value) {
    textDraft.value = el.value;
    return;
  }
  if (props.disabled) return;
  applyTextValue(el, el.value, false);
}

function handleTextBlur() {
  focused.value = null;
  flushPendingText();
}

function handleCompositionEnd(e: CompositionEvent) {
  isComposing.value = false;
  if (props.disabled) return;
  const el = e.target as HTMLTextAreaElement;
  applyTextValue(el, el.value, true);
}

function handleFontFamily(value: string) {
  if (props.disabled) return;
  emit("update-style", { fontFamily: value });
}

function commitFontSize() {
  focused.value = null;
  if (props.disabled) return;
  if (fontSizeDraft.value.trim() === "" && sharedFontSize.value.mixed) return;
  const result = validatePositiveFontSize(fontSizeDraft.value);
  if (!result.ok) {
    textError.value = result.error;
    syncFromNodes();
    return;
  }
  textError.value = null;
  fontSizeDraft.value = String(result.value);
  emit("update-style", { fontSize: result.value });
}

function stepFontSize(dir: 1 | -1) {
  if (props.disabled) return;
  const current = sharedFontSize.value.mixed ? 14 : sharedFontSize.value.value;
  const next = Math.max(1, Math.round(current + dir));
  fontSizeDraft.value = String(next);
  textError.value = null;
  emit("update-style", { fontSize: next });
}

function handleColorPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  colorDraft.value = value;
  textError.value = null;
  clearColorError("color");
  emitDebouncedColor({ color: value });
}

function commitColorHex() {
  focused.value = null;
  if (props.disabled) return;
  if (colorDraft.value.trim() === "" && sharedColor.value.mixed) {
    clearColorError("color");
    return;
  }
  const hex = normalizeHexColor(colorDraft.value);
  if (!hex) {
    colorError.value = { field: "color", message: t("props.invalidHex") };
    syncFromNodes();
    return;
  }
  textError.value = null;
  clearColorError("color");
  colorDraft.value = hex;
  emit("update-style", { color: hex });
}

function toggleTextBg() {
  if (props.disabled) return;
  textError.value = null;
  clearColorError("textBg");
  if (hasTextBg.value) {
    textBgDraft.value = "";
    emit("update-style", { textBgColor: null });
  } else {
    const next = normalizeHexColor(textBgDraft.value) ?? "#FEF8E5";
    textBgDraft.value = next;
    emit("update-style", { textBgColor: next });
  }
}

function handleTextBgPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  textBgDraft.value = value;
  textError.value = null;
  clearColorError("textBg");
  emitDebouncedColor({ textBgColor: value });
}

function commitTextBgHex() {
  focused.value = null;
  if (props.disabled) return;
  const trimmed = textBgDraft.value.trim();
  if (!trimmed) {
    clearColorError("textBg");
    if (sharedTextBg.value.mixed) return;
    emit("update-style", { textBgColor: null });
    return;
  }
  const hex = normalizeHexColor(trimmed);
  if (!hex) {
    colorError.value = { field: "textBg", message: t("props.invalidHex") };
    syncFromNodes();
    return;
  }
  textError.value = null;
  clearColorError("textBg");
  textBgDraft.value = hex;
  emit("update-style", { textBgColor: hex });
}

function toggleTextBorder() {
  if (props.disabled) return;
  textError.value = null;
  clearColorError("textBorder");
  if (hasTextBorder.value) {
    textBorderDraft.value = "";
    emit("update-style", { textBorderColor: null });
  } else {
    const next = normalizeHexColor(textBorderDraft.value) ?? "#2563EB";
    textBorderDraft.value = next;
    emit("update-style", { textBorderColor: next });
  }
}

function handleTextBorderPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  textBorderDraft.value = value;
  textError.value = null;
  clearColorError("textBorder");
  emitDebouncedColor({ textBorderColor: value });
}

function commitTextBorderHex() {
  focused.value = null;
  if (props.disabled) return;
  const trimmed = textBorderDraft.value.trim();
  if (!trimmed) {
    clearColorError("textBorder");
    if (sharedTextBorder.value.mixed) return;
    emit("update-style", { textBorderColor: null });
    return;
  }
  const hex = normalizeHexColor(trimmed);
  if (!hex) {
    colorError.value = { field: "textBorder", message: t("props.invalidHex") };
    syncFromNodes();
    return;
  }
  textError.value = null;
  clearColorError("textBorder");
  textBorderDraft.value = hex;
  emit("update-style", { textBorderColor: hex });
}
</script>

<template>
  <div
    v-if="textNodes.length === 0"
    class="px-4 py-8 text-center text-[11px] leading-relaxed text-[var(--text-secondary)]"
  >
    {{ t("props.noText") }}
  </div>

  <div v-else class="divide-y divide-[var(--border-default)]">
    <!-- Content -->
    <section class="space-y-2 px-3.5 py-3">
      <div class="flex items-center justify-between">
        <span class="text-[11px] font-medium text-[var(--text-secondary)]">{{
          t("props.content")
        }}</span>
        <span class="text-[10px] text-[var(--text-secondary)] tabular-nums">
          {{ textDraft.length }}/{{ MAX_TEXT_LENGTH }}
        </span>
      </div>
      <textarea
        :value="textDraft"
        rows="2"
        :maxlength="isComposing ? undefined : MAX_TEXT_LENGTH"
        :disabled="disabled"
        :placeholder="sharedText.mixed ? 'Mixed' : t('props.contentPlaceholder')"
        class="w-full resize-none rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs outline-none transition hover:border-[var(--border-strong)] focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-55"
        @focus="focused = 'text'"
        @blur="handleTextBlur"
        @compositionstart="isComposing = true"
        @compositionend="handleCompositionEnd"
        @input="handleTextInput"
      />
      <p v-if="textError" role="alert" class="text-[11px] text-[var(--danger)]">
        {{ textError }}
      </p>
    </section>

    <!-- Typography -->
    <section class="space-y-2.5 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">{{
        t("props.typography")
      }}</span>

      <div class="grid grid-cols-3 gap-1.5">
        <div class="col-span-2">
          <FlatSelect
            :model-value="sharedFontFamily.mixed ? 'Inter' : sharedFontFamily.value"
            :options="FONT_FAMILY_OPTIONS"
            :disabled="disabled"
            size="xs"
            aria-label="Font family"
            @change="handleFontFamily"
          />
        </div>
        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="fontSizeDraft"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="sharedFontSize.mixed ? '—' : '14'"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'fontSize'"
            @blur="commitFontSize"
            @keydown.enter="commitFontSize"
            @keydown.up.prevent="stepFontSize(1)"
            @keydown.down.prevent="stepFontSize(-1)"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">pt</span>
          <NumericStepper :disabled="disabled" @step="stepFontSize" />
        </label>
      </div>

      <!-- B / I / U / S segmented -->
      <div
        class="grid grid-cols-4 gap-0.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5"
      >
        <button
          type="button"
          title="Bold"
          :aria-pressed="isBold"
          :disabled="disabled"
          class="h-6 cursor-pointer rounded text-xs font-bold transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isBold
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update-style', { fontBold: !isBold })"
        >
          B
        </button>
        <button
          type="button"
          title="Italic"
          :aria-pressed="isItalic"
          :disabled="disabled"
          class="h-6 cursor-pointer rounded text-xs italic transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isItalic
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update-style', { fontItalic: !isItalic })"
        >
          I
        </button>
        <button
          type="button"
          title="Underline"
          :aria-pressed="isUnderline"
          :disabled="disabled"
          class="h-6 cursor-pointer rounded text-xs underline transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isUnderline
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update-style', { textUnderline: !isUnderline })"
        >
          U
        </button>
        <button
          type="button"
          title="Strikethrough"
          :aria-pressed="isStrike"
          :disabled="disabled"
          class="h-6 cursor-pointer rounded text-xs line-through transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isStrike
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update-style', { textStrikethrough: !isStrike })"
        >
          S
        </button>
      </div>

      <!-- Horizontal & Vertical alignment -->
      <div class="grid grid-cols-2 gap-1.5">
        <div
          class="grid grid-cols-3 gap-0.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5"
        >
          <button
            type="button"
            title="Align left"
            :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'left'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedAlign.mixed && sharedAlign.value === 'left'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { textAlign: 'left' })"
          >
            <AlignLeft class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Align center"
            :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'center'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedAlign.mixed && sharedAlign.value === 'center'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { textAlign: 'center' })"
          >
            <AlignCenter class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Align right"
            :aria-pressed="!sharedAlign.mixed && sharedAlign.value === 'right'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedAlign.mixed && sharedAlign.value === 'right'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { textAlign: 'right' })"
          >
            <AlignRight class="h-3.5 w-3.5" />
          </button>
        </div>

        <div
          class="grid grid-cols-3 gap-0.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5"
        >
          <button
            type="button"
            title="Align top"
            :aria-pressed="!sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'top'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'top'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { verticalAlign: 'top' })"
          >
            <ArrowUpToLine class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Align middle"
            :aria-pressed="!sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'middle'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'middle'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { verticalAlign: 'middle' })"
          >
            <FoldVertical class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Align bottom"
            :aria-pressed="!sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'bottom'"
            :disabled="disabled"
            class="inline-flex h-6 cursor-pointer items-center justify-center rounded transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="
              !sharedVerticalAlign.mixed && sharedVerticalAlign.value === 'bottom'
                ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs ring-1 ring-black/5'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="emit('update-style', { verticalAlign: 'bottom' })"
          >
            <ArrowDownToLine class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </section>

    <!-- Colors -->
    <section class="space-y-2.5 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">{{
        t("props.colors")
      }}</span>

      <!-- Font Color -->
      <div class="grid grid-cols-2 items-center gap-1.5">
        <span class="text-[11px] text-[var(--text-primary)]">{{ t("props.fontColor") }}</span>
        <div
          class="flex h-7 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
          :class="
            colorError?.field === 'color'
              ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
              : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]'
          "
        >
          <label
            class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
            :style="{ backgroundColor: toColorPickerHex(colorDraft, '#09090B') }"
          >
            <input
              type="color"
              :disabled="disabled"
              :value="toColorPickerHex(colorDraft, '#09090B')"
              class="sr-only"
              @input="handleColorPicker"
            />
          </label>
          <input
            v-model="colorDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedColor.mixed ? 'Mixed' : '#09090B'"
            :aria-invalid="colorError?.field === 'color'"
            class="w-full min-w-0 bg-transparent font-mono text-[11px] outline-none disabled:cursor-not-allowed"
            @focus="focused = 'color'"
            @input="clearColorError('color')"
            @blur="commitColorHex"
            @keydown.enter="commitColorHex"
          />
        </div>
      </div>

      <!-- Background & Border (text bounding box) in 2 columns -->
      <div class="space-y-2 pt-0.5">
        <div class="grid grid-cols-2 gap-3">
          <div class="flex items-center justify-between gap-1.5">
            <span class="text-[11px] text-[var(--text-secondary)]">{{ t("props.textBg") }}</span>
            <button
              type="button"
              role="switch"
              aria-label="Toggle text background"
              :aria-checked="hasTextBg"
              :disabled="disabled"
              class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
              :class="hasTextBg ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
              @click="toggleTextBg"
            >
              <span
                class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
                :class="hasTextBg ? 'translate-x-3.5' : 'translate-x-0.5'"
              />
            </button>
          </div>

          <div class="flex items-center justify-between gap-1.5">
            <span class="text-[11px] text-[var(--text-secondary)]">{{
              t("props.textBorder")
            }}</span>
            <button
              type="button"
              role="switch"
              aria-label="Toggle text border"
              :aria-checked="hasTextBorder"
              :disabled="disabled"
              class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
              :class="hasTextBorder ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
              @click="toggleTextBorder"
            >
              <span
                class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
                :class="hasTextBorder ? 'translate-x-3.5' : 'translate-x-0.5'"
              />
            </button>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-1.5">
          <div
            class="flex h-7 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
            :class="[
              colorError?.field === 'textBg'
                ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
                : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]',
              disabled || (!hasTextBg && !sharedTextBg.mixed) ? 'opacity-55' : '',
            ]"
          >
            <label
              class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
              :style="{ backgroundColor: toColorPickerHex(textBgDraft, '#FEF8E5') }"
            >
              <input
                type="color"
                :disabled="disabled"
                :value="toColorPickerHex(textBgDraft, '#FEF8E5')"
                class="sr-only"
                @input="handleTextBgPicker"
              />
            </label>
            <input
              v-model="textBgDraft"
              type="text"
              :disabled="disabled"
              :placeholder="sharedTextBg.mixed ? 'Mixed' : '#FEF8E5'"
              :aria-invalid="colorError?.field === 'textBg'"
              class="w-full min-w-0 bg-transparent font-mono text-[11px] outline-none disabled:cursor-not-allowed"
              @focus="focused = 'textBg'"
              @input="clearColorError('textBg')"
              @blur="commitTextBgHex"
              @keydown.enter="commitTextBgHex"
            />
          </div>

          <div
            class="flex h-7 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
            :class="[
              colorError?.field === 'textBorder'
                ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
                : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]',
              disabled || (!hasTextBorder && !sharedTextBorder.mixed) ? 'opacity-55' : '',
            ]"
          >
            <label
              class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
              :style="{ backgroundColor: toColorPickerHex(textBorderDraft, '#2563EB') }"
            >
              <input
                type="color"
                :disabled="disabled"
                :value="toColorPickerHex(textBorderDraft, '#2563EB')"
                class="sr-only"
                @input="handleTextBorderPicker"
              />
            </label>
            <input
              v-model="textBorderDraft"
              type="text"
              :disabled="disabled"
              :placeholder="sharedTextBorder.mixed ? 'Mixed' : '#2563EB'"
              :aria-invalid="colorError?.field === 'textBorder'"
              class="w-full min-w-0 bg-transparent font-mono text-[11px] outline-none disabled:cursor-not-allowed"
              @focus="focused = 'textBorder'"
              @input="clearColorError('textBorder')"
              @blur="commitTextBorderHex"
              @keydown.enter="commitTextBorderHex"
            />
          </div>
        </div>
      </div>

      <p v-if="colorError" role="alert" class="text-[11px] text-[var(--danger)]">
        {{ colorError.message }}
      </p>
    </section>
  </div>
</template>
