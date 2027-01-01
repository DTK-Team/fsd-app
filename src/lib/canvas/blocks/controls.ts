import { NODE_COLORS as C } from "../tokens";
import { single } from "./basic";
import {
  PILL_RADIUS,
  box,
  button,
  circle,
  field,
  fill,
  icon,
  label,
  muted,
  outlineButton,
  preset,
  repeat,
  type BlockPart,
} from "./parts";

const pill = { borderRadius: PILL_RADIUS };

const checkbox = (y: number, text: string, checked: boolean): BlockPart[] => [
  box(0, y, 18, 18, { borderRadius: 4, fill: checked ? C.primary : C.background }),
  ...(checked ? [icon(2, y + 2, "check", 14, C.onPrimary)] : []),
  label(28, y + 1, 180, text),
];

const radio = (y: number, text: string, checked: boolean): BlockPart[] => [
  circle(0, y, 18),
  ...(checked ? [fill(5, y + 5, 8, 8, C.primary, 4)] : []),
  label(28, y + 1, 180, text),
];

const knob = (x: number, y: number) => circle(x, y, 16);

const fieldLabel = (text: string) => label(0, 0, 240, text, { fontSize: 13, fontBold: true });

/** Dải nút dính liền: ô được chọn có nền đậm hơn. */
export const segments = (items: string[], width: number): BlockPart[] => [
  box(0, 0, items.length * width, 36, { borderRadius: 6 }),
  ...repeat(items, (text, i) => [
    ...(i === 0 ? [box(0, 0, width, 36, { fill: C.divider, borderRadius: 6 })] : []),
    label(i * width, 0, width, text, {
      height: 36,
      fontSize: 13,
      fontBold: i === 0,
      textAlign: "center",
      verticalAlign: "middle",
    }),
    ...(i > 0 ? [fill(i * width, 0, 1, 36, C.divider)] : []),
  ]),
];

