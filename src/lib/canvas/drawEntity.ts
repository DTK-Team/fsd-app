import type { ShapeStyle } from "@fsd/contract";
import { columnKeys, ENTITY_FONT_SIZE, entityMetrics, type Column, type Entity } from "./entity";
import type { BoxBounds } from "./frame";
import { NODE_COLORS } from "./tokens";

type Area = Pick<BoxBounds, "width" | "height"> & { x: number; y: number };

/** Vẽ tên và ba cột (khóa, tên, kiểu) đè lên ô nền của thực thể. */
export function drawEntity(
  ctx: CanvasRenderingContext2D,
  { name, columns }: Entity,
  { x, y, width, height }: Area,
  style: ShapeStyle
) {
  const fontSize = style.fontSize ?? ENTITY_FONT_SIZE;
  const { header, row, padding } = entityMetrics(fontSize);
  const family = style.fontFamily ?? "sans-serif";
  const color = style.color ?? NODE_COLORS.text;
  const line = style.stroke ?? NODE_COLORS.text;
  const font = (weight = "") => `${weight} ${fontSize}px "${family}", sans-serif`;
  const rule = (x1: number, y1: number, x2: number, y2: number) => {
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  };

  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, width, height);
  ctx.clip();
  ctx.fillStyle = color;
  ctx.strokeStyle = line;
  ctx.lineWidth = 1;
  ctx.textBaseline = "middle";

  ctx.font = font("bold");
  ctx.textAlign = "center";
  ctx.fillText(name, x + width / 2, y + header / 2, width - padding * 2);

  if (columns.length > 0) {
    rule(x, y + header, x + width, y + header);
    ctx.font = font();
    ctx.textAlign = "left";
    const widest = (read: (column: Column) => string) =>
      Math.max(0, ...columns.map((column) => ctx.measureText(read(column)).width));
    const keys = widest(columnKeys);
    const keyEnd = keys ? keys + padding * 2 : 0;
    const types = widest((column) => column.type);
    // Cột kiểu chiếm không quá nửa phần còn lại, để tên thuộc tính luôn đọc được.
    const typeWidth = Math.min(types, (width - keyEnd) / 2 - padding * 2);
    const typeStart = width - typeWidth - padding * 2;
    if (keyEnd) rule(x + keyEnd, y + header, x + keyEnd, y + height);
    if (types) rule(x + typeStart, y + header, x + typeStart, y + height);
    for (const [index, column] of columns.entries()) {
      const middle = y + header + padding / 2 + row * (index + 0.5);
      const left = x + keyEnd + padding;
      const nameWidth = Math.max(1, typeStart - keyEnd - padding * 2);
      if (keyEnd) ctx.fillText(columnKeys(column), x + padding, middle);
      ctx.fillText(column.name, left, middle, nameWidth);
      // Khóa chính gạch chân, theo cách ký hiệu định danh trong sơ đồ dữ liệu.
      if (column.pk) {
        const length = Math.min(nameWidth, ctx.measureText(column.name).width);
        rule(left, middle + fontSize * 0.55, left + length, middle + fontSize * 0.55);
      }
      if (types) ctx.fillText(column.type, x + typeStart + padding, middle, typeWidth);
    }
  }
  ctx.restore();
}
