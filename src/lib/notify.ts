import { toast } from "vue-sonner";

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
}

const DEFAULT_DURATIONS: Record<NotificationKind, number> = {
  success: 3200,
  info: 3600,
  warning: 4200,
  error: 5400,
};

function isBrowser(): boolean {
  return typeof window !== "undefined" && typeof document !== "undefined";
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

  if (!isBrowser()) {
    if (kind === "error") console.error(`[DrawTeam] ${cleanTitle}`, cleanDescription ?? "");
    return undefined;
  }

  const resolvedId =
    opts.id ?? (kind === "warning" || kind === "info" ? `${kind}:${cleanTitle}` : undefined);

  const payload = {
    id: resolvedId,
    description: cleanDescription,
    duration: opts.duration ?? DEFAULT_DURATIONS[kind],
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
    });
  },
  dismiss(id?: string | number): void {
    if (!isBrowser()) return;
    toast.dismiss(id);
  },
  readOnly(): string | number | undefined {
    return show("warning", "Đang ở chế độ chỉ xem", {
      description: "Liên hệ chủ phòng để được cấp quyền chỉnh sửa.",
      id: "guard:read-only",
    });
  },
  locked(): string | number | undefined {
    return show("warning", "Khối đang bị khóa", {
      description: "Mở khóa khối trong bảng Layers hoặc Inspector để tiếp tục.",
      id: "guard:locked",
    });
  },
};
