import { NODE_COLORS as C } from "../tokens";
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
  polyline,
  preset,
  repeat,
} from "./parts";

const table = [
  ["Tên", "Trạng thái", "Phụ trách"],
  ["Trang web", "Đang làm", "An"],
  ["Ứng dụng", "Tạm dừng", "Bình"],
  ["Tài liệu", "Hoàn tất", "Chi"],
];
const months = ["T1", "T2", "T3", "T4", "T5", "T6"];
const bars = [48, 76, 58, 92, 70, 110];
const CHART_BOTTOM = 146;
const weekdays = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

const monthLabels = months.map((text, i) =>
  muted(20 + i * 44, CHART_BOTTOM + 8, 28, text, { fontSize: 11, textAlign: "center" })
);

export const DATA_BLOCKS = [
  preset("table", "Bảng dữ liệu", "Table", [
    box(0, 0, 360, 144),
    fill(1, 1, 358, 35, C.muted),
    ...[36, 72, 108].map((y) => hline(0, y, 360, C.divider)),
    ...repeat(table, (row, r) =>
      row.map((text, c) =>
        label(14 + c * 120, r * 36 + 11, 100, text, { fontSize: 13, fontBold: r === 0 })
      )
    ),
  ]),
  preset(
    "key-value",
    "Dòng khóa - giá trị",
    "Key value rows",
    repeat(
      [
        ["Tạm tính", "90.000 đ"],
        ["Phí giao", "15.000 đ"],
        ["Tổng", "105.000 đ"],
      ],
      ([key, value], i) => [
        label(0, i * 32, 120, key, { fontSize: 13, fontBold: i === 2 }),
        label(140, i * 32, 120, value, { fontSize: 13, fontBold: i === 2, textAlign: "right" }),
        ...(i < 2 ? [hline(0, i * 32 + 23, 260)] : []),
      ]
    )
  ),
  preset("stat", "Chỉ số", "Stat KPI", [
    box(0, 0, 220, 110, { borderRadius: 6 }),
    muted(16, 16, 188, "Doanh thu"),
    label(16, 38, 188, "24,5 triệu", { fontSize: 26, fontBold: true }),
    muted(16, 80, 188, "+12% so với tháng trước"),
  ]),
  preset("bar-chart", "Biểu đồ cột", "Bar chart", [
    label(0, 0, 200, "Doanh số theo tháng", { fontSize: 13, fontBold: true }),
    ...bars.map((height, i) =>
      fill(20 + i * 44, CHART_BOTTOM - height, 28, height, i % 2 ? C.divider : C.primary)
    ),
    hline(0, CHART_BOTTOM, 290, C.borderStrong),
    ...monthLabels,
  ]),
  preset("line-chart", "Biểu đồ đường", "Line chart", [
    label(0, 0, 200, "Lượt truy cập", { fontSize: 13, fontBold: true }),
    ...[50, 82, 114].map((y) => hline(0, y, 290)),
    hline(0, CHART_BOTTOM, 290, C.borderStrong),
    ...polyline(bars.map((height, i) => [34 + i * 44, CHART_BOTTOM - height])),
    ...bars.map((height, i) => circle(30 + i * 44, CHART_BOTTOM - height - 4, 8)),
    ...monthLabels,
  ]),
  preset("sparkline", "Biểu đồ mini", "Sparkline", [
    muted(0, 0, 90, "Doanh thu"),
    label(0, 18, 90, "12,4 tr", { fontSize: 18, fontBold: true }),
    ...polyline([
      [110, 40],
      [135, 30],
      [160, 34],
      [185, 18],
      [210, 22],
      [235, 4],
    ]),
  ]),
  preset("calendar", "Lịch tháng", "Calendar", [
    box(0, 0, 266, 236, { borderRadius: 6 }),
    icon(14, 14, "chevron-left", 16),
    label(40, 14, 186, "Tháng 2, 2027", { fontSize: 13, fontBold: true, textAlign: "center" }),
    icon(236, 14, "chevron-right", 16),
    ...weekdays.map((text, i) =>
      muted(14 + i * 34, 46, 34, text, { fontSize: 11, textAlign: "center" })
    ),
    fill(120, 145, 26, 26, C.primary, 13),
    ...Array.from({ length: 28 }, (_, i) =>
      label(14 + (i % 7) * 34, 72 + Math.floor(i / 7) * 36, 34, String(i + 1), {
        height: 28,
        fontSize: 12,
        color: i === 17 ? C.onPrimary : C.text,
        textAlign: "center",
        verticalAlign: "middle",
      })
    ),
  ]),
];

