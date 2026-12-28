/**
 * Trong app Tauri, webview giữ sự kiện kéo thả cho việc thả file từ ngoài vào (mở `.fsd`),
 * nên kéo thả HTML5 bên trong giao diện không chạy. Ở đây dựng lại các sự kiện đó từ chuột,
 * để mọi chỗ đang dùng `draggable` / `dragover` / `drop` chạy giống nhau trên Windows và macOS.
 */

/** Nhích chuột quá chừng này mới tính là kéo, để bấm thường vẫn là bấm. */
const START_DISTANCE_PX = 4;

interface Drag {
  source: HTMLElement;
  startX: number;
  startY: number;
  /** null khi mới nhấn chuột, chưa thành kéo. */
  data: DataTransfer | null;
  over: Element | null;
  canDrop: boolean;
  /** Bản sao của thứ đang kéo, đi theo chuột. */
  ghost: HTMLElement | null;
}

/** Trình duyệt tự vẽ hình đi theo chuột khi kéo thật; ở đây phải tự sao chép phần tử đang kéo. */
function createGhost(source: HTMLElement): HTMLElement {
  const { width, height } = source.getBoundingClientRect();
  const ghost = source.cloneNode(true) as HTMLElement;
  ghost.removeAttribute("id");
  ghost.removeAttribute("draggable");
  ghost.setAttribute("aria-hidden", "true");
  Object.assign(ghost.style, {
    position: "fixed",
    left: "0",
    top: "0",
    width: `${width}px`,
    height: `${height}px`,
    margin: "0",
    pointerEvents: "none", // để `elementFromPoint` thấy được chỗ thả bên dưới
    zIndex: "1000",
    opacity: "0.92",
    background: "var(--bg-app)",
    borderRadius: "8px",
    boxShadow: "0 8px 24px rgba(0, 0, 0, 0.18)",
  });
  document.body.appendChild(ghost);
  return ghost;
}

export function installPointerDnd(): () => void {
  let drag: Drag | null = null;

  function fire(type: string, target: Element, e: MouseEvent, related: Element | null = null) {
    const event = new DragEvent(type, {
      bubbles: true,
      cancelable: true,
      composed: true,
      dataTransfer: drag!.data,
      clientX: e.clientX,
      clientY: e.clientY,
      screenX: e.screenX,
      screenY: e.screenY,
      ctrlKey: e.ctrlKey,
      metaKey: e.metaKey,
      shiftKey: e.shiftKey,
      altKey: e.altKey,
      relatedTarget: related,
    });
    target.dispatchEvent(event);
    return event.defaultPrevented;
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || e.pointerType === "touch") return;
    const el = e.target as Element | null;
    // Kéo trong ô nhập là bôi đen chữ, không phải kéo cả dòng.
    if (
      !el ||
      el.closest('input, textarea, select, [contenteditable="true"], [contenteditable=""]')
    ) {
      return;
    }
    const source = el.closest<HTMLElement>('[draggable="true"]');
    if (!source) return;
    // Nút con (khóa, ẩn, thu gọn) rung tay không được biến thành kéo dòng.
    const control = el.closest("button, a");
    if (control && control !== source && source.contains(control)) return;
    drag = {
      source,
      startX: e.clientX,
      startY: e.clientY,
      data: null,
      over: null,
      canDrop: false,
      ghost: null,
    };
  }

  function onPointerMove(e: PointerEvent) {
    if (!drag) return;
    if (!drag.data) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < START_DISTANCE_PX) return;
      drag.data = new DataTransfer();
      // Chỗ gọi `setDragImage` đã tự lo hình kéo (thư viện khối vẽ hình trên canvas).
      let hasOwnImage = false;
      drag.data.setDragImage = () => {
        hasOwnImage = true;
      };
      // Sao chép trước khi `dragstart` làm mờ phần tử gốc.
      const ghost = createGhost(drag.source);
      if (fire("dragstart", drag.source, e)) {
        ghost.remove();
        drag = null;
        return;
      }
      if (hasOwnImage) ghost.remove();
      else drag.ghost = ghost;
      document.body.style.cursor = "grabbing";
      document.body.style.userSelect = "none";
    }
    e.preventDefault();
    if (drag.ghost) {
      // Giữ nguyên chỗ nắm: hình không nhảy khi bắt đầu kéo.
      const origin = drag.source.getBoundingClientRect();
      const x = e.clientX - (drag.startX - origin.left);
      const y = e.clientY - (drag.startY - origin.top);
      drag.ghost.style.transform = `translate(${x}px, ${y}px)`;
    }
    const target = document.elementFromPoint(e.clientX, e.clientY);
    if (target !== drag.over) {
      if (drag.over) fire("dragleave", drag.over, e, target);
      if (target) fire("dragenter", target, e, drag.over);
      drag.over = target;
    }
    drag.canDrop = target ? fire("dragover", target, e) : false;
  }

  /** `drop`: thả chuột (true) hay huỷ giữa chừng. */
  function finish(e: MouseEvent, drop: boolean) {
    if (!drag) return;
    if (drag.data) {
      if (drop && drag.canDrop && drag.over) fire("drop", drag.over, e);
      else if (drag.over) fire("dragleave", drag.over, e);
      fire("dragend", drag.source, e);
      drag.ghost?.remove();
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
      // Thả xong trình duyệt vẫn phát `click`; nuốt đi để không tính là bấm vào khối.
      const swallow = (click: Event) => click.stopPropagation();
      window.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", swallow, { capture: true }));
    }
    drag = null;
  }

  const onPointerUp = (e: PointerEvent) => finish(e, true);
  const onPointerCancel = (e: PointerEvent) => finish(e, false);
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape" && drag?.data) finish(new MouseEvent("mouseup"), false);
  };
  // Chặn kéo thả thật của webview (nếu có) để không chạy hai lần.
  const blockNative = (e: DragEvent) => {
    if (e.isTrusted && drag) e.preventDefault();
  };

  const listeners = [
    ["pointerdown", onPointerDown],
    ["pointermove", onPointerMove],
    ["pointerup", onPointerUp],
    ["pointercancel", onPointerCancel],
    ["keydown", onKeyDown],
    ["dragstart", blockNative],
  ] as [string, EventListener][];
  for (const [type, handler] of listeners) window.addEventListener(type, handler, true);
  return () => {
    for (const [type, handler] of listeners) window.removeEventListener(type, handler, true);
  };
}
