import type { ShapeStyle } from "@fsd/contract";
import { ENTITY_FONT_SIZE, entityHeight, writeEntity } from "../entity";
import { NODE_COLORS as C } from "../tokens";
import {
  box,
  ellipse,
  hline,
  label,
  link,
  muted,
  place,
  preset,
  unit,
  shape,
  type BlockPart,
} from "./parts";

const ROW_HEIGHT = 24;
const ENTITY_WIDTH = 220;
const centered = { textAlign: "center" } as const;

interface Attribute {
  name: string;
  type: string;
  /** Định danh: gạch chân và ký hiệu <pi> như CDM của PowerDesigner. */
  identifier?: boolean;
}

const attributeRow = ({ name, type, identifier }: Attribute, y: number): BlockPart[] => [
  label(12, y, 96, name, { fontSize: 13, textUnderline: identifier }),
  ...(identifier ? [muted(112, y, 30, "<pi>")] : []),
  muted(146, y, 66, type),
];

function entity(name: string, attributes: Attribute[]): BlockPart[] {
  const data = {
    name,
    columns: attributes.map(({ name, type, identifier }) => ({
      name,
      type,
      ...(identifier && { pk: true }),
    })),
  };
  return [
    {
      ...box(0, 0, ENTITY_WIDTH, entityHeight(data, ENTITY_FONT_SIZE), {
        stroke: C.text,
        strokeWidth: 1,
        fontSize: ENTITY_FONT_SIZE,
      }),
      text: writeEntity(data),
    },
  ];
}

const DEFAULT_ATTRIBUTES: Attribute[] = [
  { name: "Mã", type: "Integer", identifier: true },
  { name: "Tên", type: "Text" },
  { name: "Ngày tạo", type: "Date" },
];

type Cardinality = "0,1" | "1,1" | "0,n" | "1,n";

/** Quan hệ: ký hiệu chân quạ tự vẽ theo bản số ghi ở hai đầu. */
const relationship = (left: Cardinality, right: Cardinality, name = "quan hệ", ends?: string[]) =>
  link({
    from: { unit: ends?.[0], cap: "crow", label: left },
    to: { unit: ends?.[1], cap: "crow", label: right },
    label: name,
  });

const plainLink = (from: string, to: string, fromLabel = "", toLabel = "") =>
  link({ from: { unit: from, label: fromLabel }, to: { unit: to, label: toLabel } });

/** Chỉ một đầu có bản số. */
const lineEnd = (cardinality: Cardinality) => link({ to: { cap: "crow", label: cardinality } });

const diamond = (width: number, height: number, inset = 0, style: Partial<ShapeStyle> = {}) =>
  shape("diamond", inset * 2, inset, width - inset * 4, height - inset * 2, style);

const association = (name: string, attributes: string[]): BlockPart[] => [
  box(0, 0, 160, 36 + attributes.length * ROW_HEIGHT + 8, { borderRadius: 16 }),
  label(0, 10, 160, name, { ...centered, fontBold: true }),
  hline(0, 34, 160, C.text),
  ...attributes.map((text, i) => label(16, 42 + i * ROW_HEIGHT, 128, text, { fontSize: 13 })),
];

const inheritance = (): BlockPart[] => [
  shape("triangle", 0, 0, 60, 40),
  label(0, 20, 60, "ISA", { ...centered, fontSize: 12, fontBold: true }),
];

const fdBox = (text: string): BlockPart[] => [
  box(0, 0, 120, 40, { borderRadius: 4, stroke: C.text, strokeWidth: 1 }),
  label(0, 11, 120, text, centered),
];

/** Mũi tên từ vế xác định sang vế phụ thuộc. */
const determines = (from: string, to: string) =>
  link({ from: { unit: from }, to: { unit: to, cap: "arrow" } });

export const ENTITY_BLOCKS = [
  preset("cdm-entity", "Thực thể", "Entity có thuộc tính", entity("Thực thể", DEFAULT_ATTRIBUTES)),
  preset("cdm-entity-simple", "Thực thể rút gọn", "Entity chỉ có tên", entity("Thực thể", [])),
  preset("cdm-weak-entity", "Thực thể yếu", "Weak entity", [
    box(0, 0, 160, 60),
    box(5, 5, 150, 50),
    label(0, 22, 160, "Thực thể yếu", { ...centered, fontBold: true }),
  ]),
  preset("cdm-associative-entity", "Thực thể kết hợp", "Associative entity", [
    box(0, 0, 180, 84),
    diamond(180, 84, 0, { fill: null }),
    label(0, 34, 180, "Kết hợp", { ...centered, fontBold: true }),
  ]),
];

export const ATTRIBUTE_BLOCKS = [
  preset("cdm-attribute-row", "Dòng thuộc tính", "Attribute row", [
    ...attributeRow({ name: "Thuộc tính", type: "Text" }, 0),
  ]),
  preset("cdm-identifier-row", "Dòng định danh", "Identifier key primary pi", [
    ...attributeRow({ name: "Mã", type: "Integer", identifier: true }, 0),
  ]),
  preset("cdm-attribute", "Thuộc tính", "Attribute elip", [ellipse(0, 0, 130, 52, "Thuộc tính")]),
  preset("cdm-key-attribute", "Thuộc tính khóa", "Key attribute identifier", [
    ellipse(0, 0, 130, 52, "Mã", { textUnderline: true }),
  ]),
  preset("cdm-derived-attribute", "Thuộc tính suy ra", "Derived attribute", [
    ellipse(0, 0, 130, 52, "Suy ra", { strokeStyle: "dashed" }),
  ]),
  preset("cdm-multivalued-attribute", "Thuộc tính đa trị", "Multivalued attribute", [
    ellipse(0, 0, 130, 56, ""),
    ellipse(5, 5, 120, 46, "Đa trị"),
  ]),
];

