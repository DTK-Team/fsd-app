import { computed, shallowRef } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { PASTE_OFFSET } from "../lib/canvas/tokens";
import { isConnector, readConnector, remapConnector } from "../lib/canvas/connector";
import { findContainedNodes, unionBounds } from "../lib/canvas/frame";
import { buildHierarchy, unitOf, type Unit } from "../lib/canvas/hierarchy";
import { newFramesShift } from "../lib/canvas/frameRules";
import { frameOfNodes } from "../lib/canvas/frameScope";
import {
  freedomOf,
  groupOf,
  membershipOf,
  parentRefOf,
  refOf,
  withGroup,
  ACTOR_PREFIX,
  isActor,
} from "../lib/canvas/membership";
import { makeId } from "../lib/canvas/id";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

// Clipboard nội bộ (không dùng clipboard OS ở v1).
const clipboard = shallowRef<ShapeNode[]>([]);
let pasteCount = 0;
/** Frame chứa khối lúc chép, để dán sang frame khác vẫn đúng vị trí tương đối. */
let sourceFrame: { ref: string; left: number; top: number } | null = null;
/** Frame nhận lần dán gần nhất: đổi frame thì đếm lại độ lệch từ đầu. */
let lastTarget: string | null = null;
const hasClipboard = computed(() => clipboard.value.length > 0);

