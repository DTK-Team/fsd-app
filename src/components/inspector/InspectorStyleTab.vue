<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { ChevronDown, ChevronRight, Copy, ClipboardPaste, Download } from "lucide-vue-next";
import { toast } from "vue-sonner";
import type {
  GradientDirection,
  ShapeNode,
  ShapeStylePatch,
  StrokeStyle,
} from "@drawteam/contract";
import {
  FILL_PRESETS,
  hasTextSupport,
  MAX_TEXT_LENGTH,
  readSharedValue,
  validateNonNegative,
  validateOpacityPercent,
  validateTextContent,
} from "../../lib/inspector/propertyUtils";
import { COLOR_DEBOUNCE_MS, normalizeHexColor, toColorPickerHex } from "../../lib/format";
import { useStyleClipboard } from "../../composables/useStyleClipboard";

const props = defineProps<{
  nodes: ShapeNode[];
  disabled: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{
  (e: "update-style", patch: ShapeStylePatch): void;
  (e: "update-text", text: string): void;
  (e: "set-locked", locked: boolean): void;
}>();

const DEFAULT_ROUNDED_RADIUS = 8;
const { copiedStyle, copyStyle } = useStyleClipboard();

const sharedFill = computed(() => readSharedValue(props.nodes, (n) => n.style.fill ?? ""));
const sharedStroke = computed(() => readSharedValue(props.nodes, (n) => n.style.stroke ?? ""));
const sharedStrokeWidth = computed(() => readSharedValue(props.nodes, (n) => n.style.strokeWidth));
const sharedRadius = computed(() => readSharedValue(props.nodes, (n) => n.style.borderRadius));
const sharedOpacityPct = computed(() =>
  readSharedValue(props.nodes, (n) => Math.round(n.style.opacity * 100))
);
const sharedLocked = computed(() => readSharedValue(props.nodes, (n) => n.locked));
const sharedGradientEnabled = computed(() =>
  readSharedValue(props.nodes, (n) => Boolean(n.style.gradientEnabled))
);
const sharedGradientDirection = computed(() =>
  readSharedValue<GradientDirection>(props.nodes, (n) => n.style.gradientDirection ?? "south")
);
const sharedGradientColor = computed(() =>
  readSharedValue(props.nodes, (n) => n.style.gradientColor ?? "#E4E4E7")
);
const sharedStrokeStyle = computed(() =>
  readSharedValue<StrokeStyle>(props.nodes, (n) => n.style.strokeStyle ?? "solid")
);
const sharedShadow = computed(() => readSharedValue(props.nodes, (n) => Boolean(n.style.shadow)));
const sharedSketch = computed(() => readSharedValue(props.nodes, (n) => Boolean(n.style.sketch)));

const fillEnabled = computed(() => !sharedFill.value.mixed && sharedFill.value.value !== "");
const gradientEnabled = computed(
  () => !sharedGradientEnabled.value.mixed && sharedGradientEnabled.value.value
);
const lineEnabled = computed(
  () => !sharedStrokeWidth.value.mixed && sharedStrokeWidth.value.value > 0
);
const roundedEnabled = computed(() => !sharedRadius.value.mixed && sharedRadius.value.value > 0);
const shadowEnabled = computed(() => !sharedShadow.value.mixed && sharedShadow.value.value);
const sketchEnabled = computed(() => !sharedSketch.value.mixed && sharedSketch.value.value);

const textNodes = computed(() => props.nodes.filter((n) => hasTextSupport(n.kind)));
const sharedText = computed(() => readSharedValue(textNodes.value, (n) => n.text ?? ""));
const kindHeader = computed(() => {
  if (props.nodes.length === 0) return "";
  const firstKind = props.nodes[0].kind;
  const sameKind = props.nodes.every((n) => n.kind === firstKind);
  return sameKind ? firstKind.toUpperCase() : "NHIỀU KHỐI";
});

const fillDraft = ref("");
const strokeDraft = ref("");
const strokeWidthDraft = ref("");
const radiusDraft = ref("");
const opacityDraft = ref("");
const quickTextDraft = ref("");
const styleError = ref<string | null>(null);
const propsSectionOpen = ref(true);
const isComposing = ref(false);

type StyleFocusField = "fill" | "stroke" | "strokeWidth" | "radius" | "opacity" | "quickText";
const focused = ref<StyleFocusField | null>(null);

function syncDrafts() {
  if (focused.value !== "fill") {
    fillDraft.value = sharedFill.value.mixed ? "" : sharedFill.value.value;
  }
  if (focused.value !== "stroke") {
    strokeDraft.value = sharedStroke.value.mixed ? "" : sharedStroke.value.value;
  }
  if (focused.value !== "strokeWidth") {
    strokeWidthDraft.value = sharedStrokeWidth.value.mixed
      ? ""
      : String(sharedStrokeWidth.value.value);
  }
  if (focused.value !== "radius") {
    radiusDraft.value = sharedRadius.value.mixed ? "" : String(sharedRadius.value.value);
  }
  if (focused.value !== "opacity") {
    opacityDraft.value = sharedOpacityPct.value.mixed ? "" : String(sharedOpacityPct.value.value);
  }
  if (!isComposing.value && focused.value !== "quickText") {
    quickTextDraft.value = sharedText.value.mixed ? "" : sharedText.value.value;
  }
}

watch(
  [sharedFill, sharedStroke, sharedStrokeWidth, sharedRadius, sharedOpacityPct, sharedText],
  syncDrafts,
  { immediate: true, deep: true }
);

let debounceTimer: ReturnType<typeof setTimeout> | null = null;
function clearPendingDebounce() {
  if (debounceTimer) {
    clearTimeout(debounceTimer);
    debounceTimer = null;
  }
}

function emitDebouncedStyle(patch: ShapeStylePatch) {
  clearPendingDebounce();
  debounceTimer = setTimeout(() => {
    debounceTimer = null;
    emit("update-style", patch);
  }, COLOR_DEBOUNCE_MS);
}

onBeforeUnmount(clearPendingDebounce);

function toggleFill(checked: boolean) {
  if (props.disabled) return;
  clearPendingDebounce();
  emit("update-style", { fill: checked ? "#FFFFFF" : null });
}

function toggleGradient(checked: boolean) {
  if (props.disabled) return;
  clearPendingDebounce();
  emit("update-style", {
    gradientEnabled: checked,
    ...(checked && !fillEnabled.value ? { fill: "#EFF6FF" } : {}),
  });
}

function handleGradientDirection(e: Event) {
  if (props.disabled) return;
  const dir = (e.target as HTMLSelectElement).value as GradientDirection;
  emit("update-style", { gradientDirection: dir, gradientEnabled: true });
}

function handleGradientColor(e: Event) {
  if (props.disabled) return;
  const color = (e.target as HTMLInputElement).value.toUpperCase();
  emitDebouncedStyle({ gradientColor: color, gradientEnabled: true });
}

function handleStrokeStyleChange(e: Event) {
  if (props.disabled) return;
  const strokeStyle = (e.target as HTMLSelectElement).value as StrokeStyle;
  const needsWidth = !sharedStrokeWidth.value.mixed && sharedStrokeWidth.value.value === 0;
  emit("update-style", needsWidth ? { strokeStyle, strokeWidth: 1 } : { strokeStyle });
}

function handleFillPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  fillDraft.value = value;
  emitDebouncedStyle({ fill: value });
}

