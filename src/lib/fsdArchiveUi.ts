import {
  CURRENT_SCHEMA_VERSION,
  INVALID_FSD_MESSAGE,
  type BoardAccessRole,
} from "@drawteam/contract";

export function formatFsdErrorMessage(err: unknown, fallback: string): string {
  if (typeof err === "string" && err.trim()) {
    return formatBackendErrorString(err, fallback);
  }
  if (err && typeof err === "object") {
    const record = err as Record<string, unknown>;
    const kind = typeof record.kind === "string" ? record.kind : "";
    const detail =
      typeof record.message === "string"
        ? record.message
        : typeof record.Contract === "string"
          ? record.Contract
          : "";
    if (kind === "contract") {
      if (detail.includes("UNSUPPORTED_SCHEMA_VERSION") || detail.includes("schemaVersion")) {
        return `${INVALID_FSD_MESSAGE} Phiên bản schemaVersion không được hỗ trợ (hỗ trợ v${CURRENT_SCHEMA_VERSION}).`;
      }
      return detail || INVALID_FSD_MESSAGE;
    }
    if (kind === "security") {
      return `Tệp .fsd bị từ chối vì lý do bảo mật${detail ? `: ${detail}` : "."}`;
    }
    if (detail) return formatBackendErrorString(detail, fallback);
  }
  if (err instanceof Error && err.message.trim()) {
    return formatBackendErrorString(err.message, fallback);
  }
  return fallback;
}

function formatBackendErrorString(raw: string, fallback: string): string {
  const text = raw.trim();
  if (text.includes("UNSUPPORTED_SCHEMA_VERSION") || text.includes("schemaVersion")) {
    return `${INVALID_FSD_MESSAGE} Phiên bản schemaVersion không được hỗ trợ (hỗ trợ v${CURRENT_SCHEMA_VERSION}).`;
  }
  if (text.includes("INVALID_FSD_MANIFEST") || text.includes("INVALID_FSD_DOCUMENT")) {
    return INVALID_FSD_MESSAGE;
  }
  return text || fallback;
}

export function resolveAccessRoleLabel(role: BoardAccessRole | undefined): {
  canEdit: boolean;
  roleLabel: "Can edit" | "Can view" | "Kicked";
} {
  if (role === "kicked") {
    return { canEdit: false, roleLabel: "Kicked" };
  }
  const canEdit = role === "can_edit";
  return {
    canEdit,
    roleLabel: canEdit ? "Can edit" : "Can view",
  };
}

export function notifyMissingAssets(missingAssets: string[], notify: (msg: string) => void): void {
  if (missingAssets.length === 0) return;
  const preview = missingAssets.slice(0, 3).join(", ");
  const extra = missingAssets.length > 3 ? ` (+${missingAssets.length - 3} tệp)` : "";
  notify(`Thiếu ${missingAssets.length} asset trong gói .fsd: ${preview}${extra}.`);
}

const SAVED_FSD_PATHS_KEY = "fsd.workspace.savedPaths";

function readSavedPathsMap(): Record<string, string> {
  try {
    const raw = localStorage.getItem(SAVED_FSD_PATHS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const result: Record<string, string> = {};
    for (const [k, v] of Object.entries(parsed)) {
      if (typeof v === "string" && v.trim()) {
        result[k] = v;
      }
    }
    return result;
  } catch {
    return {};
  }
}

export function getSavedFsdPath(boardId: string): string | null {
  const map = readSavedPathsMap();
  return map[boardId] ?? null;
}

export function setSavedFsdPath(boardId: string, filePath: string): void {
  const trimmed = filePath.trim();
  if (!boardId || !trimmed) return;
  try {
    const map = readSavedPathsMap();
    map[boardId] = trimmed;
    localStorage.setItem(SAVED_FSD_PATHS_KEY, JSON.stringify(map));
  } catch {
    // Bỏ qua khi storage không khả dụng (vẫn giữ luồng lưu tệp thành công).
  }
}

export function extractFsdFileName(filePath: string): string {
  const normalized = filePath.trim();
  const base = normalized.split(/[\\/]/).pop();
  return base || normalized;
}
