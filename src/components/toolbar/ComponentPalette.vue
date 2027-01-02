<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import {
  Blocks,
  ChartColumn,
  ChevronDown,
  CircleDashed,
  Hash,
  Image,
  LayoutGrid,
  LayoutTemplate,
  ListTree,
  PanelTop,
  PersonStanding,
  Search,
  Shapes,
  Spline,
  Star,
  StickyNote,
  Table2,
  TextCursorInput,
  Type,
  Workflow,
  ArrowRight,
  AppWindow,
  Database,
  UserRound,
} from "lucide-vue-next";
import { startBlockDrag } from "../../composables/useBlockDrag";
import { notify } from "../../lib/notify";
import {
  BLOCK_LIBRARIES,
  filterCategories,
  findBlocks,
  type CategoryId,
  type LibraryId,
} from "../../lib/canvas/library";
import BlockThumbnail from "./BlockThumbnail.vue";
import { useLocale } from "../../composables/useLocale";
import { translateBlockLabel, translateCategoryLabel } from "../../lib/i18n/blockLabels";

const { locale, t } = useLocale();

const LIBRARY_ICONS: Record<LibraryId, typeof AppWindow> = {
  wireframe: AppWindow,
  usecase: UserRound,
  cdm: Database,
};

const props = defineProps<{ canEdit: boolean; hint?: string }>();
const emit = defineEmits<{ (e: "add-block", blockId: string): void }>();

const CATEGORY_ICONS: Record<CategoryId, Component> = {
  common: LayoutGrid,
  layout: LayoutTemplate,
  shapes: Shapes,
  text: Type,
  controls: TextCursorInput,
  navigation: PanelTop,
  content: Image,
  data: ChartColumn,
  blocks: Blocks,
  icons: Star,
  actors: PersonStanding,
  "use-cases": CircleDashed,
  entities: Table2,
  attributes: ListTree,
  relations: Spline,
  cardinality: Hash,
  dependencies: ArrowRight,
  notes: StickyNote,
  samples: Workflow,
};

const libraryId = ref<LibraryId>("wireframe");
const categoryId = ref<CategoryId>("common");
const pickerOpen = ref(false);
const blockQuery = ref("");
const categoryQuery = ref("");
const searchAll = ref(true);

const library = computed(
  () => BLOCK_LIBRARIES.find((item) => item.id === libraryId.value) ?? BLOCK_LIBRARIES[0]
);
const libraryIndex = computed(() => BLOCK_LIBRARIES.indexOf(library.value));
const category = computed(() =>
  library.value.categories.find((item) => item.id === categoryId.value)
);
const visibleCategories = computed(() =>
  filterCategories(library.value.categories, categoryQuery.value)
);
const visibleBlocks = computed(() =>
  findBlocks(library.value.categories, categoryId.value, blockQuery.value, searchAll.value)
);

function selectLibrary(id: LibraryId) {
  if (id === libraryId.value) return;
  libraryId.value = id;
  categoryId.value = "common"; // thư viện nào cũng có danh mục Phổ biến
  pickerOpen.value = false;
  blockQuery.value = "";
  categoryQuery.value = "";
}

function togglePicker() {
  pickerOpen.value = !pickerOpen.value;
  categoryQuery.value = "";
}

function selectCategory(id: CategoryId) {
  categoryId.value = id;
  blockQuery.value = "";
  togglePicker();
}

function handleClick(blockId: string) {
  if (!props.canEdit) {
    notify.readOnly();
    return;
  }
  emit("add-block", blockId);
}