export function useClipboard(board: Board, selection: Selection, ensureCanEdit: () => boolean) {
  /** Chọn frame là chép cả những khối nằm trong nó, và dây nối giữa các khối được chép. */
  function withFrameContents(ids: readonly string[]): string[] {
    const all = board.nodes.value;
    const picked = new Set(ids);
    const frames = new Set(ids.filter((id) => all.get(id)?.kind === "frame"));
    if (frames.size === 0) return [...picked];
    for (const [id, frame] of frameOfNodes(all.values())) if (frames.has(frame)) picked.add(id);
    const refs = new Set([...picked].flatMap((id) => (all.has(id) ? [refOf(all.get(id)!)] : [])));
    for (const node of all.values()) {
      const { from, to } = readConnector(node);
      if (isConnector(node) && from.ref && to.ref && refs.has(from.ref) && refs.has(to.ref)) {
        picked.add(node.id);
      }
    }
    return [...picked];
  }

  function selectedNodes(): ShapeNode[] {
    const nodes = withFrameContents(selection.ids.value)
      .map((id) => board.nodes.value.get(id))
      .filter((node): node is ShapeNode => node !== undefined)
      .sort((a, b) => a.zIndex - b.zIndex);
    // Chép riêng phần đã mở khóa: bản sao là khối đơn nằm trong component, không phải component mới.
    const attached = new Set(nodes.filter((node) => !freedomOf(node)).map(groupOf));
    const isWhole = (group: string) =>
      attached.has(group) ||
      [...board.nodes.value.values()].every(
        (node) => groupOf(node) !== group || nodes.includes(node)
      );
    return nodes.map((node) => {
      const group = groupOf(node);
      if (!group || isWhole(group)) return node;
      const parent = freedomOf(node) === "loose" ? parentRefOf(node) : group;
      return { ...node, groupId: parent === undefined ? null : membershipOf(node.id, parent) };
    });
  }

  /** Frame đang được chọn để dán vào; null nếu đang chọn thứ khác hoặc chính khối vừa chép. */
  function targetFrame(): Unit | null {
    const hierarchy = buildHierarchy(board.nodes.value.values());
    const units = new Set(
      selection.ids.value.map((id) => {
        const node = board.nodes.value.get(id);
        return node && unitOf(node, hierarchy);
      })
    );
    const [unit] = units;
    if (units.size !== 1 || !unit?.isFrame) return null;
    // Chép cả frame thì không dán vào trong frame khác.
    if (clipboard.value.some((node) => node.kind === "frame")) return null;
    const copied = new Set(clipboard.value.map((node) => node.id));
    return unit.nodes.some((node) => copied.has(node.id)) ? null : unit;
  }

  function frameOf(nodes: ShapeNode[]) {
    const hierarchy = buildHierarchy(board.nodes.value.values());
    const copied = new Set(nodes.map((node) => node.id));
    const first = board.nodes.value.get(nodes[0].id);
    for (let at = first && unitOf(first, hierarchy)?.parent; at; at = at.parent) {
      if (at.isFrame && !at.nodes.some((node) => copied.has(node.id))) {
        return { ref: at.ref, left: at.bounds.left, top: at.bounds.top };
      }
    }
    return null;
  }

  /** Quãng dời để bản sao rơi vào trong `frame`. */
  function shiftInto(frame: Unit) {
    if (lastTarget !== frame.ref) pasteCount = 1;
    lastTarget = frame.ref;
    const box = unionBounds(clipboard.value);
    const { left, top, right, bottom } = frame.bounds;
    // Dán lại chính frame nguồn thì lệch ngay từ lần đầu, kẻo đè khít lên bản gốc.
    const step = PASTE_OFFSET * (sourceFrame?.ref === frame.ref ? pasteCount : pasteCount - 1);
    const wantedX = sourceFrame
      ? box.left - sourceFrame.left + left
      : (left + right - box.width) / 2;
    const wantedY = sourceFrame ? box.top - sourceFrame.top + top : (top + bottom - box.height) / 2;
    // Khối con bị cắt theo frame nên giữ bản sao nằm trong khung; to hơn khung thì canh mép trái/trên.
    const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max));
    return {
      dx: Math.round(clamp(wantedX + step, left, right - box.width) - box.left),
      dy: Math.round(clamp(wantedY + step, top, bottom - box.height) - box.top),
    };
  }

  async function cloneNodes(
    source: ShapeNode[],
    { dx, dy }: { dx: number; dy: number },
    into?: string
  ) {
    // Can view: chặn mọi ghi dữ liệu ngay tại nguồn, không phụ thuộc nơi gọi.
    if (!ensureCanEdit()) return;
    if (source.length === 0) return;
    let nextZ = Math.max(-1, ...[...board.nodes.value.values()].map((n) => n.zIndex)) + 1;
    // Nhân bản => id và groupId mới; dây nối trỏ sang bản sao tương ứng.
    const refs = new Map<string, string>();
    for (const node of source) {
      refs.set(node.id, makeId());
      const group = groupOf(node);
      if (group && !refs.has(group)) {
        refs.set(group, (isActor(node) ? ACTOR_PREFIX : "") + makeId());
      }
    }
    const existing = new Set([...board.nodes.value.values()].map(refOf));
    const isSystemFrame = (ref: string) =>
      [...board.nodes.value.values()].some((n) => n.kind === "frame" && groupOf(n) === ref);
    const frames = source.filter((node) => node.kind === "frame");
    const isInsideCopiedFrame = (node: ShapeNode) =>
      parentRefOf(node) === undefined &&
      frames.some((frame) => findContainedNodes(frame, [node]).length > 0);
    /** Bản sao nằm trong bản sao của khối cha; cha không được chép theo thì giữ cha cũ nếu còn. */
    function copyMembership(node: ShapeNode): string | null {
      const group = groupOf(node);
      const ref = refs.get(group ?? node.id) ?? makeId();
      const parent = parentRefOf(node);
      // Khối ngoài cùng của phần được dán chuyển sang frame nhận; khối con của bản sao thì giữ nguyên.
      const isMovedIn = into !== undefined && !(isActor(node) && isSystemFrame(into));
      if (isMovedIn && !(parent && refs.has(parent)) && !isInsideCopiedFrame(node)) {
        return group ? withGroup(node, ref, into) : membershipOf(ref, into);
      }
      const isKept = parent !== undefined && (parent === "" || existing.has(parent));
      const nextParent = (parent && refs.get(parent)) ?? (isKept ? parent : undefined);
      if (group) return withGroup(node, ref, nextParent);
      return nextParent === undefined ? null : membershipOf(ref, nextParent);
    }
    // TODO(DRA-4): bản sao mở khóa (đề xuất, cần xác nhận).
    const copies = source.map((node): ShapeNode => ({
      ...node,
      style: { ...node.style },
      id: refs.get(node.id) ?? makeId(),
      x: node.x + dx,
      y: node.y + dy,
      zIndex: nextZ++,
      groupId: copyMembership(node),
      locked: false,
      text: remapConnector(node.text, refs),
    }));
    // Bản sao của frame không được đè lên frame đang có.
    const free = newFramesShift(copies, board.nodes.value.values());
    const nodes = copies.map((copy) => ({ ...copy, x: copy.x + free.dx, y: copy.y + free.dy }));
    await board.dispatch({ type: "CreateShapes", nodes });
    // Khối trong frame đi theo frame, nên chỉ cần chọn phần ngoài cùng.
    const inside = frameOfNodes(nodes);
    selection.select(nodes.filter((node) => !inside.has(node.id)).map((node) => node.id));
  }

  const copy = () => {
    const nodes = selectedNodes();
    if (nodes.length === 0) return;
    clipboard.value = nodes;
    // Xóa ảnh cũ trong clipboard hệ thống, kẻo lần dán sau lấy ảnh thay vì các khối vừa chép.
    void globalThis.navigator?.clipboard?.writeText("").catch(() => {});
    pasteCount = 0;
    lastTarget = null;
    sourceFrame = frameOf(nodes);
  };

  const paste = async () => {
    // Không tăng pasteCount khi không có gì để dán hoặc chỉ được xem, kẻo lần dán thật bị lệch toạ độ.
    if (clipboard.value.length === 0 || !ensureCanEdit()) return;
    pasteCount += 1;
    const frame = targetFrame();
    if (frame) return cloneNodes(clipboard.value, shiftInto(frame), frame.ref);
    const offset = PASTE_OFFSET * pasteCount;
    await cloneNodes(clipboard.value, { dx: offset, dy: offset });
  };

  const duplicate = () => cloneNodes(selectedNodes(), { dx: PASTE_OFFSET, dy: PASTE_OFFSET });

  return { copy, paste, duplicate, hasClipboard };
}
