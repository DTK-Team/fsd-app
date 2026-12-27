<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ChevronDown, Contrast } from "lucide-vue-next";
import type {
  GradientDirection,
  ShadowDirection,
  ShapeNode,
  ShapeStylePatch,
  StrokeStyle,
} from "@drawteam/contract";
import {
  FILL_PRESETS,
  readSharedValue,
  validateNonNegative,
  validateOpacityPercent,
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
  (e: "update-style", patch: ShapeStylePatch): void;
}>();

const OPACITY_STEP = 10;
const PX_STEP = 1;

const GRADIENT_DIRECTION_OPTIONS: readonly FlatSelectOption[] = [
  { value: "south", label: "↓" },
  { value: "north", label: "↑" },
  { value: "east", label: "→" },
  { value: "west", label: "←" },
];

const SHADOW_DIRECTION_OPTIONS: readonly FlatSelectOption[] = [
  { value: "bottom-right", label: "Bottom Right ↘" },
  { value: "bottom", label: "Bottom ↓" },
  { value: "bottom-left", label: "Bottom Left ↙" },
  { value: "right", label: "Right →" },
  { value: "left", label: "Left ←" },
  { value: "top-right", label: "Top Right ↗" },
  { value: "top", label: "Top ↑" },
  { value: "top-left", label: "Top Left ↖" },
];

const STROKE_STYLE_CHOICES: ReadonlyArray<{
  value: StrokeStyle;
  label: string;
  dasharray?: string;
}> = [
  { value: "solid", label: "Solid" },
  { value: "dashed", label: "Dashed", dasharray: "5 3.5" },
  { value: "dotted", label: "Dotted", dasharray: "1.2 3.5" },
];

const sharedFill = computed(() => readSharedValue(props.nodes, (n) => n.style.fill ?? ""));
const sharedStroke = computed(() => readSharedValue(props.nodes, (n) => n.style.stroke ?? ""));
const sharedStrokeWidth = computed(() => readSharedValue(props.nodes, (n) => n.style.strokeWidth));
const sharedRadius = computed(() => readSharedValue(props.nodes, (n) => n.style.borderRadius));
const sharedOpacityPct = computed(() =>
  readSharedValue(props.nodes, (n) => Math.round(n.style.opacity * 100))
);
const sharedGradientEnabled = computed(() =>
  readSharedValue(props.nodes, (n) => Boolean(n.style.gradientEnabled))
);
const sharedGradientDirection = computed(() =>
  readSharedValue<GradientDirection>(props.nodes, (n) => n.style.gradientDirection ?? "south")
);
const sharedGradientColor = computed(() =>
  readSharedValue(props.nodes, (n) => n.style.gradientColor ?? "#93C5FD")
);
const sharedStrokeStyle = computed(() =>
  readSharedValue<StrokeStyle>(props.nodes, (n) => n.style.strokeStyle ?? "solid")
);
const sharedShadow = computed(() => readSharedValue(props.nodes, (n) => Boolean(n.style.shadow)));
const sharedShadowDirection = computed(() =>
  readSharedValue<ShadowDirection>(props.nodes, (n) => n.style.shadowDirection ?? "bottom-right")
);

const fillEnabled = computed(() => !sharedFill.value.mixed && sharedFill.value.value !== "");
const gradientEnabled = computed(
  () => !sharedGradientEnabled.value.mixed && sharedGradientEnabled.value.value
);
const lineEnabled = computed(
  () => !sharedStrokeWidth.value.mixed && sharedStrokeWidth.value.value > 0
);
const shadowEnabled = computed(() => !sharedShadow.value.mixed && sharedShadow.value.value);

const activeStrokeDasharray = computed(() => {
  const style = sharedStrokeStyle.value.mixed ? "solid" : sharedStrokeStyle.value.value;
  return STROKE_STYLE_CHOICES.find((c) => c.value === style)?.dasharray;
});

