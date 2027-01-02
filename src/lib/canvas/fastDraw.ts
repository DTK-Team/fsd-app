import type Konva from "konva";
import type { ShapeNode } from "@fsd/contract";
import type { Bounds } from "./frame";
import { ELLIPSE_RADIUS } from "./tokens";

/**
 * Vẽ tắt cho ô đơn giản: bỏ qua phần việc Konva làm cho mỗi hình (save/restore, tính biến đổi
 * riêng), chỉ còn lệnh tô và kẻ viền. Khối vẫn là khối Konva thật nên bấm, kéo, xuất PNG như cũ.
 *
 * `group`: thay cả khối. `box`: chỉ thay ô nền, chữ và vùng cắt vẫn do Konva lo.
 */
export type FastMode = "group" | "box" | null;

export function fastModeOf(node: ShapeNode): FastMode {
  const { kind, style, rotation, text } = node;
  if (kind !== "rect" && kind !== "frame") return null;
  if (kind === "frame" && text) return null; // frame thiết bị có hình vỏ máy đè lên
  const isPlain =
    !rotation &&
    !style.flipH &&
    !style.flipV &&
    !style.gradientEnabled &&
    !style.shadow &&
    !style.sketch &&
    style.strokeStyle !== "dashed" &&
    style.strokeStyle !== "dotted" &&
    style.borderRadius < ELLIPSE_RADIUS;
  if (!isPlain) return null;
  return kind === "rect" && !text ? "group" : "box";
}

/** Đang kéo chốt đổi cỡ hay xoay thì Konva co giãn khối, đường vẽ tắt không tính được. */
export const isUntransformed = (group: Konva.Group) =>
  group.scaleX() === 1 && group.scaleY() === 1 && group.rotation() === 0;

/** Hộp (kể cả nửa nét viền lấn ra ngoài) nằm gọn trong vùng cắt thì cắt hay không cũng như nhau. */
export function fitsInside(box: Bounds, area: Bounds, strokeWidth: number): boolean {
  const half = strokeWidth / 2;
  return (
    box.left - half >= area.left &&
    box.top - half >= area.top &&
    box.right + half <= area.right &&
    box.bottom + half <= area.bottom
  );
}

/** Thay `drawScene` của khối và ô nền; lúc nào không hợp lệ thì gọi lại đường vẽ gốc của Konva. */
export function installFastDraw(
  group: Konva.Group,
  box: Konva.Rect,
  mode: () => FastMode,
  /** Khối nằm trong frame: trả về vùng còn thấy (null là không còn gì). */
  clipArea: () => (() => Bounds | null) | undefined
) {
  /** Đường vẽ tắt cả khối bỏ qua bước cắt của Konva, nên chỉ dùng khi khối không lòi ra. */
  const needsClip = () => {
    const areaOf = clipArea();
    if (!areaOf) return false;
    const area = areaOf();
    const left = group.x();
    const top = group.y();
    const bounds = { left, top, right: left + box.width(), bottom: top + box.height() };
    return !area || !fitsInside(bounds, area, box.strokeWidth());
  };

  const draw = (canvas: Konva.Layer["canvas"] | undefined, top: Konva.Node | undefined) => {
    const layer = group.getLayer()!;
    const ctx = (canvas ?? layer.getCanvas()).getContext()._context;
    // Chỉ có dời và thu phóng: nhân thẳng toạ độ, khỏi phải đổi trạng thái của ctx.
    const [scaleX, , , scaleY, x, y] = layer.getAbsoluteTransform(top).getMatrix();
    ctx.beginPath();
    const left = x + group.x() * scaleX;
    const up = y + group.y() * scaleY;
    const width = box.width() * scaleX;
    const height = box.height() * scaleY;
    const radius = box.cornerRadius() as number;
    if (radius > 0) ctx.roundRect(left, up, width, height, radius * scaleX);
    else ctx.rect(left, up, width, height);
    const fill = box.fill();
    if (fill) {
      ctx.fillStyle = fill;
      ctx.fill();
    }
    const stroke = box.stroke() as string | undefined;
    const strokeWidth = box.strokeWidth();
    if (stroke && strokeWidth > 0) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = strokeWidth * scaleX;
      ctx.stroke();
    }
  };

  type Draw = (canvas?: Konva.Layer["canvas"], top?: Konva.Node) => Konva.Node;
  const override = (node: Konva.Node, own: Exclude<FastMode, null>) => {
    const target = node as unknown as { drawScene: Draw };
    const original = target.drawScene;
    target.drawScene = (canvas, top) => {
      // Đang co giãn, xoay hoặc mờ dần (hiện/ẩn khi zoom) thì để Konva vẽ.
      const isFast =
        mode() === own &&
        isUntransformed(group) &&
        node.getAbsoluteOpacity() === 1 &&
        !(own === "group" && needsClip());
      if (!isFast) return original.call(node, canvas, top);
      if (node.isVisible()) draw(canvas, top);
      return node;
    };
  };
  override(group, "group");
  override(box, "box");
}