export const CONTROL_BLOCKS = [
  single("button", "Nút bấm", "Button"),
  preset("button-outline", "Nút viền", "Outline button phụ", [
    outlineButton(0, 0, 120, 40, "Button"),
  ]),
  preset("button-icon", "Nút kèm icon", "Button with icon", [
    fill(0, 0, 140, 40, C.primary, 6),
    icon(22, 12, "plus", 16, C.onPrimary),
    label(46, 12, 86, "Thêm mới", { color: C.onPrimary }),
  ]),
  preset("icon-button", "Nút icon", "Icon button", [
    circle(0, 0, 44, { fill: C.muted }),
    icon(12, 12, "plus", 20),
  ]),
  single("input", "Ô nhập liệu", "Input"),
  preset("text-input", "Ô nhập có nhãn", "Text input field", [
    fieldLabel("Họ và tên"),
    field(0, 24, 240, 40, "Nhập nội dung"),
  ]),
  preset("tag-input", "Ô nhập thẻ", "Tag input", [
    box(0, 0, 280, 40, { borderRadius: 6 }),
    ...repeat(["Thiết kế", "Web", "UI"], (text, i) => [
      button([8, 92, 146][i], 8, [78, 48, 40][i], 24, text, {
        fill: C.border,
        color: C.text,
        fontSize: 12,
        borderRadius: 12,
      }),
    ]),
  ]),
  preset("text-area", "Ô nhiều dòng", "Text area nhập", [
    fieldLabel("Lời nhắn"),
    box(0, 24, 280, 110, { borderRadius: 6 }),
    muted(12, 36, 256, "Nhập nội dung", { fontSize: 14 }),
  ]),
  preset("dropdown", "Danh sách chọn", "Dropdown select", [
    fieldLabel("Chọn mục"),
    field(0, 24, 240, 40, "Lựa chọn 1", { color: C.text }),
    icon(212, 36, "chevron-down", 16),
  ]),
  preset(
    "color-swatches",
    "Bảng màu",
    "Colour swatches",
    ["#DC2626", "#D97706", "#16A34A", "#2563EB", "#7C3AED", C.primary].map((color, i) =>
      fill(i * 34, 0, 26, 26, color, 13)
    )
  ),
  preset("checkbox", "Ô đánh dấu", "Checkbox", checkbox(0, "Ghi nhớ đăng nhập", true)),
  preset("radio", "Nút chọn một", "Radio", radio(0, "Lựa chọn", true)),
  preset("checkbox-group", "Nhóm ô đánh dấu", "Checkbox group", [
    ...checkbox(0, "Email", true),
    ...checkbox(28, "Tin nhắn SMS", false),
    ...checkbox(56, "Thông báo đẩy", true),
  ]),
  preset("radio-group", "Nhóm chọn một", "Radio group", [
    ...radio(0, "Giao tiêu chuẩn", true),
    ...radio(28, "Giao nhanh", false),
    ...radio(56, "Nhận tại cửa hàng", false),
  ]),
  preset("toggle", "Công tắc", "Toggle switch", [
    fill(0, 0, 40, 22, C.primary, 11),
    fill(21, 3, 16, 16, C.onPrimary, 8),
    label(52, 3, 150, "Thông báo"),
  ]),
  preset("slider", "Thanh trượt", "Slider", [
    fill(0, 6, 240, 4, C.divider, 2),
    fill(0, 6, 140, 4, C.primary, 2),
    knob(132, 0),
  ]),
  preset("range-slider", "Khoảng giá trị", "Range slider", [
    muted(0, 0, 100, "0 đ"),
    muted(140, 0, 100, "500.000 đ", { textAlign: "right" }),
    fill(0, 30, 240, 4, C.divider, 2),
    fill(60, 30, 110, 4, C.primary, 2),
    knob(52, 24),
    knob(162, 24),
  ]),
  preset("search-box", "Ô tìm kiếm", "Search box", [
    box(0, 0, 260, 40, { borderRadius: 20 }),
    icon(14, 12, "search", 16, C.textMuted),
    muted(40, 13, 200, "Tìm kiếm", { fontSize: 14 }),
  ]),
  preset("chip", "Chip lọc", "Chip filter", [outlineButton(0, 0, 90, 32, "Bộ lọc", pill)]),
  preset("badge", "Nhãn trạng thái", "Badge", [
    button(0, 0, 56, 24, "Mới", { ...pill, fontSize: 12, fontBold: true }),
  ]),
  preset("stepper", "Tăng giảm số", "Stepper", [
    box(0, 0, 132, 40, { borderRadius: 6 }),
    fill(44, 0, 1, 40, C.text),
    fill(88, 0, 1, 40, C.text),
    icon(14, 12, "minus", 16),
    label(45, 0, 43, "1", { height: 40, textAlign: "center", verticalAlign: "middle" }),
    icon(102, 12, "plus", 16),
  ]),
  preset(
    "rating",
    "Đánh giá sao",
    "Rating",
    [0, 1, 2, 3, 4].map((i) => icon(i * 30, 0, "star", 24, i < 4 ? C.primary : C.divider))
  ),
  preset("progress", "Thanh tiến độ", "Progress bar", [
    muted(0, 0, 150, "Tiến độ"),
    muted(180, 0, 60, "60%", { textAlign: "right" }),
    fill(0, 22, 240, 8, C.divider, 4),
    fill(0, 22, 144, 8, C.primary, 4),
  ]),
  preset(
    "segmented",
    "Nút phân đoạn",
    "Segmented control",
    segments(["Ngày", "Tuần", "Tháng"], 80)
  ),
  preset("date-field", "Ô chọn ngày", "Date field", [
    fieldLabel("Ngày"),
    field(0, 24, 200, 40, "25/12/2026", { color: C.text }),
    icon(172, 36, "calendar", 16),
  ]),
  preset("scrollbar", "Thanh cuộn", "Scrollbar", [
    fill(0, 0, 10, 200, C.divider, 5),
    fill(0, 0, 10, 70, C.borderStrong, 5),
  ]),
];