export const FD_BLOCKS = [
  preset("cdm-fd", "Phụ thuộc hàm", "Functional dependency FD xác định", [
    ...unit("x", fdBox("MaSV")),
    ...unit("y", place(fdBox("HoTen"), 220, 0)),
    determines("x", "y"),
  ]),
  preset("cdm-fd-many", "Phụ thuộc hàm nhiều vế", "Functional dependency FD nhiều thuộc tính", [
    ...unit("x", place(fdBox("MaSV"), 0, 60)),
    ...unit("a", place(fdBox("HoTen"), 220, 0)),
    ...unit("b", place(fdBox("NgaySinh"), 220, 60)),
    ...unit("c", place(fdBox("Lop"), 220, 120)),
    determines("x", "a"),
    determines("x", "b"),
    determines("x", "c"),
  ]),
];

export const CDM_RELATION_BLOCKS = [
  preset("cdm-one-one", "Quan hệ 1 - 1", "One to one relationship", [relationship("1,1", "1,1")]),
  preset("cdm-one-many", "Quan hệ 1 - n", "One to many relationship", [relationship("1,1", "0,n")]),
  preset("cdm-many-many", "Quan hệ n - n", "Many to many relationship", [
    relationship("0,n", "0,n"),
  ]),
  preset("cdm-non-identifying", "Quan hệ không định danh", "Non identifying relationship nét đứt", [
    {
      ...relationship("1,1", "0,n"),
      style: { fill: null, strokeStyle: "dashed" },
    },
  ]),
  preset("cdm-link", "Đường nối", "Link line", [link()]),
  preset("cdm-relationship", "Quan hệ (Chen)", "Hình thoi Relationship diamond Chen", [
    diamond(150, 80),
    label(0, 32, 150, "Quan hệ", centered),
  ]),
  preset("cdm-identifying", "Định danh (Chen)", "Quan hệ Identifying relationship", [
    diamond(160, 88),
    diamond(160, 88, 6),
    label(0, 36, 160, "Định danh", centered),
  ]),
  preset(
    "cdm-association",
    "Association",
    "Association liên kết có thuộc tính",
    association("Liên kết", ["Số lượng"])
  ),
  preset("cdm-inheritance", "Kế thừa", "Inheritance ISA", inheritance()),
];

export const CARDINALITY_BLOCKS = [
  preset("cdm-end-one", "Đúng một (1,1)", "Exactly one cardinality", [lineEnd("1,1")]),
  preset("cdm-end-zero-one", "Không hoặc một", "Zero or one 0,1 cardinality", [lineEnd("0,1")]),
  preset("cdm-end-one-many", "Một hoặc nhiều", "One or many 1,n cardinality", [lineEnd("1,n")]),
  preset("cdm-end-zero-many", "Không hoặc nhiều", "Zero or many 0,n", [lineEnd("0,n")]),
];

const OWNER: Attribute[] = [
  { name: "Mã chủ trọ", type: "Integer", identifier: true },
  { name: "Họ tên", type: "Text" },
  { name: "SĐT", type: "Text" },
];
const POST: Attribute[] = [
  { name: "Mã bài", type: "Integer", identifier: true },
  { name: "Tiêu đề", type: "Text" },
  { name: "Giá thuê", type: "Money" },
];

const ORDER: Attribute[] = [
  { name: "Mã đơn", type: "Integer", identifier: true },
  { name: "Ngày đặt", type: "Date" },
];
const PRODUCT: Attribute[] = [
  { name: "Mã SP", type: "Integer", identifier: true },
  { name: "Tên", type: "Text" },
];

const simpleEntity = (name: string): BlockPart[] =>
  entity(name, [{ name: "Mã", type: "Integer", identifier: true }]);

export const CDM_SAMPLE_BLOCKS = [
  preset("cdm-sample-one-many", "Mẫu 1 - n", "Mẫu one to many", [
    ...unit("owner", entity("Chủ trọ", OWNER)),
    ...unit("post", place(entity("Bài đăng", POST), ENTITY_WIDTH + 180, 0)),
    relationship("1,1", "0,n", "đăng", ["owner", "post"]),
  ]),
  preset("cdm-sample-association", "Mẫu n - n", "Mẫu many to many association", [
    ...unit("order", entity("Đơn hàng", ORDER)),
    ...unit("detail", place(association("Chi tiết", ["Số lượng"]), 310, 12)),
    ...unit("product", place(entity("Sản phẩm", PRODUCT), 560, 0)),
    plainLink("order", "detail", "1,n"),
    plainLink("detail", "product", "", "0,n"),
  ]),
  preset("cdm-sample-inheritance", "Mẫu kế thừa", "Mẫu inheritance ISA", [
    ...unit("parent", place(simpleEntity("Người dùng"), 130, 0)),
    ...unit("isa", place(inheritance(), 210, 100)),
    ...unit("child-1", place(simpleEntity("Chủ trọ"), 0, 190)),
    ...unit("child-2", place(simpleEntity("Người thuê"), 260, 190)),
    plainLink("parent", "isa"),
    plainLink("isa", "child-1"),
    plainLink("isa", "child-2"),
  ]),
];