const fillDraft = ref("");
const gradientColorDraft = ref("");
const strokeDraft = ref("");
const strokeWidthDraft = ref("");
const radiusDraft = ref("");
const opacityDraft = ref("");
const styleError = ref<string | null>(null);
const colorError = ref<{ field: "fill" | "gradientColor" | "stroke"; message: string } | null>(
  null
);

function clearColorError(field?: "fill" | "gradientColor" | "stroke") {
  if (!field || colorError.value?.field === field) {
    colorError.value = null;
  }
}

const lineMenuOpen = ref(false);
const lineMenuRef = ref<HTMLElement | null>(null);

type StyleFocusField = "fill" | "gradientColor" | "stroke" | "strokeWidth" | "radius" | "opacity";
const focused = ref<StyleFocusField | null>(null);

function syncDrafts() {
  if (focused.value !== "fill") {
    fillDraft.value = sharedFill.value.mixed ? "" : sharedFill.value.value;
  }
  if (focused.value !== "gradientColor") {
    gradientColorDraft.value = sharedGradientColor.value.mixed
      ? ""
      : sharedGradientColor.value.value;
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
}

watch(
  [
    sharedFill,
    sharedGradientColor,
    sharedStroke,
    sharedStrokeWidth,
    sharedRadius,
    sharedOpacityPct,
  ],
  syncDrafts,
  { immediate: true, deep: true }
);

let debounceTimer: ReturnType<typeof setTimeout> | null = null;
function clearDebounce() {
  if (debounceTimer) {
    clearTimeout(debounceTimer);
    debounceTimer = null;
  }
}

function emitDebouncedStyle(patch: ShapeStylePatch) {
  clearDebounce();
  debounceTimer = setTimeout(() => {
    debounceTimer = null;
    emit("update-style", patch);
  }, COLOR_DEBOUNCE_MS);
}

function handleOutsideClick(e: MouseEvent) {
  if (lineMenuRef.value && !lineMenuRef.value.contains(e.target as Node)) {
    lineMenuOpen.value = false;
  }
}

onMounted(() => document.addEventListener("pointerdown", handleOutsideClick));
onBeforeUnmount(() => {
  clearDebounce();
  document.removeEventListener("pointerdown", handleOutsideClick);
});

watch(
  () => props.nodes.map((n) => n.id).join("|"),
  () => {
    colorError.value = null;
    styleError.value = null;
  }
);

function applyPreset(color: string) {
  if (props.disabled) return;
  styleError.value = null;
  clearColorError("fill");
  fillDraft.value = color;
  emit("update-style", { fill: color });
}

function toggleFill() {
  if (props.disabled) return;
  styleError.value = null;
  clearColorError("fill");
  if (!fillEnabled.value) {
    const next = normalizeHexColor(fillDraft.value) ?? "#FFFFFF";
    fillDraft.value = next;
    emit("update-style", { fill: next });
  } else {
    fillDraft.value = "";
    emit("update-style", { fill: null, gradientEnabled: false });
  }
}

function handleFillPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  fillDraft.value = value;
  styleError.value = null;
  clearColorError("fill");
  emitDebouncedStyle({ fill: value });
}

function commitFillHex() {
  focused.value = null;
  if (props.disabled) return;
  const trimmed = fillDraft.value.trim();
  if (!trimmed) {
    clearColorError("fill");
    if (sharedFill.value.mixed) return;
    emit("update-style", { fill: null, gradientEnabled: false });
    return;
  }
  const hex = normalizeHexColor(trimmed);
  if (!hex) {
    colorError.value = { field: "fill", message: t("props.invalidHex") };
    syncDrafts();
    return;
  }
  styleError.value = null;
  clearColorError("fill");
  fillDraft.value = hex;
  emit("update-style", { fill: hex });
}

function toggleShadow() {
  if (props.disabled) return;
  const next = !shadowEnabled.value;
  const dir = sharedShadowDirection.value.mixed
    ? "bottom-right"
    : sharedShadowDirection.value.value;
  emit("update-style", next ? { shadow: true, shadowDirection: dir } : { shadow: false });
}

function handleShadowDirection(value: string) {
  if (props.disabled) return;
  emit("update-style", {
    shadow: true,
    shadowDirection: value as ShadowDirection,
  });
}

