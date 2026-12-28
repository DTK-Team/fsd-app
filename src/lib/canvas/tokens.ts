/** Màu MẶC ĐỊNH của khối: được ghi vào `style` của node (Dark Mode không đổi màu khối, FR-10). */
export const NODE_COLORS = {
  background: "#FFFFFF",
  muted: "#F4F4F5",
  border: "#E4E4E7",
  divider: "#D4D4D8",
  borderStrong: "#71717A",
  primary: "#18181B",
  onPrimary: "#FFFFFF",
  text: "#18181B",
  textMuted: "#71717A",
} as const;

/** Màu vỏ canvas (nền, lưới, viền chọn, nhãn); theo theme của app. */
export const CANVAS_COLORS = {
  background: "#F4F4F5",
  gridDot: "#A1A1AA",
  accent: "#2563EB",
  accentFill: "rgba(37, 99, 235, 0.08)",
  danger: "#DC2626",
  label: "#71717A",
} as const;

export const GRID_DOT_RADIUS = 1; // px màn hình
export const GRID_SIZE = 24; // px màn hình, giữ nguyên ở mọi mức zoom
export const ZOOM_MIN = 0.05;
export const ZOOM_MAX = 8;
export const ZOOM_STEP = 1.08;
/** borderRadius từ mức này trở lên: vẽ khối thành hình elip (contract v1 chưa có loại khối elip). */
export const ELLIPSE_RADIUS = 9999;
/** Khối mảnh tới mức này là đường kẻ. */
export const MAX_LINE_THICKNESS = 2;
export const CONNECTOR_HANDLE_NAME = "connector-handle";
export const MIN_NODE_SIZE = 8; // đề xuất
export const PASTE_OFFSET = 16; // đề xuất
export const ROTATE_ENABLED = false; // ticket DRA-4 chỉ yêu cầu resize
export const SELECTION_STROKE_WIDTH = 2;
export const DRAG_DATA_TYPE = "application/x-fsd-kind";
export const READ_ONLY_MESSAGE = "Bạn chỉ có quyền xem trong phòng này.";
