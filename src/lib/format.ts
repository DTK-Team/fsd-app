export const APP_VERSION = "0.1.0" as const;
export const COLOR_DEBOUNCE_MS = 50;
export const NUDGE_STEP = 1;
export const NUDGE_SHIFT_STEP = 10;

const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/;
const VALID_HEX_RE = /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

export function formatDateTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("vi-VN", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function toColorPickerHex(value: string, fallback: string): string {
  return HEX_COLOR_RE.test(value) ? value : fallback;
}

export function normalizeHexColor(raw: string): string | null {
  const trimmed = raw.trim();
  if (!VALID_HEX_RE.test(trimmed)) return null;
  return trimmed.toUpperCase();
}
