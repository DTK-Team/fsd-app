import type { ShapeStyle } from "@fsd/contract";
import { columnKeys, ENTITY_FONT_SIZE, entityColumns, entityMetrics, type Entity } from "./entity";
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
    const { keyEnd, typeStart, typeWidth, nameWidth, hasTypes } = entityColumns(
      { name, columns },
      width,
      padding,
      (text) => ctx.measureText(text).width
    );
    if (keyEnd) rule(x + keyEnd, y + header, x + keyEnd, y + height);
    if (hasTypes) rule(x + typeStart, y + header, x + typeStart, y + height);
    for (const [index, column] of columns.entries()) {
      const middle = y + header + padding / 2 + row * (index + 0.5);
      const left = x + keyEnd + padding;
      if (keyEnd) ctx.fillText(columnKeys(column), x + padding, middle);
      ctx.fillText(column.name, left, middle, nameWidth);
      // Khóa chính gạch chân, theo cách ký hiệu định danh trong sơ đồ dữ liệu.
      if (column.pk) {
        const length = Math.min(nameWidth, ctx.measureText(column.name).width);
        rule(left, middle + fontSize * 0.55, left + length, middle + fontSize * 0.55);
      }
      if (hasTypes) ctx.fillText(column.type, x + typeStart + padding, middle, typeWidth);
    }
  }
  ctx.restore();
}