function commitFillHex() {
  focused.value = null;
  if (props.disabled) return;
  clearPendingDebounce();
  const trimmed = fillDraft.value.trim();
  if (!trimmed) {
    if (sharedFill.value.mixed) return;
    syncDrafts();
    return;
  }
  const normalized = normalizeHexColor(trimmed);
  if (!normalized) {
    styleError.value = "Mã màu không hợp lệ (vd: #2563EB).";
    syncDrafts();
    return;
  }
  styleError.value = null;
  fillDraft.value = normalized;
  emit("update-style", { fill: normalized });
}

function applyPreset(color: string) {
  if (props.disabled) return;
  clearPendingDebounce();
  fillDraft.value = color;
  emit("update-style", { fill: color });
}

function toggleLine(checked: boolean) {
  if (props.disabled) return;
  clearPendingDebounce();
  if (checked) {
    emit("update-style", {
      stroke: strokeDraft.value.trim() || "#18181B",
      strokeWidth: 1,
    });
  } else {
    emit("update-style", { stroke: null, strokeWidth: 0 });
  }
}

function handleStrokePicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  strokeDraft.value = value;
  const needsWidth = !sharedStrokeWidth.value.mixed && sharedStrokeWidth.value.value === 0;
  emitDebouncedStyle(needsWidth ? { stroke: value, strokeWidth: 1 } : { stroke: value });
}

