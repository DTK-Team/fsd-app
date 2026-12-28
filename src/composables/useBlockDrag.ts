import { shallowRef } from "vue";
import { DRAG_DATA_TYPE } from "../lib/canvas/tokens";

/** Khối đang được kéo từ thư viện hay thanh nhanh. `dragover` không đọc được dữ liệu kéo nên giữ ở đây. */
export const draggedBlockId = shallowRef<string | null>(null);

// Ảnh trong suốt thay cho ảnh chụp ô thư viện: canvas tự vẽ đúng khối thật dưới con trỏ.
const blankImage = typeof Image === "undefined" ? null : new Image();
if (blankImage) {
  blankImage.src = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
}

export function startBlockDrag(e: DragEvent, blockId: string) {
  if (!e.dataTransfer) return;
  e.dataTransfer.setData(DRAG_DATA_TYPE, blockId);
  e.dataTransfer.effectAllowed = "copy";
  if (blankImage) e.dataTransfer.setDragImage(blankImage, 0, 0);
  draggedBlockId.value = blockId;
  const end = () => (draggedBlockId.value = null);
  e.target?.addEventListener("dragend", end, { once: true });
  // Ô bị gỡ khỏi trang giữa chừng thì không có `dragend`: thả ra là dọn.
  window.addEventListener("drop", end, { once: true });
}
