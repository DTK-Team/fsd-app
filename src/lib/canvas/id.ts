/** Tạo id duy nhất. WebView cũ có thể thiếu crypto.randomUUID nên có đường dự phòng. */
export function makeId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `id-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}
