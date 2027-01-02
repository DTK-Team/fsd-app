import type { ShapeNode } from "@fsd/contract";
import { resizeFontFactor } from "./fontScale";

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
  const fontSize = factor === null ? current : Math.max(6, Math.round(current * factor));
  return { width, height: entityHeight(readEntity(node.text), fontSize), fontSize };
}