function toggleGradient() {
  if (props.disabled) return;
  styleError.value = null;
  clearColorError("gradientColor");
  if (!gradientEnabled.value) {
    const fill = fillEnabled.value ? undefined : "#FFFFFF";
    const gradColor = sharedGradientColor.value.mixed ? "#93C5FD" : sharedGradientColor.value.value;
    const gradDir = sharedGradientDirection.value.mixed
      ? "south"
      : sharedGradientDirection.value.value;
    gradientColorDraft.value = gradColor;
    emit("update-style", {
      ...(fill ? { fill } : {}),
      gradientEnabled: true,
      gradientColor: gradColor,
      gradientDirection: gradDir,
    });
  } else {
    emit("update-style", { gradientEnabled: false });
  }
}

function handleGradientColorPicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  gradientColorDraft.value = value;
  styleError.value = null;
  clearColorError("gradientColor");
  emitDebouncedStyle({
    ...(fillEnabled.value ? {} : { fill: "#FFFFFF" }),
    gradientEnabled: true,
    gradientColor: value,
  });
}

function commitGradientColorHex() {
  focused.value = null;
  if (props.disabled) return;
  const trimmed = gradientColorDraft.value.trim();
  if (!trimmed && sharedGradientColor.value.mixed) {
    clearColorError("gradientColor");
    return;
  }
  const hex = normalizeHexColor(trimmed);
  if (!hex) {
    colorError.value = { field: "gradientColor", message: t("props.invalidHex") };
    syncDrafts();
    return;
  }
  styleError.value = null;
  clearColorError("gradientColor");
  gradientColorDraft.value = hex;
  emit("update-style", {
    ...(fillEnabled.value ? {} : { fill: "#FFFFFF" }),
    gradientEnabled: true,
    gradientColor: hex,
  });
}

function handleGradientDirection(value: string) {
  if (props.disabled) return;
  emit("update-style", {
    ...(fillEnabled.value ? {} : { fill: "#FFFFFF" }),
    gradientEnabled: true,
    gradientDirection: value as GradientDirection,
  });
}

function toggleLine() {
  if (props.disabled) return;
  styleError.value = null;
  clearColorError("stroke");
  if (!lineEnabled.value) {
    const color = normalizeHexColor(strokeDraft.value) ?? "#18181B";
    strokeDraft.value = color;
    strokeWidthDraft.value = "1";
    emit("update-style", { stroke: color, strokeWidth: 1 });
  } else {
    strokeWidthDraft.value = "0";
    emit("update-style", { strokeWidth: 0 });
  }
}

function handleStrokePicker(e: Event) {
  if (props.disabled) return;
  const value = (e.target as HTMLInputElement).value.toUpperCase();
  strokeDraft.value = value;
  styleError.value = null;
  clearColorError("stroke");
  const patch: ShapeStylePatch = { stroke: value };
  if (!lineEnabled.value) patch.strokeWidth = 1;
  emitDebouncedStyle(patch);
}

function commitStrokeHex() {
  focused.value = null;
  if (props.disabled) return;
  const trimmed = strokeDraft.value.trim();
  if (!trimmed) {
    clearColorError("stroke");
    if (sharedStroke.value.mixed) return;
    emit("update-style", { stroke: null, strokeWidth: 0 });
    return;
  }
  const hex = normalizeHexColor(trimmed);
  if (!hex) {
    colorError.value = { field: "stroke", message: t("props.invalidHex") };
    syncDrafts();
    return;
  }
  styleError.value = null;
  clearColorError("stroke");
  strokeDraft.value = hex;
  const patch: ShapeStylePatch = { stroke: hex };
  if (!lineEnabled.value) patch.strokeWidth = 1;
  emit("update-style", patch);
}

function selectStrokeStyle(value: StrokeStyle) {
  lineMenuOpen.value = false;
  if (props.disabled) return;
  const patch: ShapeStylePatch = { strokeStyle: value };
  if (!lineEnabled.value) {
    patch.strokeWidth = 1;
    if (!sharedStroke.value.mixed && !sharedStroke.value.value) patch.stroke = "#18181B";
  }
  emit("update-style", patch);
}

