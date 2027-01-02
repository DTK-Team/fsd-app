import { LAYOUT_BLOCKS, SHAPE_BLOCKS, TEXT_BLOCKS } from "./blocks/basic";
import {
  ATTRIBUTE_BLOCKS,
  CARDINALITY_BLOCKS,
  CDM_RELATION_BLOCKS,
  CDM_SAMPLE_BLOCKS,
  FD_BLOCKS,
  ENTITY_BLOCKS,
} from "./blocks/cdm";
import { CONTENT_BLOCKS } from "./blocks/content";
import { CONTROL_BLOCKS } from "./blocks/controls";
import { COMPOSITE_BLOCKS, DATA_BLOCKS } from "./blocks/data";
import { ICON_NAMES, ICONS } from "./blocks/icons";
import { NAVIGATION_BLOCKS } from "./blocks/navigation";
import { link, icon, preset, type BlockPreset } from "./blocks/parts";
import {
  ACTOR_BLOCKS,
  NOTE_BLOCK,
  NOTE_LINK_BLOCK,
  USE_CASE_BLOCKS,
  USE_CASE_RELATION_BLOCKS,
  USE_CASE_SAMPLE_BLOCKS,
} from "./blocks/usecase";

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
  | "icons"
  | "actors"
  | "use-cases"
  | "entities"
  | "attributes"
  | "relations"
  | "cardinality"
  | "dependencies"
  | "notes"
  | "samples";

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

/** Dây cong và dây gấp vuông góc, thư viện nào cũng có. */
const ROUTED_LINK_BLOCKS = [
  preset("link-curve", "Đường cong", "Curve bezier liên kết đường nối", [link({ route: "curve" })]),
  preset("link-curve-arrow", "Đường cong mũi tên", "Curved arrow liên kết", [
    link({ route: "curve", to: { cap: "arrow" } }),
  ]),
  preset("link-elbow", "Đường vuông góc", "Elbow orthogonal đường gấp liên kết", [
    link({ route: "elbow" }),
  ]),
  preset("link-elbow-arrow", "Vuông góc mũi tên", "Elbow arrow đường gấp liên kết", [
    link({ route: "elbow", to: { cap: "arrow" } }),
  ]),
  preset("link-rounded", "Vuông góc bo tròn", "Rounded elbow liên kết", [
    link({ route: "rounded", to: { cap: "arrow" } }),
  ]),
  preset("link-arc", "Đường cung", "Arc liên kết", [link({ route: "arc", to: { cap: "arrow" } })]),
  preset("link-loop", "Vòng tự nối", "Self loop đệ quy recursive liên kết", [
    link({ route: "loop", to: { cap: "arrow" } }),
  ]),
  preset("link-poly", "Gấp nhiều đoạn", "Polyline điểm gấp waypoint liên kết", [
    link({
      route: "poly",
      via: [
        [0.25, -0.3],
        [0.7, 0.25],
      ],
    }),
  ]),
  preset("link-isometric", "Đường isometric", "Isometric 30 độ liên kết", [
    link({ route: "isometric" }),
  ]),
  preset("link-er", "Đường ERD", "Entity relation liên kết", [link({ route: "er" })]),
];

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
  ...ROUTED_LINK_BLOCKS,
];

const WIREFRAME_CATEGORIES: readonly LibraryCategory[] = [
  { id: "common", label: "Phổ biến", blocks: byId(ALL_BLOCKS, COMMON_IDS) },
  { id: "layout", label: "Bố cục", blocks: LAYOUT_BLOCKS },
  {
    id: "shapes",
    label: "Hình khối",
    blocks: [...byId(LAYOUT_BLOCKS, ["rect", "line"]), ...ROUTED_LINK_BLOCKS, ...SHAPE_BLOCKS],
  },
  { id: "text", label: "Văn bản", blocks: TEXT_BLOCKS },
  { id: "controls", label: "Điều khiển", blocks: CONTROL_BLOCKS },
  { id: "navigation", label: "Điều hướng", blocks: NAVIGATION_BLOCKS },
  { id: "content", label: "Nội dung", blocks: CONTENT_BLOCKS },
  { id: "data", label: "Dữ liệu", blocks: DATA_BLOCKS },
  { id: "blocks", label: "Khối dựng sẵn", blocks: COMPOSITE_BLOCKS },
  { id: "icons", label: "Icon", blocks: ICON_BLOCKS },
];