export const COMPOSITE_BLOCKS = [
  preset("hero", "Phần mở đầu", "Hero", [
    label(0, 0, 420, "Làm việc nhóm nhanh hơn", { fontSize: 30, fontBold: true }),
    muted(0, 50, 420, "Một câu giới thiệu ngắn gọn về sản phẩm\nvà lợi ích cho người dùng.", {
      fontSize: 15,
    }),
    button(0, 108, 130, 42, "Bắt đầu"),
    outlineButton(142, 108, 130, 42, "Xem demo"),
  ]),
  preset("feature", "Tính năng", "Feature", [
    box(0, 0, 44, 44, { fill: C.muted, borderRadius: 8 }),
    icon(12, 12, "star", 20),
    label(0, 60, 240, "Tên tính năng", { fontSize: 16, fontBold: true }),
    muted(0, 86, 240, "Mô tả ngắn giúp người đọc\nhiểu tính năng này."),
  ]),
  preset("pricing", "Thẻ giá", "Pricing card", [
    box(0, 0, 240, 250, { borderRadius: 8 }),
    label(20, 20, 200, "Gói Pro", { fontBold: true }),
    label(20, 46, 200, "199.000 đ", { fontSize: 28, fontBold: true }),
    muted(20, 84, 200, "mỗi tháng"),
    ...repeat(["Không giới hạn dự án", "Hỗ trợ ưu tiên"], (text, i) => [
      icon(20, 116 + i * 28, "check", 16),
      label(44, 116 + i * 28, 180, text, { fontSize: 13 }),
    ]),
    button(20, 188, 200, 42, "Chọn gói"),
  ]),
  preset("testimonial", "Lời nhận xét", "Testimonial", [
    box(0, 0, 320, 150, { borderRadius: 8 }),
    label(20, 20, 280, "Sản phẩm giúp cả nhóm\nlàm việc trơn tru hơn hẳn.", { fontItalic: true }),
    circle(20, 90, 40, { fill: C.muted }),
    label(72, 92, 220, "Nguyễn An", { fontSize: 13, fontBold: true }),
    muted(72, 112, 220, "Trưởng nhóm thiết kế"),
  ]),
  preset("login-form", "Form đăng nhập", "Biểu mẫu Form sign in", [
    box(0, 0, 300, 250, { borderRadius: 8 }),
    label(20, 20, 260, "Đăng nhập", { fontSize: 20, fontBold: true }),
    { kind: "input", x: 20, y: 62, width: 260, height: 42, text: "Email" },
    { kind: "input", x: 20, y: 114, width: 260, height: 42, text: "Mật khẩu" },
    button(20, 168, 260, 42, "Tiếp tục"),
    muted(20, 222, 260, "Quên mật khẩu?", { textAlign: "center" }),
  ]),
  preset("product-card", "Thẻ sản phẩm", "Product card", [
    box(0, 0, 220, 270, { borderRadius: 8 }),
    picture(0, 0, 220, 150),
    label(16, 164, 188, "Tên sản phẩm", { fontBold: true }),
    label(16, 186, 188, "250.000 đ", { fontSize: 16, fontBold: true }),
    button(16, 218, 188, 38, "Thêm vào giỏ", { fontSize: 13 }),
  ]),
  preset("payment-card", "Thẻ ngân hàng", "Payment card credit", [
    fill(0, 0, 300, 180, C.primary, 14),
    fill(22, 50, 40, 28, C.borderStrong, 5),
    icon(254, 20, "credit-card", 24, C.onPrimary),
    label(22, 98, 256, "••••  ••••  ••••  0000", { fontSize: 18, color: C.onPrimary }),
    label(22, 142, 160, "TÊN CHỦ THẺ", { fontSize: 12, color: C.onPrimary }),
    label(218, 142, 60, "MM/YY", { fontSize: 12, color: C.onPrimary, textAlign: "right" }),
  ]),
  preset("profile-header", "Đầu trang hồ sơ", "Profile header", [
    picture(0, 0, 420, 110),
    circle(20, 74, 72, { fill: C.muted, stroke: C.background, strokeWidth: 3 }),
    label(106, 120, 180, "Trần Bình", { fontSize: 18, fontBold: true }),
    muted(106, 146, 180, "Nhà thiết kế"),
    button(316, 122, 104, 36, "Theo dõi", { fontSize: 13 }),
  ]),
  preset("chat", "Đoạn chat", "Chat bubbles", [
    box(0, 0, 190, 40, { fill: C.muted, borderRadius: 16 }),
    label(16, 12, 160, "Bản thiết kế xong chưa?", { fontSize: 13 }),
    fill(110, 50, 190, 40, C.primary, 16),
    label(126, 62, 160, "Xong rồi, gửi ngay đây.", { fontSize: 13, color: C.onPrimary }),
    box(0, 100, 130, 40, { fill: C.muted, borderRadius: 16 }),
    label(16, 112, 100, "Tuyệt vời!", { fontSize: 13 }),
  ]),
  preset("typing", "Đang nhập", "Typing indicator", [
    circle(0, 4, 32, { fill: C.muted }),
    box(42, 0, 70, 40, { fill: C.muted, borderRadius: 16 }),
    ...[0, 1, 2].map((i) => fill(60 + i * 13, 16, 8, 8, C.borderStrong, 4)),
    muted(122, 13, 130, "An đang nhập..."),
  ]),
  preset("voice-message", "Tin nhắn thoại", "Voice message", [
    box(0, 0, 260, 48, { fill: C.muted, borderRadius: 24 }),
    circle(8, 8, 32, { fill: C.primary }),
    icon(16, 16, "play", 16, C.onPrimary),
    ...[10, 18, 26, 14, 22, 30, 16, 24, 12, 20, 28, 14, 18, 10].map((height, i) =>
      fill(54 + i * 10, 24 - height / 2, 4, height, C.borderStrong, 2)
    ),
    muted(204, 17, 44, "0:24"),
  ]),
  preset("cookie-banner", "Thông báo cookie", "Cookie banner", [
    box(0, 0, 480, 64, { borderRadius: 8 }),
    label(20, 24, 230, "Trang web này dùng cookie.", { fontSize: 13 }),
    outlineButton(264, 13, 94, 38, "Từ chối", { fontSize: 13 }),
    button(368, 13, 94, 38, "Đồng ý", { fontSize: 13 }),
  ]),
];
