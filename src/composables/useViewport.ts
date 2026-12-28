import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type Konva from "konva";
import { isEditableTarget } from "../lib/canvas/dom";
import type { Bounds } from "../lib/canvas/frame";
import { clampView, scrollRange, wheelDelta, type ScrollAxis } from "../lib/canvas/scroll";
import { ZOOM_MAX, ZOOM_MIN, ZOOM_STEP } from "../lib/canvas/tokens";

interface SavedViewport {
  x: number;
  y: number;
  scale: number;
}

const isFiniteNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

const FIT_PADDING = 80; // px màn hình, chừa chỗ cho thanh công cụ
const GRID_VISIBLE_STORAGE_KEY = "fsd.canvas.gridVisible";
const RULER_VISIBLE_STORAGE_KEY = "fsd.canvas.rulerVisible";

function readStoredFlag(key: string): boolean {
  try {
    return localStorage.getItem(key) === "true";
  } catch {
    return false;
  }
}

function saveStoredFlag(key: string, visible: boolean): void {
  try {
    localStorage.setItem(key, String(visible));
  } catch {
    // localStorage bị chặn/đầy: bỏ qua.
  }
}

function invokeNativeMenuSync(command: string, visible: boolean): void {
  const invoke = (
    globalThis as {
      __TAURI_INTERNALS__?: {
        invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
      };
    }
  ).__TAURI_INTERNALS__?.invoke;
  if (!invoke) return;
  void invoke(command, { visible }).catch(() => undefined);
}

const gridVisible = ref(readStoredFlag(GRID_VISIBLE_STORAGE_KEY));
invokeNativeMenuSync("sync_grid_menu", gridVisible.value);
watch(gridVisible, (visible) => {
  saveStoredFlag(GRID_VISIBLE_STORAGE_KEY, visible);
  invokeNativeMenuSync("sync_grid_menu", visible);
});

export function toggleGrid(): void {
  gridVisible.value = !gridVisible.value;
}

export function useGrid() {
  return {
    gridVisible,
    toggleGrid,
  };
}

const rulerVisible = ref(readStoredFlag(RULER_VISIBLE_STORAGE_KEY));
invokeNativeMenuSync("sync_ruler_menu", rulerVisible.value);
watch(rulerVisible, (visible) => {
  saveStoredFlag(RULER_VISIBLE_STORAGE_KEY, visible);
  invokeNativeMenuSync("sync_ruler_menu", visible);
});

export function toggleRuler(): void {
  rulerVisible.value = !rulerVisible.value;
}

export function useRuler() {
  return {
    rulerVisible,
    toggleRuler,
  };
}

/** Pan/zoom thao tác thẳng trên stage; `scale` và `position` được đồng bộ sang Vue (qua rAF). */
const PAN_DURATION_MS = 350;

