import type { ShapeNode } from "@fsd/contract";
import { resizeFontFactor } from "./fontScale";
import { scaleFontSize } from "./measureText";
import { MAX_NODE_SIZE, MIN_NODE_SIZE } from "./tokens";

/*
 * Thực thể (ERD) là một khối `rect`, dữ liệu nằm trong `text` giống cách dây nối lưu: không phải
 * đổi contract, và thêm thuộc tính không phải thêm khối.
 */
const PREFIX = "entity:";

export interface Column {
  name: string;
  type: string;
  pk?: boolean;
  fk?: boolean;
  unique?: boolean;
  nullable?: boolean;
}

export interface Entity {
  name: string;
  columns: Column[];
}

export const ENTITY_FONT_SIZE = 13;

export const isEntity = (node: Pick<ShapeNode, "kind" | "text">) =>
  node.kind === "rect" && (node.text?.startsWith(PREFIX) ?? false);

export const writeEntity = (entity: Entity): string => PREFIX + JSON.stringify(entity);

/** Dữ liệu hỏng (file sửa tay, máy khác ghi dở) thì thành thực thể rỗng, không làm vỡ canvas. */
export function readEntity(text: string | null | undefined): Entity {
  try {
    const raw = JSON.parse((text ?? "").slice(PREFIX.length)) as Partial<Entity>;
    const columns = Array.isArray(raw.columns) ? raw.columns : [];
    return {
      name: String(raw.name ?? ""),
      columns: columns.map((column) => ({
        ...column,
        name: String(column?.name ?? ""),
        type: String(column?.type ?? ""),
      })),
    };
  } catch {
    return { name: "", columns: [] };
  }
}

/** Một dòng đọc được, cho màn so sánh xung đột. */
export function entitySummary(text: string): string {
  const { name, columns } = readEntity(text);
  return columns.length ? `${name}: ${columns.map((column) => column.name).join(", ")}` : name;
}

/** Ký hiệu cột khóa, theo thứ tự thường gặp trong công cụ ERD. */
export const columnKeys = ({ pk, fk, unique, nullable }: Column): string =>
  [pk && "PK", fk && "FK", unique && "U", nullable && "N"].filter(Boolean).join(",");

const HEADER_RATIO = 2.4;
const ROW_RATIO = 1.7;
const PADDING_RATIO = 0.6;
/** Bề rộng trung bình một ký tự so với cỡ chữ: đủ để ước lượng, không cần đo bằng canvas. */
const CHAR_RATIO = 0.6;
const MIN_WIDTH = 160;

export function entityMetrics(fontSize: number) {
  return {
    header: Math.round(fontSize * HEADER_RATIO),
    row: Math.round(fontSize * ROW_RATIO),
    padding: Math.round(fontSize * PADDING_RATIO),
  };
}

export function entityHeight(entity: Entity, fontSize: number): number {
  const { header, row, padding } = entityMetrics(fontSize);
  const rows = entity.columns.length;
  return rows === 0 ? header : header + rows * row + padding;
}

/** Số ký tự dài nhất của từng cột: khóa, tên, kiểu. */
export function columnLengths({ columns }: Entity) {
  const longest = (read: (column: Column) => string) =>
    Math.max(0, ...columns.map((column) => read(column).length));
  return {
    keys: longest(columnKeys),
    name: longest((column) => column.name),
    type: longest((column) => column.type),
  };
}

/** Bề ngang vừa đủ để không phải bóp chữ. */
export function entityWidth(entity: Entity, fontSize: number): number {
  const { keys, name, type } = columnLengths(entity);
  const { padding } = entityMetrics(fontSize);
  const char = fontSize * CHAR_RATIO;
  const body = (keys + name + type) * char + padding * (keys ? 6 : 4);
  const title = entity.name.length * char + padding * 2;
  return Math.ceil(Math.max(MIN_WIDTH, body, title));
}

/** Đổi cỡ thực thể: kéo góc phóng cỡ chữ, kéo ngang chỉ đổi bề rộng; chiều cao theo số dòng. */
export function resizeEntity(node: ShapeNode, width: number, height: number) {
  const factor = resizeFontFactor(width / node.width, height / node.height);
  const current = node.style.fontSize ?? ENTITY_FONT_SIZE;
  const fontSize = factor === null ? current : scaleFontSize(current, factor);
  return {
    ...clampEntitySize(width, entityHeight(readEntity(node.text), fontSize)),
    fontSize,
  };
}

const clampSide = (value: number) => Math.min(MAX_NODE_SIZE, Math.max(MIN_NODE_SIZE, value));

export const clampEntitySize = (width: number, height: number) => ({
  width: clampSide(width),
  height: clampSide(height),
});

type Measure = (text: string) => number;

/** Vạch chia cột, tính từ mép trái. Vẽ và dò chỗ bấm dùng chung để luôn khớp nhau. */
export function entityColumns(
  { columns }: Entity,
  width: number,
  padding: number,
  measure: Measure
) {
  const widest = (read: (column: Column) => string) =>
    Math.max(0, ...columns.map((column) => measure(read(column))));
  const keys = widest(columnKeys);
  const keyEnd = keys ? keys + padding * 2 : 0;
  const types = widest((column) => column.type);
  // Cột kiểu chiếm không quá nửa phần còn lại, để tên thuộc tính luôn đọc được.
  const typeWidth = Math.min(types, (width - keyEnd) / 2 - padding * 2);
  const typeStart = width - typeWidth - padding * 2;
  const nameWidth = Math.max(1, typeStart - keyEnd - padding * 2);
  return { keyEnd, typeStart, typeWidth, nameWidth, hasTypes: types > 0 };
}

export type EntityField = { field: "title" } | { field: "name" | "type"; index: number };

/** Ô chữ (toạ độ trong thực thể) để đặt ô nhập đè lên. */
export interface EntityCell {
  x: number;
  y: number;
  width: number;
  height: number;
}

export function entityCell(
  entity: Entity,
  width: number,
  fontSize: number,
  target: EntityField,
  measure: Measure
): EntityCell {
  const { header, row, padding } = entityMetrics(fontSize);
  if (target.field === "title") return { x: 0, y: 0, width, height: header };
  const { keyEnd, typeStart } = entityColumns(entity, width, padding, measure);
  const y = header + padding / 2 + row * target.index;
  return target.field === "name"
    ? { x: keyEnd, y, width: typeStart - keyEnd, height: row }
    : { x: typeStart, y, width: width - typeStart, height: row };
}

/** Chữ nằm ngay dưới điểm bấm; bấm vào chỗ trống hoặc cột khóa thì null. */
export function entityTextAt(
  entity: Entity,
  width: number,
  fontSize: number,
  point: { x: number; y: number },
  measure: Measure,
  measureTitle: Measure = measure
): EntityField | null {
  const { header, row, padding } = entityMetrics(fontSize);
  const near = (start: number, length: number) =>
    point.x >= start - padding && point.x <= start + length + padding;
  if (point.y >= 0 && point.y < header) {
    const length = Math.min(width, measureTitle(entity.name));
    return near((width - length) / 2, length) ? { field: "title" } : null;
  }
  const index = Math.floor((point.y - header - padding / 2) / row);
  const column = entity.columns[index];
  if (!column) return null;
  const { keyEnd, typeStart, nameWidth, typeWidth } = entityColumns(
    entity,
    width,
    padding,
    measure
  );
  if (near(keyEnd + padding, Math.min(nameWidth, measure(column.name)))) {
    return { field: "name", index };
  }
  if (near(typeStart + padding, Math.min(typeWidth, measure(column.type)))) {
    return { field: "type", index };
  }
  return null;
}