function handleDragStart(e: DragEvent, blockId: string) {
  if (!props.canEdit) {
    e.preventDefault();
    notify.readOnly();
    return;
  }
  startBlockDrag(e, blockId);
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <div class="shrink-0 border-b border-[var(--border-default)] px-3 py-2">
      <div
        class="@container relative grid grid-cols-3 gap-0.5 rounded-lg bg-[var(--bg-surface)] p-0.5 text-[11px] font-medium"
        role="tablist"
        aria-label="Thư viện khối"
      >
        <!-- Nền của tab đang chọn: một khối duy nhất trượt ngang giữa 3 cột (p-0.5, gap-0.5 = 2px). -->
        <span
          class="pointer-events-none absolute inset-y-0.5 left-0.5 w-[calc((100%-8px)/3)] rounded-md bg-[var(--bg-app)] shadow-2xs ring-1 ring-black/5 transition-transform duration-350 ease-in-out motion-reduce:transition-none"
          :style="{ transform: `translateX(calc(${libraryIndex} * (100% + 2px)))` }"
          aria-hidden="true"
        />
        <button
          v-for="item in BLOCK_LIBRARIES"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="libraryId === item.id"
          :title="item.label"
          class="relative inline-flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-md transition-colors duration-350"
          :class="
            libraryId === item.id
              ? 'font-semibold text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="selectLibrary(item.id)"
        >
          <!-- Thanh hẹp chỉ còn icon, đủ rộng thì icon kèm chữ. -->
          <component
            :is="LIBRARY_ICONS[item.id]"
            class="hidden h-3.5 w-3.5 shrink-0 @max-[228px]:block @min-[270px]:block"
            aria-hidden="true"
          />
          <span class="truncate @max-[228px]:sr-only">{{ item.label }}</span>
        </button>
      </div>
    </div>

    <template v-if="category">
      <div class="shrink-0 space-y-2 px-3 pt-3 pb-2">
        <button
          type="button"
          :aria-expanded="pickerOpen"
          class="flex w-full cursor-pointer items-center gap-2.5 rounded-lg border bg-[var(--bg-app)] px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)]"
          :class="pickerOpen ? 'border-[var(--accent-primary)]' : 'border-[var(--border-default)]'"
          @click="togglePicker"
        >
          <span
            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-[var(--accent-soft)] text-[var(--accent-primary)]"
          >
            <component :is="CATEGORY_ICONS[category.id]" class="h-4 w-4" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-xs font-semibold">
              {{ translateCategoryLabel(category.id, category.label, locale) }}
            </span>
            <span class="block truncate text-[11px] text-[var(--accent-primary)]">
              {{ t("palette.changeCategory") }}
            </span>
          </span>
          <ChevronDown
            class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)] transition-transform"
            :class="{ 'rotate-180': pickerOpen }"
          />
        </button>

        <div class="flex items-center gap-2">
          <label
            class="flex h-8 min-w-0 flex-1 items-center gap-1.5 rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 focus-within:border-[var(--accent-primary)]"
          >
            <Search class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" aria-hidden="true" />
            <input
              v-if="pickerOpen"
              key="category"
              v-model="categoryQuery"
              type="text"
              :placeholder="t('palette.searchCategory')"
              :aria-label="t('palette.searchCategory')"
              class="w-full min-w-0 bg-transparent text-xs outline-none placeholder:text-[var(--text-secondary)]"
            />
            <input
              v-else
              key="block"
              v-model="blockQuery"
              type="text"
              :placeholder="t('palette.searchBlock')"
              :aria-label="t('palette.searchBlock')"
              class="w-full min-w-0 bg-transparent text-xs outline-none placeholder:text-[var(--text-secondary)]"
            />
          </label>
          <label
            v-if="!pickerOpen"
            :title="t('palette.searchAllTitle')"
            class="flex shrink-0 cursor-pointer items-center gap-1.5 text-xs text-[var(--text-secondary)]"
          >
            <input
              v-model="searchAll"
              type="checkbox"
              class="h-3.5 w-3.5 cursor-pointer accent-[var(--accent-primary)]"
            />
            {{ t("palette.all") }}
          </label>
        </div>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto px-3 pt-1 pb-3">
        <div v-if="pickerOpen" class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-2">
          <button
            v-for="item in visibleCategories"
            :key="item.id"
            type="button"
            :aria-pressed="item.id === category.id"
            class="flex cursor-pointer flex-col items-center gap-2 rounded-lg border px-2 py-3.5 transition hover:border-[var(--accent-primary)] hover:bg-[var(--accent-soft)]"
            :class="
              item.id === category.id
                ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)]'
                : 'border-transparent bg-[var(--bg-surface)]'
            "
            @click="selectCategory(item.id)"
          >
            <component
              :is="CATEGORY_ICONS[item.id]"
              class="h-6 w-6 text-[var(--accent-primary)]"
              :stroke-width="1.75"
            />
            <span class="text-xs font-medium">
              {{ translateCategoryLabel(item.id, item.label, locale) }}
            </span>
          </button>
        </div>

        <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-2">
          <button
            v-for="block in visibleBlocks"
            :key="block.id"
            type="button"
            :draggable="canEdit"
            :title="translateBlockLabel(block.id, block.label, locale)"
            class="flex min-w-0 flex-col items-center gap-2 rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] px-0.5 pt-3 pb-2 transition"
            :class="
              canEdit
                ? 'cursor-grab hover:border-[var(--accent-primary)] hover:bg-[var(--accent-soft)] active:cursor-grabbing'
                : 'cursor-not-allowed opacity-60'
            "
            @click="handleClick(block.id)"
            @dragstart="handleDragStart($event, block.id)"
          >
            <BlockThumbnail :block="block" />
            <span class="w-full truncate text-center text-xs font-medium">
              {{ translateBlockLabel(block.id, block.label, locale) }}
            </span>
          </button>
        </div>

        <p
          v-if="pickerOpen ? visibleCategories.length === 0 : visibleBlocks.length === 0"
          class="py-6 text-center text-xs text-[var(--text-secondary)]"
        >
          {{ pickerOpen ? t("palette.noCategory") : t("palette.noBlock") }}
        </p>
      </div>

      <p
        v-if="hint"
        class="shrink-0 border-t border-[var(--border-default)] px-3 py-2 text-[11px] text-[var(--text-secondary)]"
      >
        {{ hint ?? t("palette.hint") }}
      </p>
    </template>
  </div>
</template>
