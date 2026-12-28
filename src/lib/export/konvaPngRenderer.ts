import type Konva from "konva";
import { CANVAS_COLORS, GRID_DOT_RADIUS, GRID_SIZE } from "../canvas/tokens";
import type { ExportBackground, ExportRect, ExportScale } from "./pngExport";

const EXPORT_WHITE_BG = "#FFFFFF";

export interface RenderKonvaPngOptions {
  stage: Konva.Stage;
  layer: Konva.Layer;
  rect: ExportRect;
  scale: ExportScale;
  background: ExportBackground;
  includeGrid: boolean;
  includeNodeIds: ReadonlySet<string> | null;
}

export async function renderKonvaLayerToPngBlob(options: RenderKonvaPngOptions): Promise<Blob> {
  const { stage, layer, rect, scale, background, includeGrid, includeNodeIds } = options;
  const prevPos = { x: stage.x(), y: stage.y() };
  const prevScale = { x: stage.scaleX(), y: stage.scaleY() };
  const hiddenChildren: Konva.Node[] = [];

  let layerCanvas: HTMLCanvasElement;
  try {
    if (includeNodeIds) {
      for (const child of layer.getChildren()) {
        if (!includeNodeIds.has(child.id()) && child.visible()) {
          child.visible(false);
          hiddenChildren.push(child);
        }
      }
    }
    stage.position({ x: 0, y: 0 });
    stage.scale({ x: 1, y: 1 });
    layerCanvas = layer.toCanvas({
      x: rect.x,
      y: rect.y,
      width: rect.width,
      height: rect.height,
      pixelRatio: scale,
    });
  } finally {
    for (const child of hiddenChildren) {
      child.visible(true);
    }
    stage.position(prevPos);
    stage.scale(prevScale);
    stage.batchDraw();
  }

  const outWidth = Math.max(1, Math.round(rect.width * scale));
  const outHeight = Math.max(1, Math.round(rect.height * scale));
  const outCanvas = document.createElement("canvas");
  outCanvas.width = outWidth;
  outCanvas.height = outHeight;
  const ctx = outCanvas.getContext("2d");
  if (!ctx) {
    throw new Error("PNG_CONTEXT_FAILED");
  }

  if (background === "white") {
    ctx.fillStyle = EXPORT_WHITE_BG;
    ctx.fillRect(0, 0, outWidth, outHeight);
  }

  if (includeGrid) {
    ctx.fillStyle = CANVAS_COLORS.gridDot;
    const dotSize = Math.max(1, Math.round(GRID_DOT_RADIUS * 2 * scale));
    const offset = dotSize / 2;
    const startX = Math.ceil(rect.x / GRID_SIZE) * GRID_SIZE;
    const startY = Math.ceil(rect.y / GRID_SIZE) * GRID_SIZE;
    const endX = rect.x + rect.width;
    const endY = rect.y + rect.height;
    for (let wx = startX; wx <= endX; wx += GRID_SIZE) {
      const px = Math.round((wx - rect.x) * scale - offset);
      for (let wy = startY; wy <= endY; wy += GRID_SIZE) {
        const py = Math.round((wy - rect.y) * scale - offset);
        ctx.fillRect(px, py, dotSize, dotSize);
      }
    }
  }

  ctx.drawImage(layerCanvas, 0, 0, outWidth, outHeight);

  return new Promise<Blob>((resolve, reject) => {
    outCanvas.toBlob((blob) => {
      if (blob) {
        resolve(blob);
      } else {
        reject(new Error("PNG_ENCODE_FAILED"));
      }
    }, "image/png");
  });
}
