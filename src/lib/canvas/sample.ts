import {
  CURRENT_SCHEMA_VERSION,
  SHAPE_KINDS,
  type BoardSnapshot,
  type ShapeNode,
} from "@drawteam/contract";
import { createNode } from "./defaults";

const SAMPLE_AREA = { width: 3000, height: 2000 };
const SAMPLE_BOARD_ID = "board-starter";

/** Dữ liệu mẫu cho dev/test hiệu năng (DRA-15 dùng lại để thử ≥ 200 node). */
export function createSampleSnapshot(count: number): BoardSnapshot {
  const now = new Date().toISOString();
  const nodes: ShapeNode[] = [];
  for (let i = 0; i < count; i++) {
    const kind = SHAPE_KINDS[i % SHAPE_KINDS.length];
    const point = {
      x: Math.random() * SAMPLE_AREA.width,
      y: Math.random() * SAMPLE_AREA.height,
    };
    nodes.push(createNode(kind, point, nodes));
  }
  return {
    meta: {
      id: SAMPLE_BOARD_ID,
      title: "Sample Wireframe",
      schemaVersion: CURRENT_SCHEMA_VERSION,
      appVersion: "0.1.0",
      createdAt: now,
      updatedAt: now,
    },
    nodes,
    snapshots: [],
  };
}
