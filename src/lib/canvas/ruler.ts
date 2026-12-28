export const RULER_SIZE = 20; // px màn hình, giống draw.io / Figma

/** Con trỏ của một người khác trong phòng, theo toạ độ vùng canvas (cùng hệ với hình con trỏ). */
export interface PeerPointer {
  id: string;
  name: string;
  x: number;
  y: number;
  color: string;
}

const MAJOR_STEPS = [10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000] as const;
const MIN_MAJOR_SCREEN_PX = 64;
const MIN_MINOR_SCREEN_PX = 6;

export type RulerTickKind = "major" | "medium" | "minor";

export interface RulerTick {
  /** Toạ độ trên thanh thước (px cục bộ tính từ mép bắt đầu của ruler canvas). */
  screen: number;
  /** Toạ độ thật trên canvas (px thế giới). */
  world: number;
  kind: RulerTickKind;
  label?: string;
}

export interface RulerStep {
  major: number;
  subdivisions: number;
}

/** Chọn bước vạch lớn và số vạch chia nhỏ sao cho chữ và vạch không dính vào nhau ở mọi mức zoom. */
export function rulerStep(scale: number): RulerStep {
  const safeScale = scale > 0 && Number.isFinite(scale) ? scale : 1;
  const major =
    MAJOR_STEPS.find((step) => step * safeScale >= MIN_MAJOR_SCREEN_PX) ??
    MAJOR_STEPS[MAJOR_STEPS.length - 1];

  let subdivisions = 1;
  for (const count of [10, 5, 4, 2]) {
    if (major % count === 0 && (major / count) * safeScale >= MIN_MINOR_SCREEN_PX) {
      subdivisions = count;
      break;
    }
  }
  return { major, subdivisions };
}

/** Định dạng nhãn số trên thước, tránh `-0` và sai số dấu phẩy động. */
export function formatRulerLabel(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  return rounded === 0 ? "0" : String(rounded);
}

/** Modulo luôn dương để phân loại đúng vạch chính/trung/nhỏ trên cả trục âm. */
function positiveMod(n: number, m: number): number {
  return ((n % m) + m) % m;
}

/**
 * Sinh danh sách vạch thước cho một trục.
 * `rulerStartPx` là vị trí bắt đầu của ruler canvas trong hệ toạ độ stage container (thường = RULER_SIZE).
 */
export function buildRulerTicks(
  rulerStartPx: number,
  stageOffset: number,
  scale: number,
  lengthPx: number
): RulerTick[] {
  if (!(scale > 0) || !(lengthPx > 0)) return [];
  const { major, subdivisions } = rulerStep(scale);
  const minor = major / subdivisions;
  const worldStart = (rulerStartPx - stageOffset) / scale;
  const worldEnd = (rulerStartPx + lengthPx - stageOffset) / scale;
  const firstIndex = Math.floor(worldStart / minor);
  const lastIndex = Math.ceil(worldEnd / minor);
  const ticks: RulerTick[] = [];

  for (let i = firstIndex; i <= lastIndex; i++) {
    const world = i * minor;
    const screen = world * scale + stageOffset - rulerStartPx;
    if (screen < -1 || screen > lengthPx + 1) continue;

    const rem = positiveMod(i, subdivisions);
    let kind: RulerTickKind = "minor";
    if (rem === 0) kind = "major";
    else if (subdivisions % 2 === 0 && rem === subdivisions / 2) kind = "medium";

    ticks.push(
      kind === "major"
        ? { screen, world, kind, label: formatRulerLabel(world) }
        : { screen, world, kind }
    );
  }
  return ticks;
}
