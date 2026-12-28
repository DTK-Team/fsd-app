/** Loại ảnh nhận vào; đuôi tệp trùng danh sách backend chấp nhận. */
export const IMAGE_TYPES: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
};
export const MAX_IMAGE_BYTES = 10 * 1024 * 1024;

export function imageMimeOf(assetRef: string): string {
  const ext = assetRef.slice(assetRef.lastIndexOf(".") + 1).toLowerCase();
  return Object.keys(IMAGE_TYPES).find((type) => IMAGE_TYPES[type] === ext) ?? "image/png";
}

/** Phần ảnh gốc được giữ lại để phủ kín khung mà không méo (cắt đều hai bên). */
export function coverCrop(
  image: { width: number; height: number },
  box: { width: number; height: number }
): { x: number; y: number; width: number; height: number } {
  const scale = Math.max(box.width / image.width, box.height / image.height);
  if (!Number.isFinite(scale) || scale <= 0) return { x: 0, y: 0, ...image };
  const width = box.width / scale;
  const height = box.height / scale;
  return { x: (image.width - width) / 2, y: (image.height - height) / 2, width, height };
}