function commitStrokeHex() {
  focused.value = null;
  if (props.disabled) return;
  clearPendingDebounce();
  const trimmed = strokeDraft.value.trim();
  if (!trimmed) {
    if (sharedStroke.value.mixed) return;
    emit("update-style", { stroke: null, strokeWidth: 0 });
    return;
  }
  const normalized = normalizeHexColor(trimmed);
  if (!normalized) {
    styleError.value = "Mã màu không hợp lệ (vd: #18181B).";
    syncDrafts();
    return;
  }
  styleError.value = null;
  strokeDraft.value = normalized;
  const needsWidth = !sharedStrokeWidth.value.mixed && sharedStrokeWidth.value.value === 0;
  emit(
    "update-style",
    needsWidth ? { stroke: normalized, strokeWidth: 1 } : { stroke: normalized }
  );
}

function commitStrokeWidth() {
  focused.value = null;
  if (props.disabled) return;
  if (!strokeWidthDraft.value.trim() && sharedStrokeWidth.value.mixed) return;
  const res = validateNonNegative(strokeWidthDraft.value, "Độ dày viền");
  if (!res.ok) {
    styleError.value = res.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  emit("update-style", { strokeWidth: res.value });
}

function toggleRounded(checked: boolean) {
  if (props.disabled) return;
  emit("update-style", { borderRadius: checked ? DEFAULT_ROUNDED_RADIUS : 0 });
}

function commitRadius() {
  focused.value = null;
  if (props.disabled) return;
  if (!radiusDraft.value.trim() && sharedRadius.value.mixed) return;
  const res = validateNonNegative(radiusDraft.value, "Bo góc");
  if (!res.ok) {
    styleError.value = res.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  emit("update-style", { borderRadius: res.value });
}

function handleOpacitySlider(e: Event) {
  if (props.disabled) return;
  const pct = Number((e.target as HTMLInputElement).value);
  opacityDraft.value = String(pct);
  styleError.value = null;
  emitDebouncedStyle({ opacity: pct / 100 });
}

function commitOpacityInput() {
  focused.value = null;
  if (props.disabled) return;
  if (!opacityDraft.value.trim() && sharedOpacityPct.value.mixed) return;
  const res = validateOpacityPercent(opacityDraft.value);
  if (!res.ok) {
    styleError.value = res.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  emit("update-style", { opacity: res.value });
}

function handleQuickTextInput(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value;
  quickTextDraft.value = value;
  if (isComposing.value) return;
  const err = validateTextContent(value);
  if (err) {
    styleError.value = err;
    return;
  }
  styleError.value = null;
  emit("update-text", value);
}

function handleQuickCompositionEnd(e: CompositionEvent) {
  isComposing.value = false;
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value;
  quickTextDraft.value = value;
  const err = validateTextContent(value);
  if (err) {
    styleError.value = err;
    return;
  }
  styleError.value = null;
  emit("update-text", value);
}

function handleCopyStyle() {
  if (props.nodes.length === 0) return;
  copyStyle(props.nodes[0].style);
  toast.success("Đã sao chép Style.");
}

function handlePasteStyle() {
  if (props.disabled || !copiedStyle.value) return;
  emit("update-style", { ...copiedStyle.value });
  toast.success("Đã dán Style.");
}

function handleExportSelected() {
  // TODO(DRA-19): kết nối luồng Export Selected (PNG) khi DRA-19 hoàn tất.
  toast.info("Tính năng Export Selected (PNG) đang được tích hợp (DRA-19).");
}
</script>

<template>
  <div class="divide-y divide-[var(--border-default)]">
    <!-- MẪU NHANH (PRESETS) -->
    <section class="space-y-2 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Mẫu nhanh (Presets)
      </h3>
      <div class="grid grid-cols-6 gap-1.5">
        <button
          v-for="preset in FILL_PRESETS"
          :key="preset.value"
          type="button"
          :disabled="disabled"
          :title="`${preset.label} (${preset.value})`"
          :style="{ backgroundColor: preset.value }"
          class="h-7 w-full cursor-pointer rounded-md border border-[var(--border-strong)] transition hover:scale-105 disabled:cursor-not-allowed disabled:opacity-50"
          @click="applyPreset(preset.value)"
        />
      </div>
    </section>

    <!-- FILL & GRADIENT -->
    <section class="space-y-2.5 p-3.5">
      <div class="flex items-center justify-between gap-2">
        <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs font-medium">
          <input
            type="checkbox"
            :checked="fillEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleFill(($event.target as HTMLInputElement).checked)"
          />
          <span>Fill (Nền)</span>
        </label>
        <div class="flex items-center gap-1.5">
          <input
            type="color"
            :disabled="disabled"
            :value="toColorPickerHex(fillDraft, '#FFFFFF')"
            class="h-7 w-8 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
            @input="handleFillPicker"
          />
          <input
            v-model="fillDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedFill.mixed ? 'Mixed' : 'Trong suốt'"
            class="h-7 w-24 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-mono outline-none focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-60"
            @focus="focused = 'fill'"
            @blur="commitFillHex"
            @keydown.enter="commitFillHex"
          />
        </div>
      </div>

      <!-- Gradient -->
      <div class="flex items-center justify-between gap-2">
        <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs font-medium">
          <input
            type="checkbox"
            :checked="gradientEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleGradient(($event.target as HTMLInputElement).checked)"
          />
          <span>Gradient</span>
        </label>
        <div class="flex items-center gap-1.5">
          <input
            type="color"
            :disabled="disabled"
            :value="
              toColorPickerHex(
                sharedGradientColor.mixed ? '#E4E4E7' : sharedGradientColor.value,
                '#E4E4E7'
              )
            "
            title="Màu kết thúc của Gradient"
            class="h-7 w-8 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
            @input="handleGradientColor"
          />
          <select
            :disabled="disabled"
            :value="sharedGradientDirection.mixed ? 'south' : sharedGradientDirection.value"
            class="h-7 w-24 cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs outline-none focus:border-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-60"
            @change="handleGradientDirection"
          >
            <option value="south">South</option>
            <option value="north">North</option>
            <option value="east">East</option>
            <option value="west">West</option>
          </select>
        </div>
      </div>
    </section>

    <!-- LINE (VIỀN) -->
    <section class="space-y-2.5 p-3.5">
      <div class="flex items-center justify-between gap-2">
        <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs font-medium">
          <input
            type="checkbox"
            :checked="lineEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleLine(($event.target as HTMLInputElement).checked)"
          />
          <span>Line (Viền)</span>
        </label>
        <div class="flex items-center gap-1.5">
          <input
            type="color"
            :disabled="disabled"
            :value="toColorPickerHex(strokeDraft, '#18181B')"
            class="h-7 w-8 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0.5 disabled:cursor-not-allowed disabled:opacity-60"
            @input="handleStrokePicker"
          />
          <input
            v-model="strokeDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedStroke.mixed ? 'Mixed' : '#18181B'"
            class="h-7 w-24 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-mono outline-none focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-60"
            @focus="focused = 'stroke'"
            @blur="commitStrokeHex"
            @keydown.enter="commitStrokeHex"
          />
        </div>
      </div>

      <div class="grid grid-cols-2 gap-2">
        <select
          :disabled="disabled"
          :value="sharedStrokeStyle.mixed ? 'solid' : sharedStrokeStyle.value"
          class="h-7 cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs outline-none focus:border-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-60"
          @change="handleStrokeStyleChange"
        >
          <option value="solid">Solid</option>
          <option value="dashed">Dashed</option>
          <option value="dotted">Dotted</option>
        </select>
        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="strokeWidthDraft"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="sharedStrokeWidth.mixed ? 'Mixed' : '1'"
            class="w-full min-w-0 bg-transparent text-xs tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'strokeWidth'"
            @blur="commitStrokeWidth"
            @keydown.enter="commitStrokeWidth"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">pt</span>
        </label>
      </div>
    </section>

    <!-- OPACITY (ĐỘ MỜ) -->
    <section class="space-y-2 p-3.5">
      <div class="flex items-center justify-between">
        <span class="text-xs font-medium">Opacity (Độ mờ)</span>
        <label
          class="flex h-7 w-20 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="opacityDraft"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="sharedOpacityPct.mixed ? 'Mixed' : '100'"
            class="w-full min-w-0 bg-transparent text-xs tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'opacity'"
            @blur="commitOpacityInput"
            @keydown.enter="commitOpacityInput"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">%</span>
        </label>
      </div>
      <input
        type="range"
        min="0"
        max="100"
        step="1"
        :disabled="disabled"
        :value="sharedOpacityPct.mixed ? 100 : sharedOpacityPct.value"
        class="w-full accent-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
        @input="handleOpacitySlider"
      />
    </section>

    <!-- LƯỚI TÙY CHỌN 2x2: Rounded / Shadow / Sketch / Lock -->
    <section class="space-y-2.5 p-3.5">
      <div class="grid grid-cols-2 gap-2 text-xs">
        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="roundedEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="toggleRounded(($event.target as HTMLInputElement).checked)"
          />
          <span>Rounded (Bo góc)</span>
        </label>

        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="shadowEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="emit('update-style', { shadow: ($event.target as HTMLInputElement).checked })"
          />
          <span>Shadow</span>
        </label>

        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="sketchEnabled"
            :disabled="disabled"
            class="accent-[var(--accent-primary)]"
            @change="emit('update-style', { sketch: ($event.target as HTMLInputElement).checked })"
          />
          <span>Sketch (Nét vẽ)</span>
        </label>

        <label class="inline-flex cursor-pointer items-center gap-1.5">
          <input
            type="checkbox"
            :checked="!sharedLocked.mixed && sharedLocked.value"
            :disabled="!canEdit"
            class="accent-[var(--accent-primary)]"
            @change="emit('set-locked', ($event.target as HTMLInputElement).checked)"
          />
          <span>Lock (Khóa)</span>
        </label>
      </div>

      <!-- Ô nhập nhanh Border Radius khi bật Rounded -->
      <div v-if="roundedEnabled || sharedRadius.mixed" class="flex items-center justify-between">
        <span class="text-xs text-[var(--text-secondary)]">Độ bo góc</span>
        <label
          class="flex h-7 w-20 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="radiusDraft"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="sharedRadius.mixed ? 'Mixed' : '8'"
            class="w-full min-w-0 bg-transparent text-xs tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'radius'"
            @blur="commitRadius"
            @keydown.enter="commitRadius"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
        </label>
      </div>

      <p v-if="styleError" role="alert" class="text-xs text-[var(--danger)]">
        {{ styleError }}
      </p>
    </section>

    <!-- MỤC THU GỌN PROPERTIES · <LOẠI KHỐI> -->
    <section v-if="textNodes.length > 0" class="p-3.5">
      <button
        type="button"
        class="flex w-full cursor-pointer items-center justify-between text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
        @click="propsSectionOpen = !propsSectionOpen"
      >
        <span>Properties · {{ kindHeader }}</span>
        <ChevronDown v-if="propsSectionOpen" class="h-3.5 w-3.5" />
        <ChevronRight v-else class="h-3.5 w-3.5" />
      </button>

      <div v-if="propsSectionOpen" class="mt-2.5 space-y-1.5">
        <span class="block text-xs text-[var(--text-secondary)]">Nội dung / Placeholder</span>
        <input
          :value="quickTextDraft"
          type="text"
          :maxlength="MAX_TEXT_LENGTH"
          :disabled="disabled"
          :placeholder="sharedText.mixed ? 'Mixed' : 'Nhập văn bản...'"
          class="h-8 w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs outline-none focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed disabled:opacity-60"
          @focus="focused = 'quickText'"
          @blur="focused = null"
          @compositionstart="isComposing = true"
          @compositionend="handleQuickCompositionEnd"
          @input="handleQuickTextInput"
        />
      </div>
    </section>

    <!-- COPY / PASTE STYLE + EXPORT SELECTED -->
    <section class="space-y-2 p-3.5">
      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
          @click="handleCopyStyle"
        >
          <Copy class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          Copy Style
        </button>
        <button
          type="button"
          :disabled="disabled || !copiedStyle"
          class="inline-flex cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handlePasteStyle"
        >
          <ClipboardPaste class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          Paste Style
        </button>
      </div>

      <button
        type="button"
        class="inline-flex w-full cursor-pointer items-center justify-center gap-1.5 rounded-md bg-[var(--primary)] px-3 py-2 text-xs font-medium text-[var(--primary-fg)] transition hover:opacity-90"
        @click="handleExportSelected"
      >
        <Download class="h-3.5 w-3.5" />
        Export Selected (PNG)
      </button>
    </section>
  </div>
</template>
