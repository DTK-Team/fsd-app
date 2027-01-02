import type { ShapeNode } from "@fsd/contract";
import { validateTextContent } from "../inspector/propertyUtils";
import { ICON_FONT_FAMILY } from "./blocks/icons";
import { isConnector, readConnector, writeConnector, type Connector } from "./connector";
import { DEFAULT_TEXT } from "./defaults";
import { groupOf } from "./membership";
import { parseNavbarText, replaceNavbarField } from "./navbar";
import { isEllipseShape, isPolygonKind } from "./shapes";

/** Tên gắn cho Konva.Text sửa được, kèm thuộc tính `fieldIndex` (navbar có nhiều chữ). */
export const TEXT_FIELD_NAME = "text-field";

/** Khối mở được trình sửa chữ. Trong component ghép, phần không có chữ chỉ là nền trang trí. */
export function canEditText(node: ShapeNode | undefined): boolean {
  if (!node || node.style.fontFamily === ICON_FONT_FAMILY) return false;
  if (isConnector(node)) return true;
  if (groupOf(node) && !node.text) return false;
  return isEllipseShape(node) || isPolygonKind(node.kind)
    ? true
    : ["text", "button", "input", "navbar"].includes(node.kind);
}

export function nodeText(node: ShapeNode): string {
  return node.text ?? DEFAULT_TEXT[node.kind] ?? "";
}

/** Dây nối có ba nhãn: 0 = giữa dây, 1 = đầu đầu, 2 = đầu cuối. */
function connectorLabels({ label, from, to }: Connector): string[] {
  return [label, from.label, to.label];
}

function replaceConnectorLabel(connector: Connector, index: number, value: string): string {
  const { from, to } = connector;
  if (index === 1) return writeConnector({ ...connector, from: { ...from, label: value } });
  if (index === 2) return writeConnector({ ...connector, to: { ...to, label: value } });
  return writeConnector({ ...connector, label: value });
}

export function readField(node: ShapeNode, fieldIndex: number): string {
  if (isConnector(node)) return connectorLabels(readConnector(node))[fieldIndex] ?? "";
  const text = nodeText(node);
  return node.kind === "navbar" ? (parseNavbarText(text)[fieldIndex] ?? "") : text;
}

export type TextEditResult =
  { type: "unchanged" } | { type: "save"; text: string } | { type: "invalid"; message: string };

/** Chuẩn hoá NFC, bỏ xuống dòng ở khối một dòng, kiểm tra độ dài rồi trả về việc cần làm. */
export function resolveTextEdit(node: ShapeNode, fieldIndex: number, raw: string): TextEditResult {
  const normalized = raw.normalize("NFC");
  const value = node.kind === "text" ? normalized : normalized.replace(/\s*\n\s*/g, " ");
  if (value === readField(node, fieldIndex)) return { type: "unchanged" };
  if (isConnector(node)) {
    const message = validateTextContent(value);
    if (message) return { type: "invalid", message };
    return { type: "save", text: replaceConnectorLabel(readConnector(node), fieldIndex, value) };
  }
  // Chữ rỗng làm khối chữ biến mất và không bấm lại được: giữ nội dung cũ.
  const wouldVanish = node.kind === "text" || Boolean(groupOf(node));
  if (wouldVanish && value.trim() === "") return { type: "unchanged" };
  const text =
    node.kind === "navbar" ? replaceNavbarField(nodeText(node), fieldIndex, value) : value;
  const message = validateTextContent(text);
  return message ? { type: "invalid", message } : { type: "save", text };
}
