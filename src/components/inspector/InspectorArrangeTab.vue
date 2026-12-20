<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { toast } from "vue-sonner";
import type { ShapeNode, ShapeStylePatch } from "@drawteam/contract";
import {
  readSharedValue,
  validateAngle,
  validateCoordinate,
  validateDimension,
  type TransformField,
} from "../../lib/inspector/propertyUtils";
import { NUDGE_SHIFT_STEP, NUDGE_STEP } from "../../lib/format";

const props = defineProps<{
  nodes: ShapeNode[];
  disabled: boolean;
}>();

const emit = defineEmits<{
  (e: "commit", field: TransformField, value: number, constrainProportions: boolean): void;
  (e: "update-style", patch: ShapeStylePatch): void;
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

const constrainProportions = ref(false);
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
  emit("commit", key, result.value, constrainProportions.value);
}

function handleBlur(key: TransformField) {
  focusedField.value = null;
  if (dirtyField.value !== key) return;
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
    const delta = e.key === "ArrowUp" ? step : -step;
    const current = Number(drafts[key] || (shared.value[key].mixed ? 0 : shared.value[key].value));
    if (!Number.isFinite(current)) return;
    drafts[key] = String(current + delta);
    dirtyField.value = key;
    commitField(key);
  }
}

function handleZOrderPlaceholder(label: string) {
  // TODO(DRA-24): nối lệnh ReorderLayer khi hoàn thiện tích hợp thứ tự lớp.
  toast.info(`Nút "${label}" sẽ được nối logic thứ tự lớp ở bước sau.`);
}

function handleGroupPlaceholder(label: string) {
  // TODO(DRA-24): nối lệnh Group / Ungroup cùng Minh Khoa (DRA-24).
  toast.info(`Tính năng "${label}" đang được tích hợp cùng DRA-24.`);
}
</script>

<template>
  <div class="divide-y divide-[var(--border-default)]">
    <!-- THỨ TỰ LỚP (Z-ORDER) — chỉ dựng nút UI theo yêu cầu -->
    <section class="space-y-2 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Thứ tự lớp (Z-Order)
      </h3>
      <div class="grid grid-cols-2 gap-1.5">
        <button
          type="button"
          :disabled="disabled"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleZOrderPlaceholder('To Front')"
        >
          To Front
        </button>
        <button
          type="button"
          :disabled="disabled"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleZOrderPlaceholder('To Back')"
        >
          To Back
        </button>
        <button
          type="button"
          :disabled="disabled"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleZOrderPlaceholder('Bring Forward')"
        >
          Bring Forward
        </button>
        <button
          type="button"
          :disabled="disabled"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleZOrderPlaceholder('Send Backward')"
        >
          Send Backward
        </button>
      </div>
    </section>

    <!-- SIZE (KÍCH THƯỚC) -->
    <section class="space-y-2.5 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Size (Kích thước)
      </h3>
      <div class="grid grid-cols-2 gap-2">
        <label
          class="flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-60' : ''"
        >
          <span class="text-[11px] font-semibold text-[var(--text-secondary)]">W</span>
          <input
            v-model="drafts.width"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.width.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-xs font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('width')"
            @input="handleInput('width')"
            @blur="handleBlur('width')"
            @keydown="handleKeyDown($event, 'width')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
        </label>

        <label
          class="flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-60' : ''"
        >
          <span class="text-[11px] font-semibold text-[var(--text-secondary)]">H</span>
          <input
            v-model="drafts.height"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.height.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-xs font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('height')"
            @input="handleInput('height')"
            @blur="handleBlur('height')"
            @keydown="handleKeyDown($event, 'height')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">px</span>
        </label>
      </div>

      <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs">
        <input
          v-model="constrainProportions"
          type="checkbox"
          :disabled="disabled"
          class="accent-[var(--accent-primary)]"
        />
        <span>Constrain Proportions</span>
      </label>
    </section>

    <!-- POSITION & ANGLE -->
    <section class="space-y-2.5 p-3.5">
      <h3 class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        Position &amp; Angle
      </h3>
      <div class="grid grid-cols-2 gap-2">
        <label
          class="flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-60' : ''"
        >
          <span class="text-[11px] font-semibold text-[var(--text-secondary)]">X</span>
          <input
            v-model="drafts.x"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.x.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-xs font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('x')"
            @input="handleInput('x')"
            @blur="handleBlur('x')"
            @keydown="handleKeyDown($event, 'x')"
          />
        </label>

        <label
          class="flex items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-60' : ''"
        >
          <span class="text-[11px] font-semibold text-[var(--text-secondary)]">Y</span>
          <input
            v-model="drafts.y"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.y.mixed ? 'Mixed' : ''"
            class="w-full min-w-0 bg-transparent text-xs font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('y')"
            @input="handleInput('y')"
            @blur="handleBlur('y')"
            @keydown="handleKeyDown($event, 'y')"
          />
        </label>
      </div>

      <div class="grid grid-cols-3 gap-1.5">
        <label
          class="flex items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5 focus-within:border-[var(--accent-primary)] focus-within:bg-[var(--bg-app)]"
          :class="disabled ? 'opacity-60' : ''"
        >
          <input
            v-model="drafts.rotation"
            type="text"
            inputmode="numeric"
            :disabled="disabled"
            :placeholder="shared.rotation.mixed ? 'Mixed' : '0'"
            class="w-full min-w-0 bg-transparent text-xs font-medium tabular-nums outline-none disabled:cursor-not-allowed"
            @focus="handleFocus('rotation')"
            @input="handleInput('rotation')"
            @blur="handleBlur('rotation')"
            @keydown="handleKeyDown($event, 'rotation')"
          />
          <span class="text-[10px] text-[var(--text-secondary)]">°</span>
        </label>

        <button
          type="button"
          title="Lật ngang (Flip Horizontal)"
          :aria-pressed="isFlipH"
          :disabled="disabled"
          class="cursor-pointer rounded-md border px-2 py-1.5 text-xs font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isFlipH
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-app)] hover:bg-[var(--bg-surface)]'
          "
          @click="emit('update-style', { flipH: !isFlipH })"
        >
          Flip H
        </button>
        <button
          type="button"
          title="Lật dọc (Flip Vertical)"
          :aria-pressed="isFlipV"
          :disabled="disabled"
          class="cursor-pointer rounded-md border px-2 py-1.5 text-xs font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
          :class="
            isFlipV
              ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
              : 'border-[var(--border-default)] bg-[var(--bg-app)] hover:bg-[var(--bg-surface)]'
          "
          @click="emit('update-style', { flipV: !isFlipV })"
        >
          Flip V
        </button>
      </div>

      <p v-if="fieldError" role="alert" class="text-xs text-[var(--danger)]">
        {{ fieldError }}
      </p>
    </section>

    <!-- GROUP / UNGROUP -->
    <section class="p-3.5">
      <div class="grid grid-cols-2 gap-1.5">
        <button
          type="button"
          :disabled="disabled || nodes.length < 2"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleGroupPlaceholder('Group')"
        >
          Group
        </button>
        <button
          type="button"
          :disabled="disabled"
          class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
          @click="handleGroupPlaceholder('Ungroup')"
        >
          Ungroup
        </button>
      </div>
    </section>
  </div>
</template>
