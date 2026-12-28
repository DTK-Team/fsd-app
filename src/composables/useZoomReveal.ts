import { nextTick, onBeforeUnmount, watch, type Ref, type ShallowRef } from "vue";
import Konva from "konva";
import type { ShapeNode } from "@fsd/contract";
import { isTooSmall } from "../lib/canvas/cull";
import { nodeBounds } from "../lib/canvas/frame";
import { REVEAL_FADE_MS, REVEAL_SPREAD_MS, revealDelays } from "../lib/canvas/reveal";

interface ZoomRevealOptions {
  scale: Readonly<Ref<number>>;
  nodes: Readonly<Ref<ShapeNode[]>>;
  /** Khối đang được vẽ, sau khi đã lọc theo camera. */
  rendered: Readonly<Ref<ShapeNode[]>>;
  /** Khối đã quá nhỏ nhưng còn phải vẽ cho tới khi mờ hết. */
  lingering: ShallowRef<ReadonlySet<string>>;
  isSelected: (id: string) => boolean;
  getLayer: () => Konva.Layer | null | undefined;
  /** Tâm khung nhìn theo toạ độ bản vẽ. */
  viewCenter: () => { x: number; y: number };
}

interface Fade {
  start: number;
  from: number;
  to: number;
  /** Độ đậm vốn có của khối, để trả lại đúng sau khi hiệu ứng xong. */
  base: number;
}

const centerOf = (node: ShapeNode) => ({
  x: node.x + node.width / 2,
  y: node.y + node.height / 2,
});

/**
 * Khối đổi giữa "quá nhỏ" và "thấy được" khi zoom thì mờ dần thay vì bật tắt:
 * phóng to hiện lan từ giữa ra ngoài, thu nhỏ tắt dần từ ngoài vào giữa.
 */
export function useZoomReveal(options: ZoomRevealOptions) {
  const { scale, nodes, rendered, lingering, isSelected, getLayer, viewCenter } = options;
  const fading = new Map<Konva.Node, Fade>();
  /** Đã mờ hết, chờ cả đợt xong rồi mới gỡ khỏi canvas. */
  const faded = new Map<Konva.Node, number>();

  // Một vòng lặp chung cho mọi khối: hàng nghìn Tween riêng lẻ sẽ nặng.
  const animation = new Konva.Animation(() => {
    const now = performance.now();
    let isHiding = false;
    for (const [shape, { start, from, to, base }] of fading) {
      const progress = Math.min(1, Math.max(0, (now - start) / REVEAL_FADE_MS));
      shape.opacity(from + (to - from) * progress);
      if (progress === 1 || !shape.getStage()) {
        fading.delete(shape);
        if (to === 0) faded.set(shape, base);
      } else if (to === 0) {
        isHiding = true;
      }
    }
    if (!isHiding && (faded.size > 0 || lingering.value.size > 0)) void release();
    if (fading.size === 0) animation.stop();
  });

  /** Gỡ các khối đã mờ hết; khối nào vẫn còn được vẽ (vừa được chọn) thì trả lại độ đậm. */
  async function release() {
    const done = [...faded];
    faded.clear();
    lingering.value = new Set();
    await nextTick();
    for (const [shape, base] of done) if (shape.getStage()) shape.opacity(base);
    getLayer()?.batchDraw();
  }

  /** Hiện dần lên, hoặc mờ dần về 0, từ mức hiện tại. */
  function fade(targets: ShapeNode[], appearing: boolean) {
    const layer = getLayer();
    if (!layer || targets.length === 0) return;
    const shapes = new Map(layer.getChildren().map((child) => [child.id(), child]));
    const delays = revealDelays(targets.map(centerOf), viewCenter());
    const startedAt = performance.now();
    targets.forEach((node, index) => {
      const shape = shapes.get(node.id);
      if (!shape) return;
      const running = fading.get(shape);
      const wasFaded = faded.get(shape);
      const base = running?.base ?? wasFaded ?? shape.opacity();
      faded.delete(shape);
      // Đang mờ dở thì đi tiếp từ mức đó; khối mới gắn vào để hiện thì bắt đầu từ 0.
      const from = running || wasFaded !== undefined || !appearing ? shape.opacity() : 0;
      shape.opacity(from);
      const delay = appearing ? delays[index] : REVEAL_SPREAD_MS - delays[index];
      fading.set(shape, { start: startedAt + delay, from, to: appearing ? base : 0, base });
    });
    animation.setLayers(layer);
    animation.start();
  }

  const isDrawable = (node: ShapeNode) => node.kind !== "frame" && !isSelected(node.id);

  // Chạy trước khi Vue vẽ lại, nên khối sắp bị lọc bỏ vẫn còn trên layer.
  watch(scale, async (now, before) => {
    if (now === before || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const crossed = (large: number, small: number) => (node: ShapeNode) => {
      const bounds = nodeBounds(node);
      return !isTooSmall(node, bounds, large) && isTooSmall(node, bounds, small);
    };
    if (now < before) {
      const layer = getLayer();
      if (!layer) return;
      const mounted = new Set(layer.getChildren().map((child) => child.id()));
      const hiding = nodes.value.filter(
        (node) => mounted.has(node.id) && isDrawable(node) && crossed(before, now)(node)
      );
      if (hiding.length === 0) return;
      lingering.value = new Set([...lingering.value, ...hiding.map((node) => node.id)]);
      fade(hiding, false);
      return;
    }
    await nextTick(); // chờ khối mới được gắn vào layer, trước khung hình kế tiếp
    fade(
      rendered.value.filter((node) => isDrawable(node) && crossed(now, before)(node)),
      true
    );
  });

  onBeforeUnmount(() => animation.stop());
}
