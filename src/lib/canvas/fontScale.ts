/** Tỉ lệ phóng cỡ chữ khi kéo giãn khung; kéo ngang đơn thuần (scaleY ≈ 1) giữ nguyên cỡ chữ. */
export function resizeFontFactor(scaleX: number, scaleY: number): number | null {
  if (!Number.isFinite(scaleX) || !Number.isFinite(scaleY) || scaleX <= 0 || scaleY <= 0) {
    return null;
  }
  if (Math.abs(scaleY - 1) <= 0.005) return null;
  return Math.abs(scaleX - 1) <= 0.005 ? scaleY : Math.min(scaleX, scaleY);
}