function commitStrokeWidth() {
  focused.value = null;
  if (props.disabled) return;
  if (strokeWidthDraft.value.trim() === "" && sharedStrokeWidth.value.mixed) return;
  const result = validateNonNegative(strokeWidthDraft.value, "Line width");
  if (!result.ok) {
    styleError.value = result.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  strokeWidthDraft.value = String(result.value);
  emit("update-style", { strokeWidth: result.value });
}

function commitOpacityInput() {
  focused.value = null;
  if (props.disabled) return;
  if (opacityDraft.value.trim() === "" && sharedOpacityPct.value.mixed) return;
  const result = validateOpacityPercent(opacityDraft.value);
  if (!result.ok) {
    styleError.value = result.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  opacityDraft.value = String(Math.round(result.value * 100));
  emit("update-style", { opacity: result.value });
}

function commitRadius() {
  focused.value = null;
  if (props.disabled) return;
  if (radiusDraft.value.trim() === "" && sharedRadius.value.mixed) return;
  const result = validateNonNegative(radiusDraft.value, "Corner radius");
  if (!result.ok) {
    styleError.value = result.error;
    syncDrafts();
    return;
  }
  styleError.value = null;
  radiusDraft.value = String(result.value);
  emit("update-style", { borderRadius: result.value });
}

function stepStrokeWidth(dir: 1 | -1) {
  if (props.disabled) return;
  const current = sharedStrokeWidth.value.mixed ? 0 : sharedStrokeWidth.value.value;
  const next = Math.max(0, Math.round(current + dir * PX_STEP));
  strokeWidthDraft.value = String(next);
  styleError.value = null;
  const patch: ShapeStylePatch = { strokeWidth: next };
  if (next > 0 && !sharedStroke.value.mixed && !sharedStroke.value.value) {
    patch.stroke = "#18181B";
  }
  emit("update-style", patch);
}

function stepOpacity(dir: 1 | -1) {
  if (props.disabled) return;
  const current = sharedOpacityPct.value.mixed ? 100 : sharedOpacityPct.value.value;
  const next = Math.min(100, Math.max(0, Math.round(current + dir * OPACITY_STEP)));
  opacityDraft.value = String(next);
  styleError.value = null;
  emit("update-style", { opacity: next / 100 });
}

function stepRadius(dir: 1 | -1) {
  if (props.disabled) return;
  const current = sharedRadius.value.mixed ? 0 : sharedRadius.value.value;
  const next = Math.max(0, Math.round(current + dir * PX_STEP));
  radiusDraft.value = String(next);
  styleError.value = null;
  emit("update-style", { borderRadius: next });
}
</script>

<template>
  <div class="divide-y divide-[var(--border-default)]">
    <!-- Presets -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">Presets</span>
      <div class="grid grid-cols-6 gap-1.5">
        <button
          v-for="preset in FILL_PRESETS"
          :key="preset.value"
          type="button"
          :disabled="disabled"
          :title="`${preset.label} (${preset.value})`"
          :style="{ backgroundColor: preset.value }"
          class="h-6 w-full cursor-pointer rounded-md border transition hover:scale-105 disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            !sharedFill.mixed && sharedFill.value.toUpperCase() === preset.value
              ? 'border-[var(--accent-primary)] ring-2 ring-[var(--accent-primary)]/20'
              : 'border-[var(--border-strong)]/80'
          "
          @click="applyPreset(preset.value)"
        />
      </div>
    </section>

    <!-- Fill & Shadow (2-col) -->
    <section class="space-y-2 px-3.5 py-3">
      <div class="grid grid-cols-2 gap-3">
        <div class="flex items-center justify-between gap-1.5">
          <span class="text-[11px] font-medium text-[var(--text-secondary)]">{{
            t("props.fill")
          }}</span>
          <button
            type="button"
            role="switch"
            aria-label="Toggle fill"
            :aria-checked="fillEnabled"
            :disabled="disabled"
            class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="fillEnabled ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
            @click="toggleFill"
          >
            <span
              class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
              :class="fillEnabled ? 'translate-x-3.5' : 'translate-x-0.5'"
            />
          </button>
        </div>

        <div class="flex items-center justify-between gap-1.5">
          <span class="text-[11px] font-medium text-[var(--text-secondary)]">{{
            t("props.shadow")
          }}</span>
          <button
            type="button"
            role="switch"
            aria-label="Toggle shadow"
            :aria-checked="shadowEnabled"
            :disabled="disabled"
            class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
            :class="shadowEnabled ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
            @click="toggleShadow"
          >
            <span
              class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
              :class="shadowEnabled ? 'translate-x-3.5' : 'translate-x-0.5'"
            />
          </button>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-1.5">
        <div
          class="flex h-7 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
          :class="[
            colorError?.field === 'fill'
              ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
              : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]',
            disabled || !fillEnabled ? 'opacity-55' : '',
          ]"
        >
          <label
            class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
            :style="{ backgroundColor: toColorPickerHex(fillDraft, '#FFFFFF') }"
          >
            <input
              type="color"
              :disabled="disabled"
              :value="toColorPickerHex(fillDraft, '#FFFFFF')"
              class="sr-only"
              @input="handleFillPicker"
            />
          </label>
          <input
            v-model="fillDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedFill.mixed ? 'Mixed' : 'None'"
            :aria-invalid="colorError?.field === 'fill'"
            class="w-full min-w-0 bg-transparent font-mono text-[11px] text-[var(--text-primary)] outline-none disabled:cursor-not-allowed"
            @focus="focused = 'fill'"
            @input="clearColorError('fill')"
            @blur="commitFillHex"
            @keydown.enter="commitFillHex"
          />
        </div>

        <div class="min-w-0" :class="disabled || !shadowEnabled ? 'opacity-55' : ''">
          <FlatSelect
            :model-value="
              sharedShadowDirection.mixed ? 'bottom-right' : sharedShadowDirection.value
            "
            :options="SHADOW_DIRECTION_OPTIONS"
            :disabled="disabled"
            size="xs"
            aria-label="Shadow direction"
            @change="handleShadowDirection"
          />
        </div>
      </div>

      <p v-if="colorError?.field === 'fill'" role="alert" class="text-[11px] text-[var(--danger)]">
        {{ colorError.message }}
      </p>
    </section>

    <!-- Line (separate section, line style : px = 3:1) -->
    <section class="space-y-2 px-3.5 py-3">
      <div class="flex items-center gap-2">
        <span class="w-10 shrink-0 text-[11px] font-medium text-[var(--text-secondary)]">{{
          t("props.line")
        }}</span>
        <div
          class="flex h-7 min-w-0 flex-1 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
          :class="[
            colorError?.field === 'stroke'
              ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
              : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]',
            disabled || !lineEnabled ? 'opacity-55' : '',
          ]"
        >
          <label
            class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
            :style="{ backgroundColor: toColorPickerHex(strokeDraft, '#18181B') }"
          >
            <input
              type="color"
              :disabled="disabled"
              :value="toColorPickerHex(strokeDraft, '#18181B')"
              class="sr-only"
              @input="handleStrokePicker"
            />
          </label>
          <input
            v-model="strokeDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedStroke.mixed ? 'Mixed' : '#18181B'"
            :aria-invalid="colorError?.field === 'stroke'"
            class="w-full min-w-0 bg-transparent font-mono text-[11px] text-[var(--text-primary)] outline-none disabled:cursor-not-allowed"
            @focus="focused = 'stroke'"
            @input="clearColorError('stroke')"
            @blur="commitStrokeHex"
            @keydown.enter="commitStrokeHex"
          />
        </div>
        <button
          type="button"
          role="switch"
          aria-label="Toggle line"
          :aria-checked="lineEnabled"
          :disabled="disabled"
          class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="lineEnabled ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
          @click="toggleLine"
        >
          <span
            class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
            :class="lineEnabled ? 'translate-x-3.5' : 'translate-x-0.5'"
          />
        </button>
      </div>

      <!-- Visual SVG line style (3) + width px (1) -->
      <div class="grid grid-cols-4 gap-1.5" :class="disabled || !lineEnabled ? 'opacity-55' : ''">
        <div ref="lineMenuRef" class="relative col-span-3">
          <button
            type="button"
            :disabled="disabled"
            aria-label="Line style"
            :aria-expanded="lineMenuOpen"
            class="flex h-7 w-full cursor-pointer items-center justify-between gap-2 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 transition hover:border-[var(--border-strong)] focus:border-[var(--accent-primary)] focus:bg-[var(--bg-app)] disabled:cursor-not-allowed"
            @click="lineMenuOpen = !lineMenuOpen"
          >
            <svg
              class="h-2 w-full text-[var(--text-primary)]"
              viewBox="0 0 120 8"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <line
                x1="0"
                y1="4"
                x2="120"
                y2="4"
                stroke="currentColor"
                stroke-width="1.25"
                vector-effect="non-scaling-stroke"
                :stroke-dasharray="activeStrokeDasharray"
                stroke-linecap="round"
              />
            </svg>
            <ChevronDown class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
          </button>

          <div
            v-if="lineMenuOpen"
            class="absolute right-0 left-0 z-20 mt-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] p-1 shadow-md"
          >
            <button
              v-for="choice in STROKE_STYLE_CHOICES"
              :key="choice.value"
              type="button"
              :title="choice.label"
              class="flex h-7 w-full cursor-pointer items-center rounded px-2 transition hover:bg-[var(--bg-surface)]"
              :class="
                !sharedStrokeStyle.mixed && sharedStrokeStyle.value === choice.value
                  ? 'bg-[var(--bg-surface)]'
                  : ''
              "
              @click="selectStrokeStyle(choice.value)"
            >
              <svg
                class="h-2 w-full text-[var(--text-primary)]"
                viewBox="0 0 120 8"
                preserveAspectRatio="none"
                aria-hidden="true"
              >
                <line
                  x1="0"
                  y1="4"
                  x2="120"
                  y2="4"
                  stroke="currentColor"
                  stroke-width="1.25"
                  vector-effect="non-scaling-stroke"
                  :stroke-dasharray="choice.dasharray"
                  stroke-linecap="round"
                />
              </svg>
            </button>
          </div>
        </div>

        <label
          class="col-span-1 flex h-7 items-center gap-0.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 pr-0.5 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
        >
          <input
            v-model="strokeWidthDraft"
            type="text"
            inputmode="numeric"
            aria-label="Line width (px)"
            :disabled="disabled"
            :placeholder="sharedStrokeWidth.mixed ? '—' : '1'"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'strokeWidth'"
            @blur="commitStrokeWidth"
            @keydown.enter="commitStrokeWidth"
            @keydown.up.prevent="stepStrokeWidth(1)"
            @keydown.down.prevent="stepStrokeWidth(-1)"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
          <NumericStepper :disabled="disabled" @step="stepStrokeWidth" />
        </label>
      </div>

      <p
        v-if="colorError?.field === 'stroke'"
        role="alert"
        class="text-[11px] text-[var(--danger)]"
      >
        {{ colorError.message }}
      </p>
    </section>

    <!-- Gradient -->
    <section class="space-y-2 px-3.5 py-3">
      <div class="flex items-center justify-between">
        <span class="text-[11px] font-medium text-[var(--text-secondary)]">{{
          t("props.gradient")
        }}</span>
        <button
          type="button"
          role="switch"
          aria-label="Toggle gradient"
          :aria-checked="gradientEnabled"
          :disabled="disabled"
          class="relative inline-flex h-4 w-7 shrink-0 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="gradientEnabled ? 'bg-[var(--primary)]' : 'bg-[var(--border-strong)]'"
          @click="toggleGradient"
        >
          <span
            class="inline-block h-3 w-3 rounded-full bg-[var(--bg-app)] shadow-2xs transition"
            :class="gradientEnabled ? 'translate-x-3.5' : 'translate-x-0.5'"
          />
        </button>
      </div>

      <div
        class="grid grid-cols-2 gap-1.5"
        :class="disabled || !gradientEnabled ? 'opacity-55' : ''"
      >
        <div
          class="flex h-7 items-center gap-1.5 rounded-md border bg-[var(--bg-surface)] px-2 transition focus-within:bg-[var(--bg-app)]"
          :class="
            colorError?.field === 'gradientColor'
              ? 'border-[var(--danger)] ring-1 ring-[var(--danger)]/20'
              : 'border-[var(--border-default)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)]'
          "
        >
          <label
            title="Gradient end color"
            class="relative h-4 w-4 shrink-0 cursor-pointer rounded-[4px] border border-black/15"
            :style="{ backgroundColor: toColorPickerHex(gradientColorDraft, '#93C5FD') }"
          >
            <input
              type="color"
              :disabled="disabled"
              :value="toColorPickerHex(gradientColorDraft, '#93C5FD')"
              class="sr-only"
              @input="handleGradientColorPicker"
            />
          </label>
          <input
            v-model="gradientColorDraft"
            type="text"
            :disabled="disabled"
            :placeholder="sharedGradientColor.mixed ? 'Mixed' : '#93C5FD'"
            :aria-invalid="colorError?.field === 'gradientColor'"
            class="w-full min-w-0 bg-transparent font-mono text-[11px] text-[var(--text-primary)] outline-none disabled:cursor-not-allowed"
            @focus="focused = 'gradientColor'"
            @input="clearColorError('gradientColor')"
            @blur="commitGradientColorHex"
            @keydown.enter="commitGradientColorHex"
          />
        </div>

        <div class="min-w-0">
          <FlatSelect
            :model-value="sharedGradientDirection.mixed ? 'south' : sharedGradientDirection.value"
            :options="GRADIENT_DIRECTION_OPTIONS"
            :disabled="disabled"
            size="xs"
            aria-label="Gradient direction"
            @change="handleGradientDirection"
          />
        </div>
      </div>

      <p
        v-if="colorError?.field === 'gradientColor'"
        role="alert"
        class="text-[11px] text-[var(--danger)]"
      >
        {{ colorError.message }}
      </p>
    </section>

    <!-- Appearance (2-col: Opacity + Corner Radius) -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">Appearance</span>
      <div class="grid grid-cols-2 gap-1.5">
        <label
          title="Opacity (%)"
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <Contrast class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" aria-hidden="true" />
          <input
            v-model="opacityDraft"
            type="text"
            inputmode="numeric"
            aria-label="Opacity (%)"
            :disabled="disabled"
            :placeholder="sharedOpacityPct.mixed ? '—' : '100'"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'opacity'"
            @blur="commitOpacityInput"
            @keydown.enter="commitOpacityInput"
            @keydown.up.prevent="stepOpacity(1)"
            @keydown.down.prevent="stepOpacity(-1)"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">%</span>
          <NumericStepper :disabled="disabled" @step="stepOpacity" />
        </label>

        <label
          title="Corner radius (px)"
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <svg
            class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            aria-hidden="true"
          >
            <path d="M3.5 12.5V8.5C3.5 5.73858 5.73858 3.5 8.5 3.5H12.5" />
          </svg>
          <input
            v-model="radiusDraft"
            type="text"
            inputmode="numeric"
            aria-label="Corner radius (px)"
            :disabled="disabled"
            :placeholder="sharedRadius.mixed ? '—' : '0'"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="focused = 'radius'"
            @blur="commitRadius"
            @keydown.enter="commitRadius"
            @keydown.up.prevent="stepRadius(1)"
            @keydown.down.prevent="stepRadius(-1)"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
          <NumericStepper :disabled="disabled" @step="stepRadius" />
        </label>
      </div>

      <p v-if="styleError" role="alert" class="text-[11px] text-[var(--danger)]">
        {{ styleError }}
      </p>
    </section>
  </div>
</template>
