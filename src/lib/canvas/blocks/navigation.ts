import { NODE_COLORS as C } from "../tokens";
import { single } from "./basic";
import { segments } from "./controls";
import type { IconName } from "./icons";
import {
  box,
  button,
  circle,
  fill,
  hline,
  icon,
  label,
  muted,
  outlineButton,
  preset,
  repeat,
  type BlockPart,
} from "./parts";

const menuRow = (x: number, y: number, name: IconName, text: string): BlockPart[] => [
  icon(x, y, name, 16),
  label(x + 28, y, 120, text, { fontSize: 13 }),
];

const steps = ["Giỏ hàng", "Giao hàng", "Thanh toán", "Xong"];
const tree: [number, IconName, string][] = [
  [0, "folder", "Tài liệu"],
  [1, "file-text", "Báo cáo"],
  [1, "file-text", "Hóa đơn"],
  [0, "folder", "Hình ảnh"],
  [1, "image", "Ảnh bìa"],
];

export const NAVIGATION_BLOCKS = [
  single("navbar", "Thanh điều hướng", "Navbar menu đầu trang"),
  preset("sidebar", "Thanh bên", "Sidebar", [
    box(0, 0, 200, 280, { fill: C.muted, stroke: C.divider }),
    fill(16, 16, 24, 24, C.primary, 5),
    label(50, 20, 130, "Dự án", { fontBold: true }),
    fill(8, 58, 184, 34, C.border, 5),
    ...menuRow(18, 67, "house", "Trang chủ"),
    ...menuRow(18, 105, "folder", "Dự án"),
    ...menuRow(18, 143, "users", "Thành viên"),
    ...menuRow(18, 181, "settings", "Cài đặt"),
    circle(16, 240, 24),
    label(50, 244, 130, "Tài khoản", { fontSize: 13 }),
  ]),
  preset("tabs", "Tab", "Tabs", [
    ...repeat(["Tổng quan", "Hoạt động", "Cài đặt"], (text, i) => [
      label(i * 96, 0, 88, text, {
        fontSize: 13,
        fontBold: i === 0,
        color: i === 0 ? C.text : C.textMuted,
      }),
    ]),
    hline(0, 27, 290, C.divider),
    fill(0, 26, 72, 2, C.text),
  ]),
  preset("breadcrumb", "Đường dẫn trang", "Breadcrumb", [
    muted(0, 0, 60, "Trang chủ"),
    icon(64, 0, "chevron-right", 14, C.textMuted),
    muted(84, 0, 40, "Dự án"),
    icon(124, 0, "chevron-right", 14, C.textMuted),
    label(144, 0, 80, "Chi tiết", { fontSize: 12, fontBold: true }),
  ]),
  preset("pagination", "Phân trang", "Pagination", [
    outlineButton(0, 0, 32, 32, ""),
    icon(8, 8, "chevron-left", 16),
    ...["1", "2", "3", "4"].map((text, i) =>
      i === 0
        ? button(38, 0, 32, 32, text, { fontSize: 13 })
        : outlineButton(38 + i * 38, 0, 32, 32, text, { fontSize: 13 })
    ),
    outlineButton(190, 0, 32, 32, ""),
    icon(198, 8, "chevron-right", 16),
  ]),
  preset("menu", "Menu thả xuống", "Menu context", [
    box(0, 0, 190, 168, { borderRadius: 6 }),
    ...menuRow(16, 16, "user", "Hồ sơ"),
    ...menuRow(16, 52, "credit-card", "Thanh toán"),
    ...menuRow(16, 88, "users", "Nhóm"),
    hline(0, 118, 190),
    ...menuRow(16, 134, "log-out", "Đăng xuất"),
  ]),
  preset("steps", "Các bước", "Steps wizard", [
    fill(40, 11, 270, 2, C.divider),
    fill(40, 11, 90, 2, C.primary),
    ...repeat(steps, (text, i) => [
      circle(28 + i * 90, 0, 24, { fill: i < 2 ? C.primary : C.background }),
      label(28 + i * 90, 0, 24, String(i + 1), {
        height: 24,
        fontSize: 12,
        color: i < 2 ? C.onPrimary : C.text,
        textAlign: "center",
        verticalAlign: "middle",
      }),
      muted(i * 90, 32, 80, text, { textAlign: "center" }),
    ]),
  ]),
  preset("footer", "Chân trang", "Footer", [
    hline(0, 0, 640, C.divider),
    fill(0, 24, 24, 24, C.primary, 5),
    label(34, 28, 120, "Thương hiệu", { fontBold: true }),
    ...repeat(["Sản phẩm", "Công ty", "Hỗ trợ"], (text, i) => [
      label(280 + i * 124, 28, 110, text, { fontSize: 13, fontBold: true }),
      muted(280 + i * 124, 52, 110, "Liên kết 1"),
      muted(280 + i * 124, 72, 110, "Liên kết 2"),
    ]),
    muted(0, 112, 300, "© 2026 Thương hiệu"),
  ]),
  preset(
    "link-bar",
    "Thanh liên kết",
    "Link bar",
    ["Trang chủ", "Sản phẩm", "Bảng giá", "Giới thiệu", "Liên hệ"].map((text, i) =>
      label(i * 84, 0, 76, text, { fontSize: 13, fontBold: i === 0 })
    )
  ),
  preset("menu-bar", "Thanh menu", "Menu bar", [
    box(0, 0, 340, 30, { fill: C.muted, stroke: C.divider }),
    ...["Tệp", "Sửa", "Xem", "Cửa sổ", "Trợ giúp"].map((text, i) =>
      label([14, 64, 114, 168, 240][i], 7, 80, text, { fontSize: 13 })
    ),
  ]),
  preset(
    "tree",
    "Cây thư mục",
    "Tree",
    repeat(tree, ([level, name, text], i) => [
      ...(level === 0 ? [icon(0, i * 26, "chevron-down", 14, C.textMuted)] : []),
      icon(20 + level * 24, i * 26, name, 16),
      label(44 + level * 24, i * 26, 130, text, { fontSize: 13 }),
    ])
  ),
  preset("button-bar", "Dải nút", "Button bar", segments(["Ngày", "Tuần", "Tháng", "Năm"], 70)),
  preset("icon-bar", "Dải icon", "Icon bar tab bar", [
    box(0, 0, 280, 48, { borderRadius: 8 }),
    fill(6, 6, 44, 36, C.border, 6),
    ...(["house", "search", "heart", "bell", "user"] as const).map((name, i) =>
      icon(18 + i * 56, 14, name)
    ),
  ]),
];
