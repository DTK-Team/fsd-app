import { onBeforeUnmount, onMounted } from "vue";
import { isEditableTarget } from "../lib/canvas/dom";
import { slotForKey } from "../lib/canvas/quickBar";
import { toolForKey, type ToolId } from "../lib/canvas/tools";

export interface ShortcutActions {
  copy(): void;
  paste(): void;
  duplicate(): void;
  remove(): void;
  forward(): void;
  backward(): void;
  undo?(): void;
  redo?(): void;
  escape(): void;
  selectTool(tool: ToolId): void;
  /** Phím 1…9, 0: khối ở ô tương ứng trên thanh khối nhanh. */
  selectSlot(index: number): void;
  /** Backspace do bộ gõ tự gửi, không phải người dùng muốn xóa. */
  isImeBackspace(): boolean;
}

const IME_REPLACE_DELAY = 40; // ms
const VK_PACKET = 231; // Windows: chữ Unicode do phần mềm gửi, không phải phím thật
const isInjectedChar = (e: KeyboardEvent) =>
  e.keyCode === VK_PACKET || (e.key.length === 1 && e.key > "\u007f");

/** Mod = Ctrl (Windows) hoặc Cmd (macOS). Bỏ qua khi đang gõ hoặc đang compose IME. */
export function useShortcuts(actions: ShortcutActions) {
  let removeTimer: ReturnType<typeof setTimeout> | undefined;

  function onKeyDown(e: KeyboardEvent) {
    if (isInjectedChar(e)) clearTimeout(removeTimer);
    if (e.isComposing || e.keyCode === 229 || isEditableTarget(e.target)) return;
    const mod = e.ctrlKey || e.metaKey;

    if (!mod) {
      if (e.key === "Backspace") {
        if (!actions.isImeBackspace()) run(e, removeUnlessIme);
      } else if (e.key === "Delete") run(e, actions.remove);
      else if (e.key === "Escape") actions.escape();
      else if (!e.shiftKey && !e.altKey && !e.repeat) {
        const tool = toolForKey(e.code);
        const slot = slotForKey(e.code);
        if (tool) run(e, () => actions.selectTool(tool));
        else if (slot !== null) run(e, () => actions.selectSlot(slot));
      }
      return;
    }
    if (e.altKey) return;
    if (e.code === "KeyZ") {
      if (e.shiftKey) {
        if (actions.redo) run(e, actions.redo);
      } else if (actions.undo) {
        run(e, actions.undo);
      }
      return;
    }
    if (!e.shiftKey && e.code === "KeyY" && e.ctrlKey && !e.metaKey) {
      if (actions.redo) run(e, actions.redo);
      return;
    }
    // Bring to Front / Send to Back chưa có phím tắt (chỉ ở menu).
    if (e.shiftKey) return;
    if (e.code === "BracketRight") return run(e, actions.forward);
    if (e.code === "BracketLeft") return run(e, actions.backward);
    if (e.code === "KeyC") run(e, actions.copy);
    else if (e.code === "KeyV") run(e, actions.paste);
    else if (e.code === "KeyD") run(e, actions.duplicate); // chặn "bookmark" của trình duyệt
  }

  /** Bộ gõ thay "a1" bằng Backspace + "á": chờ xem có chữ đi liền sau Backspace không rồi mới xóa. */
  function removeUnlessIme() {
    clearTimeout(removeTimer);
    removeTimer = setTimeout(actions.remove, IME_REPLACE_DELAY);
  }

  function run(e: KeyboardEvent, action: () => void) {
    e.preventDefault();
    action();
  }

  onMounted(() => window.addEventListener("keydown", onKeyDown));
  onBeforeUnmount(() => {
    window.removeEventListener("keydown", onKeyDown);
    clearTimeout(removeTimer);
  });
}