export function useViewport(
  getStage: () => Konva.Stage | null,
  storageKey: string,
  /** Hộp bao nội dung (toạ độ canvas), để biết cuộn được tới đâu; null khi board trống. */
  getContent: () => Bounds | null
) {
  const scale = ref(1);
  const position = ref({ x: 0, y: 0 });
  const spaceHeld = ref(false);
  /** Công cụ Bàn tay đang bật: kéo nền để dời khung nhìn mà không cần giữ Space. */
  const handActive = ref(false);
  const panning = computed(() => spaceHeld.value || handActive.value);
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
    stage.on("xChange yChange scaleXChange widthChange heightChange", syncView);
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
    } catch {
      // dữ liệu hỏng: dùng góc nhìn mặc định
    }
  }

  function syncView() {
    if (rafId) return;
    rafId = requestAnimationFrame(() => {
      rafId = 0;
      const stage = getStage();
      if (stage) {
        scale.value = stage.scaleX();
        position.value = { x: stage.x(), y: stage.y() };
      }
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
  }

  function stageCenter() {
    const stage = getStage();
    return { x: (stage?.width() ?? 0) / 2, y: (stage?.height() ?? 0) / 2 };
  }

  function axisOf(stage: Konva.Stage, side: "x" | "y"): ScrollAxis {
    const s = stage.scaleX();
    const viewSize = side === "x" ? stage.width() : stage.height();
    const content = getContent();
    // Board trống: coi như có một trang đúng bằng khung nhìn.
    if (!content) return { contentStart: 0, contentEnd: viewSize, view: -stage[side](), viewSize };
    return {
      contentStart: (side === "x" ? content.left : content.top) * s,
      contentEnd: (side === "x" ? content.right : content.bottom) * s,
      view: -stage[side](),
      viewSize,
    };
  }

  /** Dữ liệu cho hai thanh cuộn. */
  const scrollAxes = computed(() => {
    const stage = getStage();
    // `position`/`scale` đổi thì tính lại; số đo lấy thẳng từ stage.
    if (!stage || !position.value || !scale.value) return null;
    return { x: axisOf(stage, "x"), y: axisOf(stage, "y") };
  });

  function scrollTo(side: "x" | "y", view: number) {
    const stage = getStage();
    if (!stage) return;
    stage[side](-view);
    stage.batchDraw();
  }

  function scrollBy(delta: { x: number; y: number }) {
    const stage = getStage();
    if (!stage) return;
    for (const side of ["x", "y"] as const) {
      if (delta[side] === 0) continue;
      const axis = axisOf(stage, side);
      scrollTo(side, clampView(axis.view + delta[side], axis.viewSize, scrollRange(axis)));
    }
  }

  /** Lăn: cuộn dọc như trang web, Shift + lăn: cuộn ngang, Ctrl/Cmd + lăn (hoặc chụm hai ngón): zoom. */
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const stage = getStage();
    if (!stage) return;
    if (e.ctrlKey || e.metaKey) {
      stage.setPointersPositions(e);
      const pointer = stage.getPointerPosition();
      const old = stage.scaleX();
      if (pointer && e.deltaY !== 0) {
        zoomAt(pointer, e.deltaY > 0 ? old / ZOOM_STEP : old * ZOOM_STEP);
      }
      return;
    }
    scrollBy(wheelDelta(e, { width: stage.width(), height: stage.height() }));
  }

  let panFrame = 0;

  /** Trượt khung nhìn để `point` (toạ độ màn hình trong stage) về giữa; tự dừng nếu người dùng cuộn hay zoom. */
  function panToCenter(point: { x: number; y: number }) {
    const stage = getStage();
    if (!stage) return;
    cancelAnimationFrame(panFrame);
    const from = stage.position();
    const center = stageCenter();
    const delta = { x: center.x - point.x, y: center.y - point.y };
    let last = from;
    let startedAt: number | null = null;
    const step = (now: number) => {
      if (stage.x() !== last.x || stage.y() !== last.y) return;
      startedAt ??= now;
      const t = Math.min(1, (now - startedAt) / PAN_DURATION_MS);
      const eased = t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      last = { x: from.x + delta.x * eased, y: from.y + delta.y * eased };
      stage.position(last);
      stage.batchDraw();
      if (t < 1) panFrame = requestAnimationFrame(step);
    };
    panFrame = requestAnimationFrame(step);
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
  }

  /** Đưa vùng `bounds` vào giữa khung nhìn; không phóng to quá 100%. */
  function fitTo(bounds: Bounds) {
    const stage = getStage();
    if (!stage) return;
    const width = Math.max(1, bounds.right - bounds.left);
    const height = Math.max(1, bounds.bottom - bounds.top);
    const next = clamp(
      Math.min(
        1,
        (stage.width() - FIT_PADDING * 2) / width,
        (stage.height() - FIT_PADDING * 2) / height
      )
    );
    stage.scale({ x: next, y: next });
    stage.position({
      x: stage.width() / 2 - ((bounds.left + bounds.right) / 2) * next,
      y: stage.height() / 2 - ((bounds.top + bounds.bottom) / 2) * next,
    });
    stage.batchDraw();
  }

  watch(
    panning,
    (active) => {
      const stage = getStage();
      if (!stage) return;
      stage.draggable(active);
      stage.container().style.cursor = active ? "grab" : "";
    },
    { flush: "sync" }
  );

  function onKeyDown(e: KeyboardEvent) {
    if (e.code !== "Space" || e.repeat || isEditableTarget(document.activeElement)) return;
    e.preventDefault();
    spaceHeld.value = true;
  }
  const onKeyUp = (e: KeyboardEvent) => {
    if (e.code === "Space") spaceHeld.value = false;
  };
  const onBlur = () => {
    spaceHeld.value = false;
  };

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
    position,
    scrollAxes,
    scrollTo,
    scrollBy,
    gridVisible,
    rulerVisible,
    handActive,
    panning,
    restore,
    persist,
    onWheel,
    zoomTo,
    panToCenter,
    zoomIn,
    zoomOut,
    resetView,
    fitTo,
  };
}
