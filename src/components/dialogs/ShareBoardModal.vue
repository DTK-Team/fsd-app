<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Check, FileText, Loader2, X } from "lucide-vue-next";
import type { BoardAccessRole } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import PeerRoleMenu from "../workspace/PeerRoleMenu.vue";

const DISPLAY_NAME_KEY = "fsd.profile.displayName";

const PEER_COLORS = ["#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777", "#0e7490"] as const;

const props = defineProps<{
  open: boolean;
  fileName: string;
  isShared: boolean;
  joinCode: string;
  localRole: BoardAccessRole;
  localIsOwner?: boolean;
  peers: readonly RoomPeerPresence[];
  creating?: boolean;
  closing?: boolean;
  updatingPeerId?: string | null;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "create-invite", displayName: string): void;
  (e: "change-role", peerId: string, role: BoardAccessRole): void;
  (e: "kick-peer", peerId: string): void;
  (e: "stop-sharing"): void;
  (e: "copied", joinCode: string): void;
  (e: "clear-error"): void;
}>();

const nameInputRef = ref<HTMLInputElement | null>(null);
const codeInputRef = ref<HTMLInputElement | null>(null);
const displayName = ref("");
const nameError = ref<string | null>(null);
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

function readStoredName(): string {
  try {
    return localStorage.getItem(DISPLAY_NAME_KEY)?.trim() || "";
  } catch {
    return "";
  }
}

function saveStoredName(name: string): void {
  try {
    localStorage.setItem(DISPLAY_NAME_KEY, name);
  } catch {
    // Bỏ qua khi storage bị chặn.
  }
}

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

function handleSubmitCreate(): void {
  const trimmed = displayName.value.trim();
  if (!trimmed) {
    nameError.value = "Vui lòng nhập tên hiển thị.";
    nameInputRef.value?.focus();
    return;
  }
  nameError.value = null;
  saveStoredName(trimmed);
  emit("create-invite", trimmed);
}

async function handleCopyCode(): Promise<void> {
  const code = props.joinCode.trim();
  if (!code) return;
  try {
    if (!navigator.clipboard?.writeText) {
      codeInputRef.value?.focus();
      codeInputRef.value?.select();
      return;
    }
    await navigator.clipboard.writeText(code);
    copied.value = true;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied.value = false;
    }, 1800);
    emit("copied", code);
  } catch {
    codeInputRef.value?.focus();
    codeInputRef.value?.select();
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
    if (!isOpen) return;
    copied.value = false;
    nameError.value = null;
    emit("clear-error");
    if (!displayName.value) {
      displayName.value = readStoredName();
    }
    void nextTick(() => {
      if (props.isShared) {
        codeInputRef.value?.focus();
      } else {
        nameInputRef.value?.focus();
        nameInputRef.value?.select();
      }
    });
  }
);

