import type { ShapeNode } from "@fsd/contract";

/** Kiểu thiết bị của một Frame. `width`/`height` gồm cả vỏ máy, chân đế. */
export const DEVICES = [
  { id: "browser", label: "Browser", width: 1280, height: 800 },
  { id: "phone", label: "Phone", width: 390, height: 844 },
  { id: "watch", label: "Watch", width: 239, height: 332 },
  { id: "tablet", label: "Tablet", width: 820, height: 1180 },
  { id: "mac", label: "Mac", width: 1280, height: 800 },
  { id: "windows", label: "Windows", width: 1280, height: 800 },
  { id: "car", label: "Car info", width: 1280, height: 480 },
  { id: "tv", label: "TV", width: 1280, height: 780 },
] as const;

export type DeviceId = (typeof DEVICES)[number]["id"];

/* Contract không có trường riêng cho thiết bị: ghi vào `text`, thứ Frame không dùng tới
 * (dây nối cũng cất dữ liệu ở đó), nên đi theo được lưu file, đồng bộ, sao chép. */
const PREFIX = "device:";

export const deviceText = (id: DeviceId) => `${PREFIX}${id}`;

/** Frame vừa kéo ra, còn hiện bảng chọn kiểu. */
export const PENDING_LAYOUT = `${PREFIX}pick`;
/** Cỡ frame chờ chọn, đủ chỗ cho bảng ở 100%. */
export const PENDING_SIZE = { width: 640, height: 380 };
export const isPendingLayout = (node: Pick<ShapeNode, "kind" | "text">) =>
  node.kind === "frame" && node.text === PENDING_LAYOUT;

export function readDevice(node: Pick<ShapeNode, "kind" | "text">): DeviceId | null {
  if (node.kind !== "frame" || !node.text?.startsWith(PREFIX)) return null;
  const id = node.text.slice(PREFIX.length);
  return DEVICES.find((device) => device.id === id)?.id ?? null;
}

/** Theo cỡ gốc: [phần màn hình dùng được, dải thanh đầu trang / thanh bên]; [trái, trên, phải, dưới]. */
const SNAP_AREAS: Record<DeviceId, readonly (readonly [number, number, number, number])[]> = {
  browser: [
    [0, 52, 1280, 800],
    [0, 0, 1280, 52],
  ],
  mac: [
    [0, 38, 1280, 800],
    [0, 0, 1280, 38],
  ],
  windows: [
    [0, 32, 1280, 800],
    [0, 0, 1280, 32],
  ],
  phone: [
    [0, 54, 390, 844],
    [0, 0, 390, 54],
  ],
  tablet: [
    [0, 34, 820, 1180],
    [0, 0, 820, 34],
  ],
  watch: [[12, 44, 214, 288]],
  car: [
    [96, 16, 1264, 464],
    [16, 16, 96, 464],
  ],
  tv: [[14, 14, 1266, 706]],
};

/** Vùng để smart guide canh theo, co giãn theo cỡ frame, toạ độ bản vẽ. */
export function deviceSnapAreas(
  id: DeviceId,
  frame: { x: number; y: number; width: number; height: number }
) {
  const base = DEVICES.find((device) => device.id === id)!;
  const sx = frame.width / base.width;
  const sy = frame.height / base.height;
  return SNAP_AREAS[id].map(([left, top, right, bottom]) => ({
    left: frame.x + left * sx,
    top: frame.y + top * sy,
    right: frame.x + right * sx,
    bottom: frame.y + bottom * sy,
  }));
}

export interface DeviceShape {
  type: "rect" | "circle" | "line" | "text" | "path";
  config: Record<string, unknown>;
}

const INK = "#1F2937";
const LINE = "#9CA3AF";
const CHROME = "#F3F4F6";
const SCREEN = "#FFFFFF";

/** Nét icon của Lucide (lưới 24×24), cùng bộ icon với phần còn lại của app. */
const ICONS = {
  mapPin:
    "M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0 M15 10a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  music: "M9 18V5l12-2v13 M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0 M21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  phone:
    "M13.832 16.568a1 1 0 0 0 1.213-.303l.355-.465A2 2 0 0 1 17 15h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2A18 18 0 0 1 2 4a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v3a2 2 0 0 1-.8 1.6l-.468.351a1 1 0 0 0-.292 1.233 14 14 0 0 0 6.392 6.384",
  signal: "M2 20h.01 M7 20v-4 M12 20v-8 M17 20V8 M22 4v16",
  grid: "M3 3h7v7H3z M14 3h7v7h-7z M14 14h7v7h-7z M3 14h7v7H3z",
};

