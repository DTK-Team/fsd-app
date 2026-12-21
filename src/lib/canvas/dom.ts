/** true nếu đích sự kiện là ô nhập liệu: phím tắt canvas không được chặn việc gõ chữ. */
export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}
