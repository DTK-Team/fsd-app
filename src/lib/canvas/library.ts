import { LAYOUT_BLOCKS, SHAPE_BLOCKS, TEXT_BLOCKS } from "./blocks/basic";
import { CONTENT_BLOCKS } from "./blocks/content";
import { CONTROL_BLOCKS } from "./blocks/controls";
import { COMPOSITE_BLOCKS, DATA_BLOCKS } from "./blocks/data";
import { ICON_NAMES, ICONS } from "./blocks/icons";
import { NAVIGATION_BLOCKS } from "./blocks/navigation";
import { icon, preset, type BlockPreset } from "./blocks/parts";

export type LibraryId = "wireframe" | "usecase" | "cdm";
export type CategoryId =
  | "common"
  | "layout"
  | "shapes"
  | "text"
  | "controls"
  | "navigation"
  | "content"
  | "data"
  | "blocks"
  | "icons";

export interface LibraryCategory {
  id: CategoryId;
  label: string;
  blocks: readonly BlockPreset[];
}

export interface BlockLibrary {
  id: LibraryId;
  label: string;
  categories: readonly LibraryCategory[];
}

const ICON_SIZE = 32;
const ICON_BLOCKS = ICON_NAMES.map((name) =>
  preset(`icon-${name}`, ICONS[name].label, `icon ${name}`, [icon(0, 0, name, ICON_SIZE)])
);

const COMMON_IDS = [
  ...["frame", "rect", "card", "divider", "line", "circle", "heading", "text", "button"],
  ...["icon-button", "input", "text-input", "text-area", "dropdown", "checkbox", "radio"],
  ...["toggle", "search-box", "navbar", "sidebar", "tabs", "image", "avatar", "icon", "list"],
  ...["modal", "table", "stat", "bar-chart"],
];

const byId = (blocks: readonly BlockPreset[], ids: readonly string[]) =>
  ids.flatMap((id) => blocks.find((block) => block.id === id) ?? []);

const ALL_BLOCKS: readonly BlockPreset[] = [
  ...LAYOUT_BLOCKS,
  ...SHAPE_BLOCKS,
  ...TEXT_BLOCKS,
  ...CONTROL_BLOCKS,
  ...NAVIGATION_BLOCKS,
  ...CONTENT_BLOCKS,
  ...DATA_BLOCKS,
  ...COMPOSITE_BLOCKS,
  ...ICON_BLOCKS,
];

const WIREFRAME_CATEGORIES: readonly LibraryCategory[] = [
  { id: "common", label: "Phổ biến", blocks: byId(ALL_BLOCKS, COMMON_IDS) },
  { id: "layout", label: "Bố cục", blocks: LAYOUT_BLOCKS },
  {
    id: "shapes",
    label: "Hình khối",
    blocks: [...byId(LAYOUT_BLOCKS, ["rect", "line"]), ...SHAPE_BLOCKS],
  },
  { id: "text", label: "Văn bản", blocks: TEXT_BLOCKS },
  { id: "controls", label: "Điều khiển", blocks: CONTROL_BLOCKS },
  { id: "navigation", label: "Điều hướng", blocks: NAVIGATION_BLOCKS },
  { id: "content", label: "Nội dung", blocks: CONTENT_BLOCKS },
  { id: "data", label: "Dữ liệu", blocks: DATA_BLOCKS },
  { id: "blocks", label: "Khối dựng sẵn", blocks: COMPOSITE_BLOCKS },
  { id: "icons", label: "Icon", blocks: ICON_BLOCKS },
];

/** Usecase và CDM chưa có danh mục: contract v1 chưa có loại khối phù hợp. */
export const BLOCK_LIBRARIES: readonly BlockLibrary[] = [
  { id: "wireframe", label: "Wireframe", categories: WIREFRAME_CATEGORIES },
  { id: "usecase", label: "Usecase", categories: [] },
  { id: "cdm", label: "CDM", categories: [] },
];

const BLOCK_BY_ID = new Map(ALL_BLOCKS.map((block) => [block.id, block]));
export const getBlock = (id: string) => BLOCK_BY_ID.get(id);

/** Bỏ dấu và chữ hoa để gõ "nut bam" vẫn tìm thấy "Nút bấm". */
function normalizeSearch(value: string): string {
  return value.normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/gi, "d").toLowerCase().trim();
}

export function filterCategories(
  categories: readonly LibraryCategory[],
  query: string
): LibraryCategory[] {
  const needle = normalizeSearch(query);
  return categories.filter((category) => normalizeSearch(category.label).includes(needle));
}

/** Khối của danh mục đang chọn; khi có từ khóa và `searchAll` thì tìm trong mọi danh mục. */
export function findBlocks(
  categories: readonly LibraryCategory[],
  categoryId: CategoryId,
  query: string,
  searchAll: boolean
): BlockPreset[] {
  const needle = normalizeSearch(query);
  const scope =
    needle && searchAll ? categories : categories.filter((category) => category.id === categoryId);
  return [...new Set(scope.flatMap((category) => category.blocks))].filter((block) =>
    normalizeSearch(`${block.label} ${block.keywords}`).includes(needle)
  );
}
