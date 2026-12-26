import { READ_ONLY_MESSAGE } from "../lib/canvas/tokens";
import { notify as systemNotify } from "../lib/notify";

function splitSentence(message: string): { title: string; description?: string } {
  const trimmed = message.trim();
  const dotIndex = trimmed.indexOf(". ");
  if (dotIndex > 0 && dotIndex < trimmed.length - 2) {
    return {
      title: trimmed.slice(0, dotIndex),
      description: trimmed.slice(dotIndex + 2),
    };
  }
  return { title: trimmed.replace(/\.$/, "") };
}

/** Chặn thao tác ghi khi `canEdit=false` (FR-05). */
export function useEditGuard(canEdit: () => boolean) {
  function notify(message: string): void {
    const trimmed = message.trim();
    if (!trimmed) return;

    if (trimmed === READ_ONLY_MESSAGE) {
      systemNotify.readOnly();
      return;
    }

    if (trimmed.includes("bị khóa")) {
      if (trimmed.startsWith("Component")) {
        systemNotify.warning("Component đang bị khóa", {
          description: "Mở khóa component trong bảng Layers trước khi thao tác.",
          id: "guard:locked",
        });
      } else {
        systemNotify.locked();
      }
      return;
    }

    if (trimmed.startsWith("Không thể")) {
      const { title, description } = splitSentence(trimmed);
      systemNotify.error(title, {
        description: description ?? "Vui lòng thử lại sau giây lát.",
        id: `guard:error:${title}`,
      });
      return;
    }

    if (trimmed.startsWith("Khối này đã có")) {
      systemNotify.info("Khối đã có trong thanh nhanh", {
        description: trimmed,
        id: "guard:quickbar",
      });
      return;
    }

    const { title, description } = splitSentence(trimmed);
    systemNotify.warning(title, {
      description,
      id: `guard:warn:${title}`,
    });
  }

  /** true nếu được ghi; false nếu chỉ xem. */
  function ensureCanEdit(): boolean {
    return canEdit();
  }

  return { notify, ensureCanEdit };
}
