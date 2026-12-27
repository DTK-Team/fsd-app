<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Check, Loader2, X } from "lucide-vue-next";
import type { BoardAccessRole } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import PeerRoleMenu from "./PeerRoleMenu.vue";
import { notify } from "../../lib/notify";

const PEER_COLORS = ["#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777", "#0e7490"] as const;

const props = defineProps<{
  open: boolean;
  spaceName: string;
  isShared: boolean;
  joinCode: string;
  localRole: BoardAccessRole;
  localIsOwner?: boolean;
  peers: readonly RoomPeerPresence[];
  loading?: boolean;
  creating?: boolean;
  closing?: boolean;
  updatingPeerId?: string | null;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "create-room"): void;
  (e: "move-to-solo"): void;
  (e: "role-change", peerId: string, role: BoardAccessRole): void;
  (e: "kick-peer", peerId: string): void;
  (e: "close-room"): void;
}>();

const copied = ref(false);
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const canManageRoles = computed(() => Boolean(props.localIsOwner));

const sortedPeers = computed(() =>
  props.peers
    .filter((peer) => peer.role !== "kicked")
    .sort((a, b) => {
      if (a.peerId === "local") return -1;
      if (b.peerId === "local") return 1;
      if (a.online !== b.online) return a.online ? -1 : 1;
      return a.displayName.localeCompare(b.displayName);
    })
);

function peerColor(peerId: string): string {
  if (peerId === "local") return "#18181b";
  let hash = 0;
  for (let i = 0; i < peerId.length; i += 1) {
    hash = (hash * 31 + peerId.charCodeAt(i)) >>> 0;
  }
  return PEER_COLORS[hash % PEER_COLORS.length];
}

function peerInitials(name: string, peerId: string): string {
  const source = (name.trim() || peerId.trim() || "?").replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = source.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return source.slice(0, 2).toUpperCase() || "?";
}

async function handleCopyLink(): Promise<void> {
  const code = props.joinCode.trim();
  if (!code) return;
  try {
    if (!navigator.clipboard?.writeText) {
      notify.error("Không thể sao chép tự động", {
        description: "Trình duyệt không hỗ trợ — hãy chọn và sao chép thủ công.",
        id: "copy-invite",
      });
      return;
    }
    await navigator.clipboard.writeText(code);
    copied.value = true;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied.value = false;
    }, 1800);
    notify.success("Đã sao chép liên kết phòng", { id: "copy-invite" });
  } catch (err: unknown) {
    console.error("Không thể sao chép link phòng:", err);
    notify.error("Không thể sao chép liên kết", {
      description: "Hãy chọn và sao chép liên kết thủ công.",
      id: "copy-invite",
    });
  }
}

function handleGlobalKeydown(e: KeyboardEvent): void {
  if (!props.open || e.key !== "Escape") return;
  if (e.defaultPrevented) return;
  e.preventDefault();
  emit("close");
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) copied.value = false;
  }
);

