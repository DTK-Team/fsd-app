/** Một trục cuộn, tính bằng px màn hình đã nhân zoom. `view` là mép đầu của khung nhìn. */
export interface ScrollAxis {
  contentStart: number;
  contentEnd: number;
  view: number;
  viewSize: number;
}

export interface ScrollRange {
  min: number;
  max: number;
}

const KEEP_VISIBLE = 80; // phần nội dung luôn còn thấy khi cuộn tới cuối
const MIN_THUMB = 32;
const LINE_HEIGHT = 40; // chuột báo theo "dòng" thay vì px (Firefox)

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** Vùng cuộn được: quanh nội dung, và luôn chứa chỗ đang xem (có thể đã kéo tay ra rất xa). */
export function scrollRange(axis: ScrollAxis): ScrollRange {
  const margin = Math.max(0, axis.viewSize - KEEP_VISIBLE);
  return {
    min: Math.min(axis.contentStart - margin, axis.view),
    max: Math.max(axis.contentEnd + margin, axis.view + axis.viewSize),
  };
}

export function clampView(view: number, viewSize: number, range: ScrollRange): number {
  return clamp(view, range.min, Math.max(range.min, range.max - viewSize));
}

/** Vị trí và độ dài con trượt trên rãnh dài `track`. */
export function thumbOf(view: number, viewSize: number, range: ScrollRange, track: number) {
  const total = range.max - range.min;
  const free = total - viewSize;
  if (track <= 0 || total <= 0 || free <= 0) return { offset: 0, size: Math.max(0, track) };
  const size = Math.min(track, Math.max(MIN_THUMB, (viewSize / total) * track));
  return { offset: clamp((view - range.min) / free, 0, 1) * (track - size), size };
}

/** Ngược của `thumbOf`: con trượt ở `offset` thì khung nhìn ở đâu. */
export function viewAtThumb(
  offset: number,
  thumbSize: number,
  viewSize: number,
  range: ScrollRange,
  track: number
): number {
  const room = track - thumbSize;
  if (room <= 0) return range.min;
  return range.min + clamp(offset / room, 0, 1) * Math.max(0, range.max - range.min - viewSize);
}

/** Quãng cuộn (px) của một lần lăn; Shift + lăn thì cuộn ngang. */
export function wheelDelta(
  e: Pick<WheelEvent, "deltaX" | "deltaY" | "deltaMode" | "shiftKey">,
  page: { width: number; height: number }
): { x: number; y: number } {
  const unitX = e.deltaMode === 1 ? LINE_HEIGHT : e.deltaMode === 2 ? page.width : 1;
  const unitY = e.deltaMode === 1 ? LINE_HEIGHT : e.deltaMode === 2 ? page.height : 1;
  if (e.shiftKey && e.deltaX === 0) return { x: e.deltaY * unitX, y: 0 };
  return { x: e.deltaX * unitX, y: e.deltaY * unitY };
}
