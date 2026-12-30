import { ref, watch, type Ref } from "vue";

/** Ẩn/hiện các khung nổi trên canvas: lựa chọn cá nhân, nhớ trên máy này, mặc định hiện. */
function panelFlag(storageKey: string, menuCommand: string): Ref<boolean> {
  let stored: string | null = null;
  try {
    stored = localStorage.getItem(storageKey);
  } catch {
    // localStorage bị chặn: coi như chưa chọn gì.
  }
  const visible = ref(stored !== "false");

  /** Đánh dấu lại mục trong menu gốc (macOS); trên web thì không có. */
  function syncNativeMenu(value: boolean) {
    const invoke = (
      globalThis as {
        __TAURI_INTERNALS__?: {
          invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
        };
      }
    ).__TAURI_INTERNALS__?.invoke;
    if (invoke) void invoke(menuCommand, { visible: value }).catch(() => undefined);
  }

  syncNativeMenu(visible.value);
  watch(visible, (value) => {
    try {
      localStorage.setItem(storageKey, String(value));
    } catch {
      // chỉ không nhớ được lựa chọn.
    }
    syncNativeMenu(value);
  });
  return visible;
}

export const quickBarVisible = panelFlag("fsd.canvas.quickBarVisible", "sync_quickbar_menu");
export const minimapVisible = panelFlag("fsd.canvas.minimapShown", "sync_minimap_menu");

export function toggleQuickBar(): void {
  quickBarVisible.value = !quickBarVisible.value;
}

export function toggleMinimap(): void {
  minimapVisible.value = !minimapVisible.value;
}
