<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import {
  ArrowDown,
  ArrowDownToLine,
  ArrowUp,
  ArrowUpToLine,
  FlipHorizontal2,
  FlipVertical2,
  RotateCw,
} from "lucide-vue-next";
import type { ShapeNode, ShapeStylePatch } from "@fsd/contract";
import type { ZOrderOp } from "../../lib/canvas/zorder";
import {
  MAX_SHAPE_DIMENSION,
  MIN_SHAPE_DIMENSION,
  readSharedValue,
  validateAngle,
  validateCoordinate,
  validateDimension,
  type TransformField,
} from "../../lib/inspector/propertyUtils";
import { NUDGE_SHIFT_STEP, NUDGE_STEP } from "../../lib/format";
import NumericStepper from "../ui/NumericStepper.vue";
import { useLocale } from "../../composables/useLocale";

const { t } = useLocale();

const props = defineProps<{
  nodes: ShapeNode[];
  disabled: boolean;
}>();

const emit = defineEmits<{
  (e: "commit", field: TransformField, value: number): void;
  (e: "update-style", patch: ShapeStylePatch): void;
  (e: "reorder", op: ZOrderOp): void;
}>();

const ALL_FIELDS: TransformField[] = ["x", "y", "width", "height", "rotation"];

const shared = computed(() => ({
  x: readSharedValue(props.nodes, (n) => Math.round(n.x)),
  y: readSharedValue(props.nodes, (n) => Math.round(n.y)),
  width: readSharedValue(props.nodes, (n) => Math.round(n.width)),
  height: readSharedValue(props.nodes, (n) => Math.round(n.height)),
  rotation: readSharedValue(props.nodes, (n) => Math.round(n.rotation)),
}));

const drafts = reactive<Record<TransformField, string>>({
  x: "",
  y: "",
  width: "",
  height: "",
  rotation: "",
});

const sharedFlipH = computed(() => readSharedValue(props.nodes, (n) => Boolean(n.style.flipH)));
const sharedFlipV = computed(() => readSharedValue(props.nodes, (n) => Boolean(n.style.flipV)));
const isFlipH = computed(() => !sharedFlipH.value.mixed && sharedFlipH.value.value);
const isFlipV = computed(() => !sharedFlipV.value.mixed && sharedFlipV.value.value);

const focusedField = ref<TransformField | null>(null);
const dirtyField = ref<TransformField | null>(null);
const fieldError = ref<string | null>(null);

function syncFromNodes(skipFocused = true) {
  for (const key of ALL_FIELDS) {
    if (skipFocused && focusedField.value === key) continue;
    const item = shared.value[key];
    drafts[key] = item.mixed ? "" : String(item.value);
  }
}

watch(shared, () => syncFromNodes(true), { immediate: true, deep: true });

function handleFocus(key: TransformField) {
  focusedField.value = key;
  dirtyField.value = null;
  fieldError.value = null;
}

function handleInput(key: TransformField) {
  dirtyField.value = key;
  fieldError.value = null;
}

function commitField(key: TransformField) {
  if (props.disabled) return;
  const raw = drafts[key];
  const current = shared.value[key];
  if (raw.trim() === "" && current.mixed) {
    dirtyField.value = null;
    fieldError.value = null;
    return;
  }
  const result =
    key === "width" || key === "height"
      ? validateDimension(raw)
      : key === "rotation"
        ? validateAngle(raw)
        : validateCoordinate(raw);

  if (!result.ok) {
    fieldError.value = result.error;
    dirtyField.value = null;
    syncFromNodes(false);
    return;
  }
  dirtyField.value = null;
  fieldError.value = null;
  drafts[key] = String(result.value);
  if (!current.mixed && current.value === result.value) return;
  emit("commit", key, result.value);
}

function handleBlur(key: TransformField) {
  focusedField.value = null;
  if (dirtyField.value !== key) return;
  commitField(key);
}

function applyDelta(key: TransformField, delta: number) {
  const current = Number(drafts[key] || (shared.value[key].mixed ? 0 : shared.value[key].value));
  if (!Number.isFinite(current)) return;
  let next = current + delta;
  if (key === "width" || key === "height") {
    next = Math.min(MAX_SHAPE_DIMENSION, Math.max(MIN_SHAPE_DIMENSION, next));
  } else if (key === "rotation") {
    next = ((next % 360) + 360) % 360;
  }
  drafts[key] = String(next);
  dirtyField.value = key;
  commitField(key);
}

function handleKeyDown(e: KeyboardEvent, key: TransformField) {
  if (e.key === "Enter") {
    e.preventDefault();
    commitField(key);
    return;
  }
  if (e.key === "ArrowUp" || e.key === "ArrowDown") {
    e.preventDefault();
    const step = e.shiftKey ? NUDGE_SHIFT_STEP : NUDGE_STEP;
    applyDelta(key, e.key === "ArrowUp" ? step : -step);
  }
}

function stepField(key: TransformField, dir: 1 | -1) {
  if (props.disabled) return;
  applyDelta(key, dir * NUDGE_STEP);
}

function rotate90Clockwise() {
  if (props.disabled) return;
  const base = shared.value.rotation.mixed ? 0 : shared.value.rotation.value;
  const next = (((base + 90) % 360) + 360) % 360;
  drafts.rotation = String(next);
  fieldError.value = null;
  emit("commit", "rotation", next);
}
</script>

