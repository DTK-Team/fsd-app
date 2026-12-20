import { onBeforeUnmount, onMounted, ref } from "vue";
import type Konva from "konva";
import { ZOOM_MAX, ZOOM_MIN, ZOOM_STEP } from "../lib/canvas/tokens";

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

/** Pan/zoom thao tác thẳng trên stage; chỉ `scale` được đồng bộ sang Vue (qua rAF). */
interface SavedViewport {
  x: number;
  y: number;
  scale: number;
}

const isFiniteNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

export function useViewport(getStage: () => Konva.Stage | null, storageKey: string) {
  const scale = ref(1);
  const gridVisible = ref(true);
  const spaceHeld = ref(false);
  let rafId = 0;

  /** Lưu góc nhìn (cá nhân, chỉ trên máy này) để F5 không bị reset zoom/pan. */
  function persist() {
    const stage = getStage();
    if (!stage) return;
    const saved: SavedViewport = { x: stage.x(), y: stage.y(), scale: stage.scaleX() };
    try {
      localStorage.setItem(storageKey, JSON.stringify(saved));
    } catch {
      // localStorage bị chặn/đầy: bỏ qua, góc nhìn chỉ không được nhớ.
    }
  }

  function restore() {
    const stage = getStage();
    if (!stage) return;
    try {
      const raw = localStorage.getItem(storageKey);
      const saved: Partial<SavedViewport> | null = raw ? JSON.parse(raw) : null;
      if (!isFiniteNumber(saved?.x) || !isFiniteNumber(saved?.y) || !isFiniteNumber(saved?.scale)) {
        return;
      }
      const next = clamp(saved.scale);
      stage.scale({ x: next, y: next });
      stage.position({ x: saved.x, y: saved.y });
      stage.batchDraw();
      scale.value = next;
    } catch {
      // dữ liệu hỏng: dùng góc nhìn mặc định
    }
  }

  function syncScale() {
    if (rafId) return;
    rafId = requestAnimationFrame(() => {
      rafId = 0;
      const stage = getStage();
      if (stage) scale.value = stage.scaleX();
      persist();
    });
  }

  function clamp(value: number) {
    return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value));
  }

  /** Zoom giữ nguyên điểm `anchor` (toạ độ màn hình trong stage). */
  function zoomAt(anchor: { x: number; y: number }, nextScale: number) {
    const stage = getStage();
    if (!stage) return;
    const old = stage.scaleX();
    const next = clamp(nextScale);
    const world = { x: (anchor.x - stage.x()) / old, y: (anchor.y - stage.y()) / old };
    stage.scale({ x: next, y: next });
    stage.position({ x: anchor.x - world.x * next, y: anchor.y - world.y * next });
    stage.batchDraw();
    syncScale();
  }

  function stageCenter() {
    const stage = getStage();
    return { x: (stage?.width() ?? 0) / 2, y: (stage?.height() ?? 0) / 2 };
  }

  function onWheel(e: Konva.KonvaEventObject<WheelEvent>) {
    e.evt.preventDefault();
    const stage = getStage();
    const pointer = stage?.getPointerPosition();
    if (!stage || !pointer) return;
    const old = stage.scaleX();
    zoomAt(pointer, e.evt.deltaY > 0 ? old / ZOOM_STEP : old * ZOOM_STEP);
  }

  const zoomTo = (next: number) => zoomAt(stageCenter(), next);
  const zoomIn = () => zoomTo((getStage()?.scaleX() ?? 1) * ZOOM_STEP * ZOOM_STEP);
  const zoomOut = () => zoomTo((getStage()?.scaleX() ?? 1) / (ZOOM_STEP * ZOOM_STEP));

  function resetView() {
    const stage = getStage();
    if (!stage) return;
    stage.scale({ x: 1, y: 1 });
    stage.position({ x: 0, y: 0 });
    stage.batchDraw();
    syncScale();
  }

  function setSpace(held: boolean) {
    const stage = getStage();
    if (!stage || spaceHeld.value === held) return;
    spaceHeld.value = held;
    stage.draggable(held);
    stage.container().style.cursor = held ? "grab" : "";
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.code !== "Space" || e.repeat || isEditableTarget(document.activeElement)) return;
    e.preventDefault();
    setSpace(true);
  }
  const onKeyUp = (e: KeyboardEvent) => {
    if (e.code === "Space") setSpace(false);
  };
  const onBlur = () => setSpace(false);

  onMounted(() => {
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
  });
  onBeforeUnmount(() => {
    window.removeEventListener("keydown", onKeyDown);
    window.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", onBlur);
    cancelAnimationFrame(rafId);
  });

  return {
    scale,
    gridVisible,
    spaceHeld,
    restore,
    persist,
    onWheel,
    zoomTo,
    zoomIn,
    zoomOut,
    resetView,
  };
}
