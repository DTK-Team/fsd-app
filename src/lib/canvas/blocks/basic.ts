import { NODE_COLORS as C } from "../tokens";
import { DEFAULT_SIZE } from "../defaults";
import type { ShapeKind } from "@drawteam/contract";
import {
  box,
  button,
  circle,
  ellipse,
  fill,
  hline,
  icon,
  label,
  muted,
  outline,
  picture,
  preset,
  repeat,
} from "./parts";

const single = (kind: ShapeKind, name: string, keywords: string) =>
  preset(kind, name, keywords, [{ kind, x: 0, y: 0, ...DEFAULT_SIZE[kind] }]);

const placeholder = { fill: C.muted, stroke: C.divider, strokeWidth: 1 };

export const LAYOUT_BLOCKS = [
  single("frame", "Khung", "Frame màn hình trang"),
  single("rect", "Hình chữ nhật", "Box rect hộp"),
  preset(
    "vertical-stack",
    "Xếp dọc",
    "Vertical stack hàng",
    [0, 48, 96].map((y) => box(0, y, 240, 40, placeholder))
  ),
  preset(
    "horizontal-stack",
    "Xếp ngang",
    "Horizontal stack hàng",
    [0, 88, 176].map((x) => box(x, 0, 80, 40, placeholder))
  ),
  preset(
    "columns",
    "Chia cột",
    "Columns cột",
    [0, 108, 216].map((x) => box(x, 0, 96, 180, placeholder))
  ),
  preset("card", "Thẻ (Card)", "Card thẻ nội dung", [
    box(0, 0, 280, 260, { borderRadius: 8 }),
    picture(0, 0, 280, 130),
    label(16, 146, 248, "Tiêu đề thẻ", { fontSize: 16, fontBold: true }),
    muted(16, 172, 248, "Mô tả ngắn cho nội dung\ncủa thẻ này."),
    label(16, 220, 100, "Xem thêm", { fontSize: 13, textUnderline: true }),
  ]),
  preset("panel", "Bảng (Panel)", "Panel khu vực", [
    box(0, 0, 320, 220, { borderRadius: 6 }),
    label(16, 14, 280, "Tiêu đề khu vực", { fontBold: true }),
    hline(0, 44, 320, C.text),
  ]),
  preset("overlay", "Lớp phủ", "Overlay nền mờ", [
    {
      ...fill(0, 0, 320, 240, C.borderStrong),
      style: { fill: C.borderStrong, strokeWidth: 0, stroke: null, opacity: 0.5 },
    },
  ]),
  preset("divider", "Đường phân cách", "Divider", [hline(0, 0, 240, C.divider)]),
  preset("line", "Đường thẳng", "Line", [fill(0, 0, 240, 2, C.text)]),
];

const onCircle = (count: number, radius: number, center: number): [number, number][] =>
  Array.from({ length: count }, (_, i) => {
    const angle = (i / count) * Math.PI * 2 - Math.PI / 2;
    return [center + Math.cos(angle) * radius, center + Math.sin(angle) * radius];
  });
const outer = onCircle(5, 60, 60);
const starPoints = outer.flatMap((point, i): [number, number][] => {
  const angle = ((i + 0.5) / 5) * Math.PI * 2 - Math.PI / 2;
  return [point, [60 + Math.cos(angle) * 24, 60 + Math.sin(angle) * 24]];
});

export const SHAPE_BLOCKS = [
  preset("circle", "Hình tròn", "Circle", [circle(0, 0, 120)]),
  preset("ellipse", "Hình elip", "Ellipse", [ellipse(0, 0, 180, 110, "")]),
  preset(
    "triangle",
    "Tam giác",
    "Triangle",
    outline([
      [60, 0],
      [120, 104],
      [0, 104],
    ])
  ),
  preset("polygon", "Lục giác", "Polygon đa giác", outline(onCircle(6, 60, 60))),
  preset("diamond", "Hình thoi", "Diamond", [{ ...box(60, 0, 85, 85), rotation: 45 }]),
  preset("star", "Ngôi sao", "Star sao", outline(starPoints)),
  preset("message-bubble", "Bong bóng chat", "Message bubble tin nhắn", [
    box(0, 0, 240, 56, { fill: C.muted, borderRadius: 14 }),
    label(16, 12, 208, "Mai mình họp nhé?"),
    muted(16, 34, 208, "09:41", { fontSize: 10, textAlign: "right" }),
  ]),
  preset("annotation", "Đánh số chú thích", "Annotation marker số", [
    button(0, 0, 32, 32, "1", { borderRadius: 16, fontBold: true }),
  ]),
];

export const TEXT_BLOCKS = [
  preset("heading", "Tiêu đề", "Heading", [
    label(0, 0, 320, "Tiêu đề trang", { fontSize: 28, fontBold: true }),
  ]),
  single("text", "Văn bản", "Text đoạn chữ paragraph"),
  preset("label", "Nhãn", "Label", [label(0, 0, 120, "Nhãn", { fontBold: true })]),
  preset("link", "Liên kết", "Link", [label(0, 0, 120, "Xem thêm", { textUnderline: true })]),
  preset(
    "text-placeholder",
    "Dòng chữ giả",
    "Text placeholder",
    [240, 210, 160].map((width, i) => fill(0, i * 18, width, 8, C.divider, 4))
  ),
  preset("quote", "Trích dẫn", "Quote", [
    fill(0, 0, 3, 72, C.text),
    label(16, 2, 300, "Một câu trích dẫn nổi bật\nđể nhấn mạnh nội dung.", { fontItalic: true }),
    muted(16, 52, 300, "Tên tác giả"),
  ]),
  preset("code-block", "Khối mã", "Code block", [
    box(0, 0, 320, 130, { fill: C.muted, borderRadius: 6 }),
    muted(14, 10, 200, "main.ts"),
    icon(290, 9, "copy", 16, C.textMuted),
    hline(0, 34, 320, C.divider),
    label(14, 46, 292, 'const ten = "DrawTeam";\nfunction chao() {\n  return ten;\n}', {
      fontFamily: "Consolas, monospace",
      fontSize: 13,
    }),
  ]),
  preset(
    "bullet-list",
    "Danh sách chấm",
    "Bullet list gạch đầu dòng",
    repeat(["Ý thứ nhất", "Ý thứ hai", "Ý thứ ba"], (text, i) => [
      fill(4, i * 26 + 6, 6, 6, C.text, 3),
      label(22, i * 26, 218, text),
    ])
  ),
];

export { single };
