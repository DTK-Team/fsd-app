import Konva from "konva";
import type { ShapeNode, ShapeStyle } from "@fsd/contract";
import { ICON_FONT_FAMILY } from "./blocks/icons";
import { groupOf } from "./membership";
import { MAX_NODE_SIZE, MIN_NODE_SIZE } from "./tokens";

export const MIN_RESPONSIVE_FONT_SIZE = 8;
export const MAX_RESPONSIVE_FONT_SIZE = 256;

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

let autoProbeText: Konva.Text | null = null;

/** Khối chữ đơn lẻ (không thuộc component ghép, không phải icon): khung tự ôm chữ và kéo khung thì phóng chữ theo. */
export function isResponsiveTextNode(node: ShapeNode | undefined | null): boolean {
  return Boolean(
    node && node.kind === "text" && !groupOf(node) && node.style.fontFamily !== ICON_FONT_FAMILY
  );
}

/** Tính cỡ chữ mới khi kéo giãn khung văn bản theo tỉ lệ `scale`. */
export function scaleFontSize(currentFontSize: number, scale: number): number {
  const base = Number.isFinite(currentFontSize) && currentFontSize > 0 ? currentFontSize : 16;
  const factor = Number.isFinite(scale) && scale > 0 ? scale : 1;
  return Math.max(
    MIN_RESPONSIVE_FONT_SIZE,
    Math.min(MAX_RESPONSIVE_FONT_SIZE, Math.round(base * factor))
  );
}

function buildFontStyle(style: Pick<ShapeStyle, "fontBold" | "fontItalic">): string {
  const parts: string[] = [];
  if (style.fontBold) parts.push("bold");
  if (style.fontItalic) parts.push("italic");
  return parts.length > 0 ? parts.join(" ") : "normal";
}

const clampDim = (value: number, min = MIN_NODE_SIZE) =>
  Math.min(MAX_NODE_SIZE, Math.max(min, value));

/** Đo kích thước khung sát khít theo nội dung chữ và `fontSize` (tự động khớp 1 dòng = `fontSize`). */
export function measureAutoTextSize(
  rawText: string,
  style: Pick<ShapeStyle, "fontSize" | "fontFamily" | "fontBold" | "fontItalic">
): TextBounds {
  const fontSize = Math.max(MIN_RESPONSIVE_FONT_SIZE, style.fontSize || 16);
  const sample = rawText.length > 0 ? rawText : "Text";

  if (typeof document === "undefined") {
    const lines = sample.split("\n");
    const maxChars = lines.reduce((max, line) => Math.max(max, line.length), 1);
    return {
      width: clampDim(Math.ceil(maxChars * fontSize * 0.6) + 2),
      height: clampDim(Math.ceil(lines.length * fontSize), fontSize),
    };
  }

  autoProbeText ??= new Konva.Text();
  autoProbeText.setAttrs({
    text: sample,
    width: undefined,
    height: undefined,
    wrap: "none",
    ellipsis: false,
    fontFamily: style.fontFamily ?? "Inter, system-ui, sans-serif",
    fontSize,
    fontStyle: buildFontStyle(style),
  });

  const lines = autoProbeText.textArr;
  const maxLineW = lines.reduce((max, line) => Math.max(max, line.width), 0);
  const lineCount = Math.max(1, lines.length);
  const rawHeight = lineCount * autoProbeText.fontSize() * autoProbeText.lineHeight();
  return {
    width: clampDim(Math.ceil(maxLineW) + 2),
    height: clampDim(Math.ceil(rawHeight), fontSize),
  };
}

/** Đo chiều cao khung khi giữ cố định chiều rộng `width` và tự xuống dòng (word wrap). */
export function measureWrappedTextHeight(
  rawText: string,
  width: number,
  style: Pick<ShapeStyle, "fontSize" | "fontFamily" | "fontBold" | "fontItalic">
): number {
  const fontSize = Math.max(MIN_RESPONSIVE_FONT_SIZE, style.fontSize || 16);
  const safeWidth = clampDim(width);
  const sample = rawText.length > 0 ? rawText : "Text";

  if (typeof document === "undefined") {
    const charsPerLine = Math.max(1, Math.floor(safeWidth / (fontSize * 0.6)));
    const totalLines = sample
      .split("\n")
      .reduce((sum, line) => sum + Math.max(1, Math.ceil(line.length / charsPerLine)), 0);
    return clampDim(Math.ceil(totalLines * fontSize), fontSize);
  }

  autoProbeText ??= new Konva.Text();
  autoProbeText.setAttrs({
    text: sample,
    width: safeWidth,
    height: undefined,
    wrap: "word",
    ellipsis: false,
    fontFamily: style.fontFamily ?? "Inter, system-ui, sans-serif",
    fontSize,
    fontStyle: buildFontStyle(style),
  });

  const lineCount = Math.max(1, autoProbeText.textArr.length);
  const rawHeight = lineCount * autoProbeText.fontSize() * autoProbeText.lineHeight();
  return clampDim(Math.ceil(rawHeight), fontSize);
}

/**
 * Nếu khung trước đó đã bị thu hẹp để xuống dòng (`currentWidth` nhỏ hơn độ rộng tự nhiên),
 * giữ nguyên chiều ngang người dùng đã kéo và chỉ tự giãn chiều cao; ngược lại ôm sát toàn bộ chữ.
 */
export function fitTextSizePreservingWrap(
  nextText: string,
  prevText: string,
  currentWidth: number,
  nextStyle: Pick<ShapeStyle, "fontSize" | "fontFamily" | "fontBold" | "fontItalic">,
  prevStyle: Pick<ShapeStyle, "fontSize" | "fontFamily" | "fontBold" | "fontItalic"> = nextStyle
): TextBounds {
  const prevNatural = measureAutoTextSize(prevText, prevStyle);
  const wasWrapped = currentWidth < prevNatural.width - 4;
  if (wasWrapped) {
    return {
      width: clampDim(Math.round(currentWidth)),
      height: measureWrappedTextHeight(nextText, currentWidth, nextStyle),
    };
  }
  return measureAutoTextSize(nextText, nextStyle);
}
