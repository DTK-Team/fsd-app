<script setup lang="ts">
import { computed } from "vue";
import { CANVAS_COLORS } from "../../lib/canvas/tokens";
import type { Guide } from "../../lib/canvas/snapping";

const props = defineProps<{ guides: Guide[]; scale: number }>();

const COLOR = CANVAS_COLORS.accent;
const TICK_PX = 4;
/** Nét đứt cho cả đường căn hàng lẫn đoạn đo khoảng cách. */
const DASH_PX = 4;
const LABEL_PX = 11;

const shapes = computed(() => {
  const px = 1 / props.scale;
  const base = {
    stroke: COLOR,
    strokeWidth: px,
    dash: [DASH_PX * px, DASH_PX * px],
    listening: false,
    perfectDrawEnabled: false,
  };
  return props.guides.map((guide) => {
    const alongX = guide.axis === "x";
    if (guide.type === "line") {
      const { pos, from, to } = guide;
      return {
        line: { ...base, points: alongX ? [pos, from, pos, to] : [from, pos, to, pos] },
      };
    }
    // Đoạn đo có vạch chặn hai đầu và số px ở giữa.
    const { from, to, at, size } = guide;
    const tick = TICK_PX * px;
    const flat = [from, at - tick, from, at + tick, from, at, to, at, to, at - tick, to, at + tick];
    const points = alongX ? flat : flat.map((_, i) => flat[i % 2 === 0 ? i + 1 : i - 1]);
    const middle = (from + to) / 2;
    const width = 48 * px;
    return {
      line: { ...base, points },
      label: {
        x: (alongX ? middle : at + tick) - (alongX ? width / 2 : 0),
        y: alongX ? at + tick : middle - (LABEL_PX * px) / 2,
        width,
        align: alongX ? "center" : "left",
        text: String(Math.round(size)),
        fontSize: LABEL_PX * px,
        fill: COLOR,
        listening: false,
      },
    };
  });
});
</script>

<template>
  <v-group :config="{ listening: false }">
    <template v-for="(shape, index) in shapes" :key="index">
      <v-line :config="shape.line" />
      <v-text v-if="shape.label" :config="shape.label" />
    </template>
  </v-group>
</template>