<template>
  <div class="divide-y divide-[var(--border-default)]">
    <!-- Layer Order (Z-Order) -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">{{
        t("props.layerOrder")
      }}</span>
      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          :disabled="disabled"
          :title="t('props.toFront')"
          class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="emit('reorder', 'front')"
        >
          <ArrowUpToLine class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
          <span class="truncate">{{ t("props.toFront") }}</span>
        </button>
        <button
          type="button"
          :disabled="disabled"
          :title="t('props.toBack')"
          class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="emit('reorder', 'back')"
        >
          <ArrowDownToLine class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
          <span class="truncate">{{ t("props.toBack") }}</span>
        </button>
        <button
          type="button"
          :disabled="disabled"
          :title="t('props.bringForward')"
          class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="emit('reorder', 'forward')"
        >
          <ArrowUp class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
          <span class="truncate">{{ t("props.bringForward") }}</span>
        </button>
        <button
          type="button"
          :disabled="disabled"
          :title="t('props.sendBackward')"
          class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="emit('reorder', 'backward')"
        >
          <ArrowDown class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
          <span class="truncate">{{ t("props.sendBackward") }}</span>
        </button>
      </div>
    </section>

    <!-- Size -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">{{
        t("props.size")
      }}</span>

      <!-- Size W / H -->
      <div class="grid grid-cols-2 gap-1.5">
        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <span class="text-[10px] font-semibold text-[var(--text-secondary)]">W</span>
          <input
            v-model="drafts.width"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.width.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('width')"
            @input="handleInput('width')"
            @blur="handleBlur('width')"
            @keydown="handleKeyDown($event, 'width')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
          <NumericStepper :disabled="disabled" @step="(d) => stepField('width', d)" />
        </label>

        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <span class="text-[10px] font-semibold text-[var(--text-secondary)]">H</span>
          <input
            v-model="drafts.height"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.height.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('height')"
            @input="handleInput('height')"
            @blur="handleBlur('height')"
            @keydown="handleKeyDown($event, 'height')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
          <NumericStepper :disabled="disabled" @step="(d) => stepField('height', d)" />
        </label>
      </div>
    </section>

    <!-- Position -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">{{
        t("props.position")
      }}</span>

      <!-- Position X / Y -->
      <div class="grid grid-cols-2 gap-1.5">
        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <span class="text-[10px] font-semibold text-[var(--text-secondary)]">X</span>
          <input
            v-model="drafts.x"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.x.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('x')"
            @input="handleInput('x')"
            @blur="handleBlur('x')"
            @keydown="handleKeyDown($event, 'x')"
          />
          <NumericStepper :disabled="disabled" @step="(d) => stepField('x', d)" />
        </label>

        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <span class="text-[10px] font-semibold text-[var(--text-secondary)]">Y</span>
          <input
            v-model="drafts.y"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.y.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('y')"
            @input="handleInput('y')"
            @blur="handleBlur('y')"
            @keydown="handleKeyDown($event, 'y')"
          />
          <NumericStepper :disabled="disabled" @step="(d) => stepField('y', d)" />
        </label>
      </div>
    </section>

    <!-- Rotation & Flip -->
    <section class="space-y-2 px-3.5 py-3">
      <span class="block text-[11px] font-medium text-[var(--text-secondary)]">
        {{ t("props.rotationFlip") }}
      </span>

      <!-- Row 1: Rotation numeric + auto +90° CW -->
      <div class="grid grid-cols-2 gap-1.5">
        <label
          class="flex h-7 items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 pr-1 transition hover:border-[var(--border-strong)] focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-55' : ''"
        >
          <span class="text-[10px] font-semibold text-[var(--text-secondary)]">∠</span>
          <input
            v-model="drafts.rotation"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.rotation.mixed ? '—' : '0'"
            class="w-full min-w-0 bg-transparent text-right text-[11px] font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('rotation')"
            @input="handleInput('rotation')"
            @blur="handleBlur('rotation')"
            @keydown="handleKeyDown($event, 'rotation')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">°</span>
          <NumericStepper :disabled="disabled" @step="(d) => stepField('rotation', d)" />
        </label>

        <button
          type="button"
          :title="t('props.rotateCw')"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-[11px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="rotate90Clockwise"
        >
          <RotateCw class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          <span>90°</span>
        </button>
      </div>

      <!-- Row 2: Flip Horizontal & Vertical -->
      <div class="grid grid-cols-2 gap-1.5">
        <button
          type="button"
          :title="t('props.flipHorizontal')"
          :aria-pressed="isFlipH"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] px-2 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isFlipH
              ? 'border-[var(--accent-primary)] bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
              : 'bg-[var(--bg-surface)] text-[var(--text-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)]'
          "
          @click="emit('update-style', { flipH: !isFlipH })"
        >
          <FlipHorizontal2 class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          <span>{{ t("props.horizontal") }}</span>
        </button>

        <button
          type="button"
          :title="t('props.flipVertical')"
          :aria-pressed="isFlipV"
          :disabled="disabled"
          class="inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] px-2 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isFlipV
              ? 'border-[var(--accent-primary)] bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
              : 'bg-[var(--bg-surface)] text-[var(--text-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)]'
          "
          @click="emit('update-style', { flipV: !isFlipV })"
        >
          <FlipVertical2 class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
          <span>{{ t("props.vertical") }}</span>
        </button>
      </div>

      <p v-if="fieldError" role="alert" class="text-[11px] text-[var(--danger)]">
        {{ fieldError }}
      </p>
    </section>
  </div>
</template>
