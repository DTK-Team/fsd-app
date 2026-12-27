<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { Loader2, Trash2, X } from "lucide-vue-next";
import type { WorkspaceBoardItem } from "../../composables/useBoards";
import WorkspaceItemIcon from "./WorkspaceItemIcon.vue";

const props = defineProps<{
  item: WorkspaceBoardItem | null;
  deleting: boolean;
}>();

const emit = defineEmits<{
  (e: "cancel"): void;
  (e: "confirm"): void;
}>();

const cancelBtnRef = ref<HTMLButtonElement | null>(null);

const displayName = computed(() => props.item?.name.trim() || "Untitled.fsd");
const isTeamSpace = computed(() => props.item?.space === "team");
const sheetCount = computed(() => Math.max(1, props.item?.tabs.length ?? 1));
const metaLine = computed(() => {
  if (!props.item) return "";
  const parts = [`${sheetCount.value} sheet`, isTeamSpace.value ? "Team Space" : "Local"];
  if (isTeamSpace.value && props.item.peersOnline > 0) {
    parts.push(`${props.item.peersOnline} đang online`);
  }
  return parts.join(" · ");
});

function handleCancel(): void {
  if (props.deleting) return;
  emit("cancel");
}

watch(
  () => props.item,
  (next) => {
    if (!next) return;
    void nextTick(() => {
      cancelBtnRef.value?.focus();
    });
  }
);
</script>

<template>
  <Teleport to="body">
    <Transition name="delete-dialog">
      <div
        v-if="item"
        class="fixed inset-0 z-[60] flex items-center justify-center bg-zinc-950/35 p-4 backdrop-blur-[2px] dark:bg-black/55"
        @click.self="handleCancel"
      >
        <div
          class="delete-dialog-card w-full max-w-[400px] overflow-hidden rounded-[14px] border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_24px_56px_-12px_rgba(9,9,11,0.24),0_2px_8px_-2px_rgba(9,9,11,0.08)] dark:shadow-[0_28px_64px_-12px_rgba(0,0,0,0.65),0_0_0_1px_rgba(255,255,255,0.04)]"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="delete-board-title"
          aria-describedby="delete-board-desc"
        >
          <div class="p-5">
            <div class="flex items-start gap-3">
              <div
                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] border border-[var(--danger)]/20 bg-[var(--danger-soft)] text-[var(--danger-text)]"
                aria-hidden="true"
              >
                <Trash2 class="h-[17px] w-[17px]" stroke-width="1.85" />
              </div>

              <div class="min-w-0 flex-1 pt-0.5">
                <h2
                  id="delete-board-title"
                  class="text-[15px] font-semibold leading-5 tracking-[-0.015em] text-[var(--text-primary)]"
                >
                  Xóa tệp vĩnh viễn?
                </h2>
                <p
                  id="delete-board-desc"
                  class="mt-1 text-[13px] leading-[1.48] text-[var(--text-secondary)]"
                >
                  {{
                    isTeamSpace
                      ? "Tệp sẽ bị xóa khỏi máy và ngắt kết nối khỏi phòng P2P. Không thể hoàn tác."
                      : "Toàn bộ nội dung và sheet trong tệp này sẽ bị xóa khỏi máy. Không thể hoàn tác."
                  }}
                </p>
              </div>

              <button
                type="button"
                aria-label="Đóng"
                :disabled="deleting"
                class="-mr-1 -mt-1 inline-flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-40"
                @click="handleCancel"
              >
                <X class="h-4 w-4" />
              </button>
            </div>

            <div
              class="mt-4 flex items-center gap-3 rounded-[10px] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2.5"
            >
              <div
                class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-secondary)]"
                aria-hidden="true"
              >
                <WorkspaceItemIcon kind="board" />
              </div>
              <div class="min-w-0 flex-1">
                <p
                  class="truncate text-[13px] font-medium leading-[1.35] text-[var(--text-primary)]"
                  :title="displayName"
                >
                  {{ displayName }}
                </p>
                <p
                  class="mt-0.5 truncate text-[11.5px] leading-[1.3] tabular-nums text-[var(--text-secondary)]"
                >
                  {{ metaLine }}
                </p>
              </div>
            </div>
          </div>

          <div
            class="flex items-center justify-end gap-2 border-t border-[var(--border-default)] bg-[var(--bg-surface)]/60 px-5 py-3"
          >
            <button
              ref="cancelBtnRef"
              type="button"
              :disabled="deleting"
              class="inline-flex h-8 cursor-pointer items-center justify-center rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] px-3.5 text-[12.5px] font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
              @click="handleCancel"
            >
              Hủy
            </button>
            <button
              type="button"
              :disabled="deleting"
              class="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg bg-[var(--danger-solid)] px-3.5 text-[12.5px] font-semibold text-white shadow-[0_1px_2px_rgba(220,38,38,0.28)] transition hover:brightness-[0.94] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-elevated)] disabled:cursor-not-allowed disabled:opacity-60"
              @click="emit('confirm')"
            >
              <Loader2
                v-if="deleting"
                class="h-3.5 w-3.5 animate-spin motion-reduce:animate-none"
                aria-hidden="true"
              />
              <span>{{ deleting ? "Đang xóa…" : "Xóa tệp" }}</span>
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.delete-dialog-enter-active,
.delete-dialog-leave-active {
  transition: opacity 150ms ease;
}

.delete-dialog-enter-active .delete-dialog-card,
.delete-dialog-leave-active .delete-dialog-card {
  transition:
    transform 150ms cubic-bezier(0.22, 1, 0.36, 1),
    opacity 150ms ease;
}

.delete-dialog-enter-from,
.delete-dialog-leave-to {
  opacity: 0;
}

.delete-dialog-enter-from .delete-dialog-card,
.delete-dialog-leave-to .delete-dialog-card {
  opacity: 0;
  transform: translateY(4px) scale(0.97);
}

@media (prefers-reduced-motion: reduce) {
  .delete-dialog-enter-active,
  .delete-dialog-leave-active,
  .delete-dialog-enter-active .delete-dialog-card,
  .delete-dialog-leave-active .delete-dialog-card {
    transition: none;
  }
}
</style>