onMounted(() => {
  displayName.value = readStoredName();
  window.addEventListener("keydown", handleGlobalKeydown);
});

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
        aria-labelledby="share-board-title"
        class="w-full rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-6 text-[var(--text-primary)] shadow-[0_20px_48px_-12px_rgba(9,9,11,0.2)]"
        :class="isShared ? 'max-w-[460px]' : 'max-w-[440px]'"
      >
        <!-- Header -->
        <div class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 flex-wrap items-center gap-2.5">
            <h2 id="share-board-title" class="text-[18px] leading-6 font-bold tracking-[-0.015em]">
              {{ isShared ? "Quản lý quyền truy cập" : "Chia sẻ file" }}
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
              class="inline-flex items-center rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-0.5 text-xs font-medium text-[var(--text-secondary)]"
            >
              Chưa chia sẻ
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

        <!-- State 1: Chưa chia sẻ (Popup A) -->
        <form v-if="!isShared" class="mt-4 space-y-4" @submit.prevent="handleSubmitCreate">
          <!-- File summary box -->
          <div
            class="flex items-center gap-2 rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70 px-3.5 py-2.5"
          >
            <FileText class="h-4 w-4 shrink-0 text-[var(--text-primary)]" aria-hidden="true" />
            <span class="truncate text-[13px] font-semibold">{{ fileName }}</span>
            <span class="shrink-0 text-xs text-[var(--text-secondary)]">· Riêng tư</span>
          </div>

          <!-- Display name -->
          <div>
            <label
              for="share-owner-name"
              class="mb-1.5 block text-[13px] font-semibold text-[var(--text-primary)]"
            >
              Tên hiển thị của bạn (Chủ phòng) *
            </label>
            <input
              id="share-owner-name"
              ref="nameInputRef"
              v-model="displayName"
              type="text"
              maxlength="48"
              placeholder="Nhập tên hiển thị"
              class="h-11 w-full rounded-xl border bg-[var(--bg-surface)]/70 px-3.5 text-sm text-[var(--text-primary)] outline-none transition placeholder:text-[var(--text-secondary)]/60 focus:bg-[var(--bg-app)]"
              :class="
                nameError
                  ? 'border-[var(--danger)]'
                  : 'border-[var(--border-default)] focus:border-[var(--border-strong)] focus:ring-2 focus:ring-[var(--border-default)]/70'
              "
              @input="
                nameError = null;
                emit('clear-error');
              "
            />
            <p v-if="nameError" role="alert" class="mt-1.5 text-xs text-[var(--danger)]">
              {{ nameError }}
            </p>
          </div>

          <!-- Default role -->
          <div>
            <span class="mb-1.5 block text-[13px] font-semibold text-[var(--text-primary)]">
              Quyền mặc định cho người mới vào link
            </span>
            <div
              class="flex h-11 items-center justify-between rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70 px-3.5"
            >
              <span class="text-[13px] font-medium text-[var(--text-secondary)]">
                Chỉ xem (View)
              </span>
              <span
                class="rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]"
              >
                Mặc định
              </span>
            </div>
          </div>

          <p
            v-if="error"
            role="alert"
            class="rounded-lg bg-[var(--danger-soft)] px-3 py-2 text-xs text-[var(--danger-text)]"
          >
            {{ error }}
          </p>

          <!-- Footer -->
          <div
            class="flex items-center justify-end gap-2.5 border-t border-[var(--border-default)] pt-4"
          >
            <button
              type="button"
              class="inline-flex h-10 cursor-pointer items-center justify-center rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] px-5 text-[13px] font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)]"
              @click="emit('close')"
            >
              Đóng
            </button>
            <button
              type="submit"
              :disabled="creating"
              class="inline-flex h-10 cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-[var(--primary)] px-6 text-[13px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-60"
            >
              <Loader2 v-if="creating" class="h-4 w-4 animate-spin" aria-hidden="true" />
              <span>{{ creating ? "Đang tạo..." : "Tạo link phòng" }}</span>
            </button>
          </div>
        </form>

        <!-- State 2: Quản lý phòng P2P (Popup B) -->
        <div v-else class="mt-4 space-y-4">
          <!-- Room link + Copy -->
          <div class="flex items-center gap-2">
            <input
              id="share-join-code"
              ref="codeInputRef"
              :value="joinCode"
              type="text"
              readonly
              placeholder="link phòng"
              aria-label="Link phòng P2P"
              class="h-11 min-w-0 flex-1 truncate rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70 px-3.5 font-mono text-[13px] text-[var(--text-secondary)] outline-none selection:bg-[var(--accent-soft)] selection:text-[var(--text-primary)] focus:border-[var(--border-strong)]"
              @focus="codeInputRef?.select()"
            />
            <button
              type="button"
              class="inline-flex h-11 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-[var(--primary)] px-5 text-[13px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90"
              @click="handleCopyCode"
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

            <div class="max-h-[240px] divide-y divide-[var(--border-default)]/70 overflow-y-auto">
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
                    @change-role="(role) => emit('change-role', peer.peerId, role)"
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

          <p
            v-if="error"
            role="alert"
            class="rounded-lg bg-[var(--danger-soft)] px-3 py-2 text-xs text-[var(--danger-text)]"
          >
            {{ error }}
          </p>

          <!-- Close room -->
          <button
            type="button"
            :disabled="closing"
            class="inline-flex h-11 w-full cursor-pointer items-center justify-center rounded-xl border border-[var(--danger)]/70 bg-[var(--danger-soft)]/35 text-[14px] font-semibold text-[var(--danger-text)] transition hover:bg-[var(--danger-soft)] disabled:cursor-not-allowed disabled:opacity-60"
            @click="emit('stop-sharing')"
          >
            {{ closing ? "Đang đóng phòng..." : "Đóng phòng" }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
