import { onBeforeUnmount, ref } from "vue";
import type Konva from "konva";
import type { Selection } from "./useSelection";

const MARQUEE_MIN_SIZE = 3;

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Kéo trên nền để chọn các khối visible giao với hộp. `hitTest` nhận hộp theo toạ độ bản vẽ. */
export function useMarquee(
  getLayer: () => Konva.Layer | null,
  selection: Selection,
  expand: (ids: string[]) => string[],
  hitTest: (box: Box) => string[]
) {
  const marquee = ref<Box | null>(null);
  let origin: { x: number; y: number } | null = null;
  let additive = false;

  function start(isAdditive: boolean) {
    const point = getLayer()?.getRelativePointerPosition();
    if (!point) return;
    origin = point;
    additive = isAdditive;
    marquee.value = { x: point.x, y: point.y, width: 0, height: 0 };
    window.addEventListener("mouseup", end);
  }

  function update() {
    const point = getLayer()?.getRelativePointerPosition();
    if (!origin || !point) return;
    marquee.value = {
      x: Math.min(origin.x, point.x),
      y: Math.min(origin.y, point.y),
      width: Math.abs(point.x - origin.x),
      height: Math.abs(point.y - origin.y),
    };
  }

  function end() {
    window.removeEventListener("mouseup", end);
    const box = marquee.value;
    marquee.value = null;
    origin = null;
    if (!box || box.width < MARQUEE_MIN_SIZE || box.height < MARQUEE_MIN_SIZE) return;
    const next = expand(hitTest(box));
    selection.select(additive ? [...new Set([...selection.ids.value, ...next])] : next);
  }

  onBeforeUnmount(() => window.removeEventListener("mouseup", end));
  return { marquee, start, update };
}
