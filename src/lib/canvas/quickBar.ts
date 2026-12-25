/** Thanh khối nhanh: danh sách id khối theo thứ tự phím 1, 2, … 9, 0. */
export const QUICK_SLOT_MAX = 10;

export const quickKeyLabel = (index: number) => String((index + 1) % 10);

/** Phím số (hàng trên hoặc bàn phím số) => vị trí ô; theo vị trí phím nên không phụ thuộc bộ gõ. */
export function slotForKey(code: string): number | null {
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1];
  return digit === undefined ? null : (Number(digit) + 9) % 10;
}

/**
 * Đặt khối vào ô `index` (null: thêm ô mới ở cuối). Mỗi khối chỉ nằm ở một ô: đặt khối đã có sang ô
 * khác thì hai ô đổi chỗ. Không có gì thay đổi thì trả lại đúng mảng cũ.
 */
export function assignSlot(
  slots: readonly string[],
  index: number | null,
  blockId: string
): readonly string[] {
  const from = slots.indexOf(blockId);
  if (index === null) {
    return from >= 0 || slots.length >= QUICK_SLOT_MAX ? slots : [...slots, blockId];
  }
  if (from === index || !(index in slots)) return slots;
  return slots.map((id, i) => (i === index ? blockId : i === from ? slots[index] : id));
}

/** Đọc danh sách đã lưu; bỏ khối không còn tồn tại, trùng, hoặc quá 10 ô. */
export function parseSlots(raw: string | null, exists: (id: string) => boolean): string[] {
  if (!raw) return [];
  try {
    const saved: unknown = JSON.parse(raw);
    if (!Array.isArray(saved)) return [];
    const ids = saved.filter((id): id is string => typeof id === "string" && exists(id));
    return [...new Set(ids)].slice(0, QUICK_SLOT_MAX);
  } catch {
    return [];
  }
}
