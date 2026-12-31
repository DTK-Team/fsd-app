import type { Locale } from "../composables/useLocale";

export const COLOR_DEBOUNCE_MS = 50;
export const NUDGE_STEP = 1;
export const NUDGE_SHIFT_STEP = 10;

const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/;
const VALID_HEX_RE = /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

export function formatDateTime(iso: string, locale: Locale = "vi"): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(locale === "en" ? "en-US" : "vi-VN", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatRelativeTime(iso: string, nowMs = Date.now(), locale: Locale = "vi"): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const diffMs = Math.max(0, nowMs - date.getTime());
  const isEn = locale === "en";
  if (diffMs < 60_000) return isEn ? "Just now" : "Vừa xong";
  const mins = Math.floor(diffMs / 60_000);
  if (mins < 60) {
    return isEn ? (mins === 1 ? "1 min ago" : `${mins} mins ago`) : `${mins} phút trước`;
  }
  const hours = Math.floor(mins / 60);
  if (hours < 24) {
    return isEn ? (hours === 1 ? "1 hour ago" : `${hours} hours ago`) : `${hours} giờ trước`;
  }
  const days = Math.floor(hours / 24);
  if (days === 1) return isEn ? "Yesterday" : "Hôm qua";
  if (days < 7) return isEn ? `${days} days ago` : `${days} ngày trước`;
  const weeks = Math.floor(days / 7);
  if (weeks < 5) {
    return isEn ? (weeks === 1 ? "1 week ago" : `${weeks} weeks ago`) : `${weeks} tuần trước`;
  }
  return formatDateTime(iso, locale);
}

export function toColorPickerHex(value: string, fallback: string): string {
  const trimmed = value.trim();
  if (HEX_COLOR_RE.test(trimmed)) return trimmed.toUpperCase();
  if (VALID_HEX_RE.test(trimmed) && trimmed.length === 4) {
    const [, r, g, b] = trimmed;
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return fallback;
}

export function normalizeHexColor(raw: string): string | null {
  const trimmed = raw.trim();
  if (!VALID_HEX_RE.test(trimmed)) return null;
  return trimmed.toUpperCase();
}
