import type { ShapeNode } from "@fsd/contract";

export type ZOrderOp = "forward" | "backward" | "front" | "back";

export interface ZChange {
  id: string;
  zIndex: number;
}

/**
 * Hàm thuần: trả các thay đổi zIndex TỐI THIỂU để zIndex liên tục 0..n-1, giữ thứ tự tương đối giữa
 * các khối được chọn; khối đã ở biên thì không đổi.
 *
 * Ví dụ (id theo zIndex tăng dần: A B C D):
 *  - ids [B],   forward  → [{B:2},{C:1}]
 *  - ids [D],   forward  → []          (đã trên cùng)
 *  - ids [C],   back     → [{C:0},{A:1},{B:2}]
 *  - ids [A,B], front    → [{C:0},{D:1},{A:2},{B:3}]
 *  - ids [B,C], backward → [{B:0},{A:1}]  (B,C lùi một bậc, giữ thứ tự B < C)
 */
export function computeReorder(
  nodes: readonly ShapeNode[],
  ids: readonly string[],
  op: ZOrderOp,
  /** Các khối chứa khối `id`, trong ra ngoài: không bao giờ bị đẩy xuống dưới nó. */
  holdersOf: (id: string) => readonly string[] = () => []
): ZChange[] {
  const ordered = [...nodes].sort((a, b) => a.zIndex - b.zIndex).map((n) => n.id);
  const selected = new Set(ids);
  const next = [...ordered];
  const isSel = (i: number) => selected.has(next[i]);
  const swap = (a: number, b: number) => {
    [next[a], next[b]] = [next[b], next[a]];
  };

  if (op === "front") {
    next.splice(
      0,
      next.length,
      ...ordered.filter((id) => !selected.has(id)),
      ...ordered.filter((id) => selected.has(id))
    );
  } else if (op === "back") {
    next.splice(
      0,
      next.length,
      ...ordered.filter((id) => selected.has(id)),
      ...ordered.filter((id) => !selected.has(id))
    );
  } else if (op === "forward") {
    for (let i = next.length - 2; i >= 0; i--) if (isSel(i) && !isSel(i + 1)) swap(i, i + 1);
  } else {
    for (let i = 1; i < next.length; i++) if (isSel(i) && !isSel(i - 1)) swap(i, i - 1);
  }

  if (op === "back" || op === "backward") {
    // Làm từ trên xuống: nhiều khối cùng dừng trên một frame thì vẫn giữ thứ tự với nhau.
    for (const id of ordered.filter((item) => selected.has(item)).reverse()) {
      const holders = holdersOf(id).filter((holder) => !selected.has(holder));
      const floor = Math.max(-1, ...holders.map((holder) => next.indexOf(holder)));
      const at = next.indexOf(id);
      if (at < floor) {
        next.splice(at, 1);
        next.splice(floor, 0, id);
      }
    }
  }

  const zOf = new Map(nodes.map((n) => [n.id, n.zIndex]));
  const changes: ZChange[] = [];
  next.forEach((id, index) => {
    if (zOf.get(id) !== index) changes.push({ id, zIndex: index });
  });
  return changes;
}