onMounted(() => window.addEventListener("keydown", handleGlobalKeydown));
onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalKeydown);
  if (copyTimer) clearTimeout(copyTimer);
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-4"
      @click.self="emit('close')"
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="modal-access-title"
        class="w-full max-w-[460px] rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-6 text-[var(--text-primary)] shadow-[0_20px_48px_-12px_rgba(9,9,11,0.2)]"
      >
        <!-- Header -->
        <div class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 flex-wrap items-center gap-2.5">
            <h2 id="modal-access-title" class="text-[18px] leading-6 font-bold tracking-[-0.015em]">
              Quản lý quyền truy cập
            </h2>
            <span
              v-if="isShared"
              class="inline-flex items-center gap-1.5 rounded-full border border-[var(--success)]/30 bg-[var(--success-soft)] px-2.5 py-0.5 text-xs font-semibold text-[var(--success-text)]"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)]" aria-hidden="true" />
              Trực tuyến
            </span>
            <span
              v-else
              class="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-xs font-medium text-[var(--text-secondary)]"
            >
              <span
                class="h-1.5 w-1.5 rounded-full bg-[var(--text-secondary)]"
                aria-hidden="true"
              />
              Chưa mở phòng
            </span>
          </div>

          <button
            type="button"
            aria-label="Đóng"
            class="-mr-1 inline-flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="mt-4 space-y-4">
          <p
            v-if="error"
            role="alert"
            class="rounded-lg border border-[var(--danger)]/40 bg-[var(--danger-soft)] px-3 py-2 text-xs text-[var(--danger-text)]"
          >
            {{ error }}
          </p>

          <div
            v-if="loading"
            class="flex items-center justify-center gap-2 py-8 text-sm text-[var(--text-secondary)]"
          >
            <Loader2 class="h-4 w-4 animate-spin" />
            Đang đồng bộ trạng thái phòng P2P...
          </div>

          <template v-else-if="isShared">
            <!-- Room link + Copy -->
            <div class="flex items-center gap-2">
              <input
                :value="joinCode"
                type="text"
                readonly
                placeholder="link phòng"
                aria-label="Link phòng P2P"
                class="h-11 min-w-0 flex-1 truncate rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70 px-3.5 font-mono text-[13px] text-[var(--text-secondary)] outline-none selection:bg-[var(--accent-soft)] selection:text-[var(--text-primary)] focus:border-[var(--border-strong)]"
                @focus="($event.target as HTMLInputElement | null)?.select()"
              />
              <button
                type="button"
                class="inline-flex h-11 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-[var(--primary)] px-5 text-[13px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90"
                @click="handleCopyLink"
              >
                <Check v-if="copied" class="h-4 w-4" aria-hidden="true" />
                <span>{{ copied ? "Đã chép" : "Sao chép" }}</span>
              </button>
            </div>

            <!-- Members card -->
            <div class="rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] p-3.5">
              <div
                class="mb-2 text-[11px] font-semibold tracking-wide text-[var(--text-secondary)] uppercase"
              >
                THÀNH VIÊN TRONG PHÒNG ({{ sortedPeers.length }})
              </div>

              <div
                v-if="sortedPeers.length === 0"
                class="py-3 text-center text-xs text-[var(--text-secondary)]"
              >
                Chưa có thành viên nào kết nối.
              </div>
              <div
                v-else
                class="max-h-[240px] divide-y divide-[var(--border-default)]/70 overflow-y-auto"
              >
                <div
                  v-for="peer in sortedPeers"
                  :key="peer.peerId"
                  class="flex items-center justify-between gap-3 py-2.5 first:pt-1 last:pb-1"
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <span
                      class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-xs font-semibold text-white"
                      :style="{ backgroundColor: peerColor(peer.peerId) }"
                    >
                      {{ peerInitials(peer.displayName, peer.peerId) }}
                    </span>
                    <span class="truncate text-[14px] font-semibold">
                      {{ peer.displayName || peer.peerId }}
                      <span v-if="peer.peerId === 'local'">(Bạn)</span>
                    </span>
                  </div>

                  <div class="shrink-0">
                    <span
                      v-if="peer.peerId === 'local'"
                      class="inline-flex h-8 items-center rounded-lg border px-3 text-xs font-medium"
                      :class="
                        localRole === 'kicked'
                          ? 'border-[var(--danger)]/40 bg-[var(--danger-soft)] text-[var(--danger-text)]'
                          : 'border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]'
                      "
                    >
                      {{
                        localIsOwner
                          ? "Chủ phòng"
                          : localRole === "kicked"
                            ? "Đã bị đuổi"
                            : localRole === "can_edit"
                              ? "Edit"
                              : "View"
                      }}
                    </span>
                    <span
                      v-else-if="peer.isOwner"
                      class="inline-flex h-8 items-center rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium text-[var(--text-secondary)]"
                    >
                      Chủ phòng
                    </span>
                    <PeerRoleMenu
                      v-else-if="canManageRoles"
                      :role="peer.role"
                      :peer-label="peer.displayName || peer.peerId"
                      :disabled="updatingPeerId === peer.peerId"
                      @change-role="(role) => emit('role-change', peer.peerId, role)"
                      @kick="emit('kick-peer', peer.peerId)"
                    />
                    <span
                      v-else
                      class="inline-flex h-8 items-center rounded-lg border px-3 text-xs font-medium"
                      :class="
                        peer.role === 'kicked'
                          ? 'border-[var(--danger)]/40 bg-[var(--danger-soft)] text-[var(--danger-text)]'
                          : 'border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]'
                      "
                    >
                      {{
                        peer.role === "kicked"
                          ? "Đã bị đuổi"
                          : peer.role === "can_edit"
                            ? "Edit"
                            : "View"
                      }}
                    </span>
                  </div>
                </div>
              </div>
            </div>

            <!-- Close room -->
            <button
              type="button"
              :disabled="closing"
              class="inline-flex h-11 w-full cursor-pointer items-center justify-center rounded-xl border border-[var(--danger)]/70 bg-[var(--danger-soft)]/35 text-[14px] font-semibold text-[var(--danger-text)] transition hover:bg-[var(--danger-soft)] disabled:cursor-not-allowed disabled:opacity-60"
              @click="emit('close-room')"
            >
              {{ closing ? "Đang đóng phòng..." : "Đóng phòng" }}
            </button>
          </template>

          <template v-else>
            <div
              class="rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70 p-4 text-[13px] text-[var(--text-secondary)]"
            >
              Phòng P2P cho tệp <strong class="text-[var(--text-primary)]">{{ spaceName }}</strong>
              hiện chưa mở (có thể do ứng dụng vừa khởi động lại hoặc phòng đã bị đóng). Mở lại
              phòng để nhận link mới và kết nối thành viên.
            </div>
            <div class="flex gap-2">
              <button
                type="button"
                class="inline-flex h-10 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-[var(--primary)] px-4 text-[13px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-60"
                :disabled="creating"
                @click="emit('create-room')"
              >
                <Loader2 v-if="creating" class="h-4 w-4 animate-spin" />
                {{ creating ? "Đang mở phòng..." : "Mở lại phòng P2P" }}
              </button>
              <button
                type="button"
                class="inline-flex h-10 shrink-0 cursor-pointer items-center justify-center rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] px-4 text-[13px] font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)]"
                @click="emit('move-to-solo')"
              >
                Chuyển về Solo
              </button>
            </div>
          </template>
        </div>
      </div>
    </div>
  </Teleport>
</template>
