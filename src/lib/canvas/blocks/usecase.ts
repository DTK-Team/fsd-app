import { NODE_COLORS as C } from "../tokens";
import {
  box,
  ellipse,
  fill,
  hline,
  label,
  link,
  muted,
  outline,
  place,
  polyline,
  preset,
  segment,
  unit,
  type BlockPart,
} from "./parts";

const centered = { textAlign: "center" } as const;

const actor = (name: string): BlockPart[] => [
  box(26, 0, 28, 28, { borderRadius: 14 }),
  segment(40, 28, 40, 68),
  segment(16, 42, 64, 42),
  segment(40, 68, 20, 98),
  segment(40, 68, 60, 98),
  label(-20, 106, 120, name, { ...centered, fontBold: true }),
];

const useCase = (text: string) => ellipse(0, 0, 160, 72, text);

/** Mũi tên nét đứt kèm nhãn «include» / «extend». */
const dashedArrow = (text = "", from?: string, to?: string) =>
  link({ from: { unit: from }, to: { unit: to, cap: "arrow" }, label: text, dashed: true });

const association = (from?: string, to?: string) =>
  link({ from: { unit: from }, to: { unit: to } });

const systemBoundary = (width: number, height: number, name: string): BlockPart[] => [
  {
    kind: "frame",
    x: 0,
    y: 0,
    width,
    height,
    style: { fill: C.background, stroke: C.text, strokeWidth: 1 },
  },
  label(0, 14, width, name, { ...centered, fontSize: 16, fontBold: true }),
];

export const NOTE_BLOCK = preset("uml-note", "Ghi chú", "Note comment", [
  fill(0, 0, 164, 90, C.muted),
  fill(164, 16, 16, 74, C.muted),
  ...outline([
    [0, 0],
    [164, 0],
    [180, 16],
    [180, 90],
    [0, 90],
  ]),
  ...polyline([
    [164, 0],
    [164, 16],
    [180, 16],
  ]),
  label(12, 14, 144, "Nội dung ghi chú", { fontSize: 13 }),
]);

export const NOTE_LINK_BLOCK = preset("uml-note-link", "Nối ghi chú", "Note link anchor", [
  link({ dashed: true }),
]);

export const ACTOR_BLOCKS = [
  preset("uc-actor", "Tác nhân", "Actor người dùng", actor("Tác nhân")),
  preset("uc-actor-system", "Hệ thống ngoài", "External system actor", [
    box(0, 0, 160, 64),
    label(0, 13, 160, "«actor»", { ...centered, fontSize: 12 }),
    label(0, 33, 160, "Hệ thống ngoài", { ...centered, fontBold: true }),
  ]),
];

export const USE_CASE_BLOCKS = [
  preset("uc-use-case", "Use case", "Ca sử dụng elip", [useCase("Use case")]),
  preset("uc-extension-points", "Use case mở rộng", "Extension points", [
    ellipse(0, 0, 220, 116, ""),
    label(30, 24, 160, "Use case", { ...centered, fontBold: true }),
    hline(12, 50, 196, C.text),
    muted(30, 58, 160, "extension points", centered),
    label(30, 78, 160, "Điểm mở rộng", { ...centered, fontSize: 12 }),
  ]),
  preset(
    "uc-boundary",
    "Khung hệ thống",
    "System boundary subject",
    systemBoundary(360, 400, "Tên hệ thống")
  ),
  preset("uc-package", "Gói", "Package", [
    box(0, 24, 280, 180),
    box(0, 0, 110, 24),
    label(10, 4, 92, "Tên gói", { fontSize: 13, fontBold: true }),
  ]),
];

export const USE_CASE_RELATION_BLOCKS = [
  preset("uc-association", "Liên kết", "Association đường nối dây", [association()]),
  preset("uc-directed", "Liên kết có hướng", "Directed association mũi tên", [
    link({ to: { cap: "arrow" } }),
  ]),
  preset("uc-include", "Include", "Include bao gồm", [dashedArrow("«include»")]),
  preset("uc-extend", "Extend", "Extend mở rộng", [dashedArrow("«extend»")]),
  preset("uc-generalization", "Tổng quát hóa", "Generalization kế thừa", [
    link({ to: { cap: "triangle" } }),
  ]),
  preset("uc-dependency", "Phụ thuộc", "Dependency", [dashedArrow()]),
];

export const USE_CASE_SAMPLE_BLOCKS = [
  preset("uc-sample-basic", "Mẫu liên kết", "Tác nhân actor use case association", [
    ...unit("actor", actor("Người dùng")),
    ...unit("login", place([useCase("Đăng nhập")], 210, 26)),
    association("actor", "login"),
  ]),
  preset("uc-sample-include", "Mẫu include", "Mẫu include bao gồm", [
    ...unit("post", [useCase("Đăng bài")]),
    ...unit("login", place([useCase("Đăng nhập")], 300, 0)),
    dashedArrow("«include»", "post", "login"),
  ]),
  preset("uc-sample-extend", "Mẫu extend", "Mẫu extend mở rộng", [
    ...unit("photo", [useCase("Đăng ảnh")]),
    ...unit("post", place([useCase("Đăng bài")], 300, 0)),
    dashedArrow("«extend»", "photo", "post"),
  ]),
  preset("uc-sample-diagram", "Sơ đồ mẫu", "Mẫu use case diagram", [
    ...unit("system", place(systemBoundary(320, 340, "Hệ thống tìm trọ"), 170, 0)),
    ...unit("actor", place(actor("Chủ trọ"), 0, 110)),
    ...unit("post", place([useCase("Đăng bài")], 250, 56)),
    ...unit("rooms", place([useCase("Quản lý phòng")], 250, 148)),
    ...unit("stats", place([useCase("Xem thống kê")], 250, 240)),
    association("actor", "post"),
    association("actor", "rooms"),
    association("actor", "stats"),
  ]),
];
