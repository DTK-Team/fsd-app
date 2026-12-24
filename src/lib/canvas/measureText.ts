import Konva from "konva";

export interface TextMeasureInput {
  text: string;
  width: number;
  height: number;
  fontFamily: string;
  fontSize: number;
  fontStyle: string;
  wrap: string;
  ellipsis: boolean;
}

export interface TextBounds {
  width: number;
  height: number;
}

const MAX_CACHE_ENTRIES = 256;
const measureCache = new Map<string, TextBounds>();
let probeText: Konva.Text | null = null;

function buildMeasureKey(input: TextMeasureInput): string {
  return [
    input.text,
    input.width,
    input.fontFamily,
    input.fontSize,
    input.fontStyle,
    input.wrap,
    input.ellipsis ? "1" : "0",
  ].join("\u001f");
}

/**
 * Measures rendered Konva text bounds using a single reused Konva.Text probe
 * and a bounded cache to avoid per-computed allocations on large canvases.
 */
export function measureTextBounds(input: TextMeasureInput): TextBounds {
  const key = buildMeasureKey(input);
  const cached = measureCache.get(key);
  if (cached) {
    return {
      width: Math.min(input.width, cached.width),
      height: Math.min(input.height, cached.height),
    };
  }

  probeText ??= new Konva.Text();
  probeText.setAttrs({
    text: input.text,
    width: input.width,
    height: input.height,
    fontFamily: input.fontFamily,
    fontSize: input.fontSize,
    fontStyle: input.fontStyle,
    wrap: input.wrap,
    ellipsis: input.ellipsis,
  });

  const lines = probeText.textArr;
  const maxLineW = lines.reduce((max, line) => Math.max(max, line.width), 0);
  const rawHeight = Math.max(1, lines.length) * probeText.fontSize() * probeText.lineHeight();
  const measured: TextBounds = { width: maxLineW, height: rawHeight };

  if (measureCache.size >= MAX_CACHE_ENTRIES) {
    const oldestKey = measureCache.keys().next().value;
    if (oldestKey !== undefined) measureCache.delete(oldestKey);
  }
  measureCache.set(key, measured);

  return {
    width: Math.min(input.width, measured.width),
    height: Math.min(input.height, measured.height),
  };
}
