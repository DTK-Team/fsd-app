/** Chặn thao tác ghi khi `canEdit=false` (FR-05). */
export function useEditGuard(canEdit: () => boolean) {
  function notify(_message: string): void {
    // Thông báo toast đã được tắt toàn ứng dụng.
  }

  /** true nếu được ghi; false nếu chỉ xem. */
  function ensureCanEdit(): boolean {
    return canEdit();
  }

  return { notify, ensureCanEdit };
}