/** Hình vẽ vỏ máy trong hộp `width` × `height`, co giãn theo cỡ frame. */
export function deviceShapes(id: DeviceId, width: number, height: number): DeviceShape[] {
  const base = DEVICES.find((device) => device.id === id)!;
  const sx = width / base.width;
  const sy = height / base.height;
  const s = Math.min(sx, sy);
  const shapes: DeviceShape[] = [];

  const rect = (
    x: number,
    y: number,
    w: number,
    h: number,
    fill: string,
    radius: number | number[] = 0,
    stroke?: string,
    strokeWidth = 1
  ) =>
    shapes.push({
      type: "rect",
      config: {
        x: x * sx,
        y: y * sy,
        width: w * sx,
        height: h * sy,
        fill,
        cornerRadius: Array.isArray(radius) ? radius.map((r) => r * s) : radius * s,
        stroke,
        strokeWidth: stroke ? strokeWidth * s : 0,
      },
    });
  const circle = (x: number, y: number, radius: number) =>
    shapes.push({
      type: "circle",
      config: { x: x * sx, y: y * sy, radius: radius * s, fill: "#E5E7EB", stroke: LINE },
    });
  const line = (points: number[], color = LINE) =>
    shapes.push({
      type: "line",
      config: {
        points: points.map((value, index) => value * (index % 2 === 0 ? sx : sy)),
        stroke: color,
        strokeWidth: Math.max(1, 1.5 * s),
      },
    });
  const text = (x: number, y: number, value: string, size: number) =>
    shapes.push({
      type: "text",
      config: {
        x: x * sx,
        y: y * sy,
        text: value,
        fontSize: size * s,
        fontStyle: "bold",
        fill: INK,
      },
    });
  /** Icon cạnh `size`, tâm tại (cx, cy); giữ tỉ lệ khi frame bị kéo méo. */
  const icon = (name: keyof typeof ICONS, cx: number, cy: number, size: number) => {
    const k = (size * s) / 24;
    shapes.push({
      type: "path",
      config: {
        data: ICONS[name],
        x: cx * sx - 12 * k,
        y: cy * sy - 12 * k,
        scaleX: k,
        scaleY: k,
        stroke: INK,
        strokeWidth: 2,
        lineCap: "round",
        lineJoin: "round",
      },
    });
  };
  /** Sóng và pin trên thanh trạng thái, mép phải đặt tại `right`. */
  const status = (right: number, y: number) => {
    for (let i = 0; i < 3; i += 1) rect(right - 52 + i * 5, y + 8 - i * 3, 3, 4 + i * 3, INK);
    rect(right - 26, y + 2, 22, 10, SCREEN, 2, INK);
    rect(right - 24, y + 4, 14, 6, INK);
  };
  const dots = (y: number) => [18, 34, 50].forEach((x) => circle(x, y, 5));

  switch (id) {
    case "browser":
    case "mac":
    case "windows": {
      const bar = id === "browser" ? 52 : id === "mac" ? 38 : 32;
      rect(0, 0, 1280, 800, SCREEN, 10, INK);
      rect(0, 0, 1280, bar, CHROME, [10, 10, 0, 0], INK);
      if (id === "windows") {
        rect(10, 10, 12, 12, "#E5E7EB", 2, LINE);
        line([1150, 16, 1162, 16]);
        rect(1194, 10, 12, 12, CHROME, 0, LINE);
        line([1240, 10, 1252, 22]);
        line([1252, 10, 1240, 22]);
      } else {
        dots(bar / 2);
      }
      if (id === "browser") {
        rect(72, 12, 1120, 28, SCREEN, 14, LINE);
        text(86, 19, "https://", 14);
        text(1232, 14, "↻", 22);
      }
      break;
    }
    case "phone":
      rect(0, 0, 390, 844, SCREEN, 56, INK, 1.5);
      text(36, 20, "9:41", 16);
      rect(132, 14, 126, 30, INK, 15);
      status(362, 20);
      break;
    case "tablet":
      rect(0, 0, 820, 1180, SCREEN, 28, INK, 1.5);
      text(24, 10, "9:41", 15);
      status(800, 10);
      break;
    case "watch":
      rect(38, 0, 163, 60, CHROME, 8, INK, 1.5);
      rect(38, 272, 163, 60, CHROME, 8, INK, 1.5);
      rect(222, 104, 14, 40, CHROME, 4, INK, 1.5);
      rect(222, 166, 8, 56, CHROME, 3, INK, 1.5);
      rect(2, 34, 222, 264, CHROME, 62, INK, 2);
      rect(12, 44, 202, 244, SCREEN, 52, LINE, 1.5);
      text(140, 62, "10:09", 16);
      break;
    case "car":
      rect(0, 0, 1280, 480, INK, 28);
      rect(16, 16, 1248, 448, SCREEN, 12);
      rect(16, 16, 80, 448, CHROME, [12, 0, 0, 12]);
      line([96, 16, 96, 464]);
      text(38, 34, "9:41", 17);
      [96, 168, 240].forEach((y) => rect(30, y, 52, 52, SCREEN, 12, LINE));
      icon("signal", 56, 70, 20);
      icon("mapPin", 56, 122, 26);
      icon("music", 56, 194, 26);
      icon("phone", 56, 266, 26);
      icon("grid", 56, 434, 28);
      break;
    case "tv":
      rect(0, 0, 1280, 720, INK, 6);
      rect(14, 14, 1252, 692, SCREEN, 2);
      rect(604, 720, 72, 48, INK);
      rect(464, 768, 352, 12, INK, 6);
      break;
  }
  return shapes;
}