const NOTE_BLOCKS = [NOTE_BLOCK, NOTE_LINK_BLOCK, ...byId(TEXT_BLOCKS, ["text", "label"])];

const USE_CASE_COMMON_IDS = [
  ...["uc-actor", "uc-use-case", "uc-boundary", "uc-association"],
  ...["uc-include", "uc-extend", "uc-generalization", "uml-note"],
];
const USE_CASE_ALL = [
  ...ACTOR_BLOCKS,
  ...USE_CASE_BLOCKS,
  ...USE_CASE_RELATION_BLOCKS,
  ...USE_CASE_SAMPLE_BLOCKS,
  ...NOTE_BLOCKS,
  ...ROUTED_LINK_BLOCKS,
];

const USE_CASE_CATEGORIES: readonly LibraryCategory[] = [
  { id: "common", label: "Phổ biến", blocks: byId(USE_CASE_ALL, USE_CASE_COMMON_IDS) },
  { id: "actors", label: "Tác nhân", blocks: ACTOR_BLOCKS },
  { id: "use-cases", label: "Use case", blocks: USE_CASE_BLOCKS },
  {
    id: "relations",
    label: "Quan hệ",
    blocks: [...USE_CASE_RELATION_BLOCKS, ...ROUTED_LINK_BLOCKS],
  },
  { id: "notes", label: "Ghi chú", blocks: NOTE_BLOCKS },
  { id: "samples", label: "Mẫu có sẵn", blocks: USE_CASE_SAMPLE_BLOCKS },
];

const CDM_COMMON_IDS = [
  ...["cdm-entity", "cdm-entity-simple", "cdm-one-one", "cdm-one-many", "cdm-many-many"],
  ...[
    "cdm-fd",
    "cdm-association",
    "cdm-inheritance",
    "cdm-identifier-row",
    "cdm-attribute-row",
    "uml-note",
  ],
];
const CDM_ALL = [
  ...ENTITY_BLOCKS,
  ...ATTRIBUTE_BLOCKS,
  ...CDM_RELATION_BLOCKS,
  ...FD_BLOCKS,
  ...CARDINALITY_BLOCKS,
  ...CDM_SAMPLE_BLOCKS,
  ...NOTE_BLOCKS,
  ...ROUTED_LINK_BLOCKS,
];

const CDM_CATEGORIES: readonly LibraryCategory[] = [
  { id: "common", label: "Phổ biến", blocks: byId(CDM_ALL, CDM_COMMON_IDS) },
  { id: "entities", label: "Thực thể", blocks: ENTITY_BLOCKS },
  { id: "attributes", label: "Thuộc tính", blocks: ATTRIBUTE_BLOCKS },
  { id: "relations", label: "Quan hệ", blocks: [...CDM_RELATION_BLOCKS, ...ROUTED_LINK_BLOCKS] },
  { id: "dependencies", label: "Phụ thuộc hàm", blocks: FD_BLOCKS },
  { id: "cardinality", label: "Bản số", blocks: CARDINALITY_BLOCKS },
  { id: "notes", label: "Ghi chú", blocks: NOTE_BLOCKS },
  { id: "samples", label: "Mẫu có sẵn", blocks: CDM_SAMPLE_BLOCKS },
];

export const BLOCK_LIBRARIES: readonly BlockLibrary[] = [
  { id: "wireframe", label: "Wireframe", categories: WIREFRAME_CATEGORIES },
  { id: "usecase", label: "Usecase", categories: USE_CASE_CATEGORIES },
  { id: "cdm", label: "Database", categories: CDM_CATEGORIES },
];

const BLOCK_BY_ID = new Map(
  [...ALL_BLOCKS, ...USE_CASE_ALL, ...CDM_ALL].map((block) => [block.id, block])
);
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
