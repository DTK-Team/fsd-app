import { NODE_COLORS as C } from "../tokens";
import { single } from "./basic";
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
  picture,
  preset,
  repeat,
  segment,
} from "./parts";

const centered = { textAlign: "center", verticalAlign: "middle" } as const;

export const CONTENT_BLOCKS = [
  single("image", "Hình ảnh", "Image ảnh"),
  preset("avatar", "Ảnh đại diện", "Avatar", [
    circle(0, 0, 56, { fill: C.border }),
    label(0, 0, 56, "MK", { height: 56, fontSize: 18, fontBold: true, ...centered }),
  ]),
  preset(
    "avatar-group",
    "Nhóm đại diện",
    "Avatar group",
    repeat(["MK", "CT", "TL", "+5"], (text, i) => [
      circle(i * 28, 0, 36, {
        fill: i === 3 ? C.primary : C.border,
        stroke: C.background,
        strokeWidth: 2,
      }),
      label(i * 28, 0, 36, text, {
        height: 36,
        fontSize: 12,
        fontBold: true,
        color: i === 3 ? C.onPrimary : C.text,
        ...centered,
      }),
    ])
  ),
  preset(
    "reactions",
    "Cảm xúc",
    "Reactions",
    repeat(["thumbs-up", "heart", "smile"] as const, (name, i) => [
      box(i * 62, 0, 54, 28, { borderRadius: 14, fill: C.muted }),
      icon(i * 62 + 10, 6, name, 16),
      label(i * 62 + 31, 7, 18, String(9 - i * 3), { fontSize: 12 }),
    ])
  ),
  preset("icon", "Icon", "Icon biểu tượng", [icon(0, 0, "star", 40)]),
  preset("video-player", "Trình phát video", "Video player", [
    box(0, 0, 320, 180, { fill: C.muted }),
    circle(136, 60, 48),
    icon(150, 74, "play", 20),
    fill(16, 160, 288, 4, C.divider, 2),
    fill(16, 160, 96, 4, C.primary, 2),
  ]),
  preset("audio-player", "Trình phát nhạc", "Audio player", [
    box(0, 0, 320, 88, { borderRadius: 8 }),
    picture(12, 12, 64, 64),
    label(90, 14, 180, "Tên bài hát", { fontBold: true }),
    muted(90, 34, 180, "Nghệ sĩ"),
    icon(284, 18, "play", 20),
    fill(90, 62, 214, 4, C.divider, 2),
    fill(90, 62, 80, 4, C.primary, 2),
  ]),
  preset("file-attachment", "Tệp đính kèm", "File attachment", [
    box(0, 0, 280, 56, { borderRadius: 6 }),
    icon(16, 16, "file-text", 24),
    label(54, 10, 170, "bao-cao.pdf", { fontSize: 13, fontBold: true }),
    muted(54, 30, 170, "2,4 MB"),
    icon(244, 18, "download", 20),
  ]),
  preset("timeline", "Dòng thời gian", "Timeline", [
    fill(5, 8, 2, 126, C.divider),
    ...repeat(["Đã đặt hàng", "Đã đóng gói", "Đang giao", "Đã nhận"], (text, i) => [
      circle(0, i * 42, 12, { fill: i < 3 ? C.primary : C.background }),
      label(28, i * 42 - 2, 180, text, { fontSize: 13, fontBold: true }),
      muted(28, i * 42 + 16, 180, `${8 + i}:00`, { fontSize: 11 }),
    ]),
  ]),
  preset("spinner", "Đang tải", "Loading spinner", [
    icon(30, 0, "loader", 40),
    muted(0, 50, 100, "Đang tải...", { textAlign: "center" }),
  ]),
  preset("skeleton", "Khung chờ tải", "Skeleton loader", [
    fill(0, 0, 44, 44, C.divider, 22),
    fill(60, 4, 180, 10, C.divider, 5),
    fill(60, 26, 120, 10, C.divider, 5),
  ]),
  preset("map", "Bản đồ", "Map", [
    box(0, 0, 320, 200, { fill: C.muted }),
    segment(0, 60, 320, 110, C.background, 8),
    segment(0, 170, 320, 140, C.background, 6),
    segment(90, 0, 130, 200, C.background, 8),
    segment(240, 0, 210, 200, C.background, 6),
    icon(144, 66, "map-pin", 32),
  ]),
  preset(
    "list",
    "Danh sách",
    "List",
    repeat(["Mục thứ nhất", "Mục thứ hai", "Mục thứ ba"], (text, i) => [
      circle(0, i * 56, 36, { fill: C.muted }),
      label(50, i * 56 + 2, 190, text, { fontBold: true }),
      muted(50, i * 56 + 20, 190, "Mô tả phụ"),
      icon(268, i * 56 + 10, "chevron-right", 16, C.textMuted),
      ...(i < 2 ? [hline(0, i * 56 + 46, 288)] : []),
    ])
  ),
  preset("accordion", "Mục thu gọn", "Accordion FAQ", [
    box(0, 0, 320, 172, { borderRadius: 6 }),
    label(16, 14, 260, "Câu hỏi đang mở?", { fontSize: 13, fontBold: true }),
    icon(288, 14, "chevron-up", 16),
    muted(16, 38, 288, "Phần trả lời hiển thị\nkhi mục được mở ra."),
    hline(0, 80, 320),
    label(16, 95, 260, "Câu hỏi thứ hai?", { fontSize: 13, fontBold: true }),
    icon(288, 95, "chevron-down", 16),
    hline(0, 126, 320),
    label(16, 141, 260, "Câu hỏi thứ ba?", { fontSize: 13, fontBold: true }),
    icon(288, 141, "chevron-down", 16),
  ]),
  preset("alert", "Cảnh báo", "Alert", [
    box(0, 0, 320, 48, { fill: C.muted, borderRadius: 6 }),
    icon(14, 15, "info", 18),
    label(42, 16, 236, "Thay đổi đã được lưu.", { fontSize: 13 }),
    icon(290, 16, "x", 16),
  ]),
  preset("toast", "Thông báo nhanh", "Toast snackbar", [
    fill(0, 0, 300, 48, C.primary, 6),
    label(16, 16, 200, "Đã gửi tin nhắn", { fontSize: 13, color: C.onPrimary }),
    label(214, 16, 70, "Hoàn tác", {
      fontSize: 13,
      fontBold: true,
      color: C.onPrimary,
      textAlign: "right",
    }),
  ]),
  preset("modal", "Hộp thoại", "Modal dialog", [
    box(0, 0, 360, 190, { borderRadius: 8 }),
    label(20, 20, 280, "Xóa dự án?", { fontSize: 16, fontBold: true }),
    icon(322, 20, "x", 18),
    muted(20, 54, 320, "Dự án sẽ bị xóa khỏi máy.\nBạn không thể hoàn tác.", { fontSize: 13 }),
    outlineButton(164, 132, 84, 38, "Hủy"),
    button(256, 132, 84, 38, "Xóa"),
  ]),
  preset("tooltip", "Chú giải", "Tooltip", [
    { ...fill(70, 25, 14, 14, C.primary), rotation: 45 },
    button(0, 0, 140, 36, "Gợi ý hữu ích", { fontSize: 13 }),
  ]),
  preset("carousel", "Băng chuyền ảnh", "Carousel slider", [
    picture(0, 0, 320, 180),
    circle(12, 74, 32),
    icon(20, 82, "chevron-left", 16),
    circle(276, 74, 32),
    icon(284, 82, "chevron-right", 16),
    ...[0, 1, 2].map((i) => fill(142 + i * 14, 192, 8, 8, i === 0 ? C.primary : C.divider, 4)),
  ]),
  preset("notification", "Dòng thông báo", "Notification row", [
    circle(0, 0, 36, { fill: C.muted }),
    label(50, 2, 220, "An đã bình luận bài viết", { fontSize: 13, fontBold: true }),
    muted(50, 20, 220, "5 phút trước", { fontSize: 11 }),
    fill(290, 14, 8, 8, C.primary, 4),
  ]),
];
