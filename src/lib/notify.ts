import { toast } from "vue-sonner";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

export type NotificationKind = "info" | "success" | "warning" | "error";

export interface NotifyAction {
  label: string;
  onClick: () => void;
}

export interface NotifyOptions {
  description?: string;
  duration?: number;
  id?: string | number;
  action?: NotifyAction;
  /** Mặc định chỉ bật nút X cho toast lỗi; có thể bật/tắt tường minh khi cần. */
  closeButton?: boolean;
  /**
   * `true`: luôn gửi notification hệ thống (lỗi lưu/WAL, xung đột hợp nhất).
   * `"unfocused"`: chỉ gửi notification hệ thống khi cửa sổ đang ẩn hoặc mất focus.
   */
  system?: boolean | "unfocused";
}

const DEFAULT_DURATIONS: Record<NotificationKind, number> = {
  success: 2600,
  info: 3000,
  warning: 3800,
  error: 5200,
};

let cachedPermissionGranted: boolean | null = null;
let permissionPromptRequested = false;
let permissionInFlight: Promise<boolean> | null = null;

function isBrowser(): boolean {
  return typeof window !== "undefined" && typeof document !== "undefined";
}

function isTauriRuntime(): boolean {
  return Boolean(
    (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
  );
}

function isWindowUnfocused(): boolean {
  return isBrowser() && (document.hidden || !document.hasFocus());
}

async function ensureSystemPermission(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  if (cachedPermissionGranted === true) return true;
  if (permissionInFlight) return permissionInFlight;

  permissionInFlight = (async () => {
    try {
      const granted = await isPermissionGranted();
      if (granted) {
        cachedPermissionGranted = true;
        return true;
      }
      if (permissionPromptRequested) {
        cachedPermissionGranted = false;
        return false;
      }
      permissionPromptRequested = true;
      const permission = await requestPermission();
      const allowed = permission === "granted";
      cachedPermissionGranted = allowed;
      return allowed;
    } catch {
      return false;
    } finally {
      permissionInFlight = null;
    }
  })();

  return permissionInFlight;
}

async function dispatchSystemNotification(
  mode: boolean | "unfocused" | undefined,
  title: string,
  body?: string
): Promise<void> {
  if (!mode || !isTauriRuntime()) return;
  if (mode === "unfocused" && !isWindowUnfocused()) return;

  const allowed = await ensureSystemPermission();
  if (!allowed) return;

  try {
    sendNotification(body ? { title, body } : { title });
  } catch {
    // Không chặn luồng chính nếu hệ điều hành từ chối hoặc thiếu daemon thông báo.
  }
}

function normalizeOptions(options?: string | NotifyOptions): NotifyOptions {
  if (!options) return {};
  if (typeof options === "string") {
    const trimmed = options.trim();
    return trimmed ? { description: trimmed } : {};
  }
  return options;
}

function show(
  kind: NotificationKind,
  title: string,
  options?: string | NotifyOptions
): string | number | undefined {
  const cleanTitle = title.trim();
  if (!cleanTitle) return undefined;

  const opts = normalizeOptions(options);
  const cleanDescription = opts.description?.trim() || undefined;

  void dispatchSystemNotification(opts.system, cleanTitle, cleanDescription);

  if (!isBrowser()) {
    if (kind === "error") console.error(`[FSD] ${cleanTitle}`, cleanDescription ?? "");
    return undefined;
  }

  const resolvedId =
    opts.id ?? (kind === "warning" || kind === "info" ? `${kind}:${cleanTitle}` : undefined);

  const payload = {
    id: resolvedId,
    description: cleanDescription,
    duration: opts.duration ?? DEFAULT_DURATIONS[kind],
    closeButton: opts.closeButton ?? kind === "error",
    action: opts.action
      ? {
          label: opts.action.label,
          onClick: () => opts.action?.onClick(),
        }
      : undefined,
  };

  return toast[kind](cleanTitle, payload);
}

export const notify = {
  ensureSystemPermission,
  info(title: string, options?: string | NotifyOptions): string | number | undefined {
    return show("info", title, options);
  },
  success(title: string, options?: string | NotifyOptions): string | number | undefined {
    return show("success", title, options);
  },
  warning(title: string, options?: string | NotifyOptions): string | number | undefined {
    return show("warning", title, options);
  },
  error(title: string, options?: string | NotifyOptions): string | number | undefined {
    return show("error", title, options);
  },
  loading(title: string, options?: string | NotifyOptions): string | number | undefined {
    const cleanTitle = title.trim();
    if (!cleanTitle || !isBrowser()) return undefined;
    const opts = normalizeOptions(options);
    return toast.loading(cleanTitle, {
      id: opts.id,
      description: opts.description?.trim() || undefined,
      duration: opts.duration ?? Number.POSITIVE_INFINITY,
      closeButton: opts.closeButton ?? false,
    });
  },
  dismiss(id?: string | number): void {
    if (!isBrowser()) return;
    toast.dismiss(id);
  },
  readOnly(): string | number | undefined {
    return show("warning", "Chế độ chỉ xem", { id: "guard:read-only" });
  },
  locked(): string | number | undefined {
    return show("warning", "Khối đang bị khóa", { id: "guard:locked" });
  },
};
