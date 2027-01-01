import type { BoardCommand, ShapeNode } from "@fsd/contract";

/*
 * Quy ước tạm (Open-Questions #75, #76): contract chỉ có `groupId` phẳng, không có `parentId` hay khóa
 * riêng cho từng phần của component. Cả hai được ghi thêm vào sau `groupId`:
 *   "<nhóm, hoặc id của chính khối nếu không thuộc nhóm nào>[@free|@loose][@in:<khối cha>]"
 *  - "@free", "@loose": phần của component đã được người dùng mở khóa để chỉnh riêng; không có thì
 *    phần đó khóa liền với component. "@loose" là phần vốn nằm ngoài nền nên không bị cắt theo nền.
 *  - "@in:": khối cha, là groupId của component hoặc id của khối đơn; để trống nghĩa là đã được đưa
 *    hẳn ra ngoài. Không có thì khối thuộc Frame theo vị trí như trước.
 */
const FORMAT = /^(.*?)(?:@(free|loose))?(?:@in:(.*))?$/s;

/** Tiền tố groupId của tác nhân (actor), để khung hệ thống không tự nhận vào. */
export const ACTOR_PREFIX = "actor-";

export type Freedom = "free" | "loose";

function parse({ groupId }: ShapeNode) {
  const [, base = "", freedom, parent] = FORMAT.exec(groupId ?? "") ?? [];
  return { base, freedom: freedom as Freedom | undefined, parent: parent as string | undefined };
}

function compose(base: string, freedom?: Freedom, parent?: string): string {
  return base + (freedom ? `@${freedom}` : "") + (parent === undefined ? "" : `@in:${parent}`);
}

/** Nhóm (component ghép) mà khối là một phần của nó; null nếu là khối đơn. */
export function groupOf(node: ShapeNode): string | null {
  const { base } = parse(node);
  return base && base !== node.id ? base : null;
}

/** Tên để nhận ra cả component: groupId của nhóm, hoặc id của khối đơn. */
export const refOf = (node: ShapeNode) => groupOf(node) ?? node.id;

export const isActor = (node: ShapeNode) => groupOf(node)?.startsWith(ACTOR_PREFIX) ?? false;

/** Khối cha đã ghi; "" là ở ngoài cùng, undefined là chưa ghi. */
export const parentRefOf = (node: ShapeNode): string | undefined => parse(node).parent;

/** Phần của component đã được mở khóa để chỉnh riêng. */
export const freedomOf = (node: ShapeNode): Freedom | undefined =>
  groupOf(node) ? parse(node).freedom : undefined;

/** Giá trị `groupId` của khối `ref` khi nằm trong `parentRef`. */
export const membershipOf = (ref: string, parentRef: string) => compose(ref, undefined, parentRef);

/** `groupId` mới khi đổi khối cha, giữ nguyên nhóm và khóa. */
export const withParent = (node: ShapeNode, parentRef: string) =>
  compose(refOf(node), freedomOf(node), parentRef);

/** `groupId` mới khi khóa (undefined) hay mở khóa một phần của component. */
export const withFreedom = (node: ShapeNode, freedom: Freedom | undefined) =>
  compose(refOf(node), freedom, parentRefOf(node));

/** `groupId` mới khi chép component sang nhóm `group`. */
export const withGroup = (node: ShapeNode, group: string, parentRef: string | undefined) =>
  compose(group, freedomOf(node), parentRef);

/** Nền của component: phần lớn nhất, bằng nhau thì lấy lớp dưới. Các phần khác nằm trên nền này. */
export function bodyOf(parts: readonly ShapeNode[]): ShapeNode {
  const area = (node: ShapeNode) => node.width * node.height;
  return parts.reduce((best, node) => {
    const difference = area(node) - area(best);
    return difference > 0 || (difference === 0 && node.zIndex < best.zIndex) ? node : best;
  });
}

export interface MembershipChange {
  id: string;
  groupId: string;
}

/** Gộp các khối có cùng `groupId` mới vào một lệnh. */
export function groupCommands(changes: readonly MembershipChange[]): BoardCommand[] {
  const byGroup = new Map<string, string[]>();
  for (const { id, groupId } of changes) {
    byGroup.set(groupId, [...(byGroup.get(groupId) ?? []), id]);
  }
  return [...byGroup].map(([groupId, ids]) => ({ type: "Group", ids, groupId }));
}
