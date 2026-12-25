<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Check, Copy, Loader2, Lock, X } from "lucide-vue-next";
import type { BoardAccessRole } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import FlatSelect from "../ui/FlatSelect.vue";

const DISPLAY_NAME_KEY = "fsd.profile.displayName";

const PEER_COLORS = ["#059669", "#7c3aed", "#d97706", "#2563eb", "#db2777", "#0891b2"] as const;

const ROLE_OPTIONS: readonly { value: BoardAccessRole; label: string }[] = [
  { value: "can_view", label: "Chỉ xem" },
  { value: "can_edit", label: "Chỉnh sửa" },
];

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
  [...props.peers].sort((a, b) => {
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

function roleLabel(role: BoardAccessRole): string {
  return role === "can_edit" ? "Chỉnh sửa" : "Chỉ xem";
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

function handleRoleChange(peerId: string, nextValue: string): void {
  const role: BoardAccessRole = nextValue === "can_edit" ? "can_edit" : "can_view";
  emit("change-role", peerId, role);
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
        class="w-full max-w-[380px] rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-5 text-[var(--text-primary)] shadow-[0_16px_40px_-12px_rgba(9,9,11,0.18)]"
      >
        <!-- Header -->
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <h2
                id="share-board-title"
                class="text-[15px] leading-5 font-semibold tracking-[-0.015em]"
              >
                Chia sẻ
              </h2>
              <span
                v-if="isShared"
                class="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--success)]"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)]" aria-hidden="true" />
                Đang mở
              </span>
            </div>
            <p class="mt-0.5 truncate text-xs text-[var(--text-secondary)]">
              {{ fileName }}
            </p>
          </div>

          <button
            type="button"
            aria-label="Đóng"
            class="-mt-0.5 -mr-1 inline-flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <!-- State 1: Riêng tư -->
        <form v-if="!isShared" class="mt-5" @submit.prevent="handleSubmitCreate">
          <div>
            <label
              for="share-owner-name"
              class="mb-1.5 block text-xs font-medium text-[var(--text-primary)]"
            >
              Tên của bạn
            </label>
            <input
              id="share-owner-name"
              ref="nameInputRef"
              v-model="displayName"
              type="text"
              maxlength="48"
              placeholder="Nhập tên hiển thị"
              class="h-9 w-full rounded-md border bg-[var(--bg-app)] px-3 text-[13px] text-[var(--text-primary)] outline-none transition placeholder:text-[var(--text-secondary)]/60"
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

          <div class="mt-3.5 flex items-center gap-2 text-xs text-[var(--text-secondary)]">
            <Lock class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span>Người mới tham gia mặc định chỉ có quyền xem.</span>
          </div>

          <p
            v-if="error"
            role="alert"
            class="mt-3 rounded-md bg-[var(--danger-soft)] px-2.5 py-2 text-xs text-[var(--danger)]"
          >
            {{ error }}
          </p>

          <div class="mt-5 flex items-center justify-end gap-2">
            <button
              type="button"
              class="inline-flex h-8 cursor-pointer items-center justify-center rounded-md px-3 text-xs font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
              @click="emit('close')"
            >
              Hủy
            </button>
            <button
              type="submit"
              :disabled="creating"
              class="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-md bg-[var(--primary)] px-3.5 text-xs font-medium text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-60"
            >
              <Loader2 v-if="creating" class="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
              <span>{{ creating ? "Đang tạo..." : "Tạo mã mời" }}</span>
            </button>
          </div>
        </form>

        <!-- State 2: Đang chia sẻ P2P -->
        <div v-else class="mt-5">
          <div>
            <label
              for="share-join-code"
              class="mb-1.5 block text-xs font-medium text-[var(--text-primary)]"
            >
              Mã mời P2P
            </label>
            <div class="flex items-center gap-1.5">
              <input
                id="share-join-code"
                ref="codeInputRef"
                :value="joinCode"
                type="text"
                readonly
                class="h-9 min-w-0 flex-1 truncate rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-mono text-[12px] text-[var(--text-secondary)] outline-none selection:bg-[var(--accent-soft)] selection:text-[var(--text-primary)] focus:border-[var(--border-strong)]"
                @focus="codeInputRef?.select()"
              />
              <button
                type="button"
                class="inline-flex h-9 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 text-xs font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)]"
                @click="handleCopyCode"
              >
                <Check v-if="copied" class="h-3.5 w-3.5 text-[var(--success)]" aria-hidden="true" />
                <Copy v-else class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ copied ? "Đã chép" : "Chép" }}</span>
              </button>
            </div>
          </div>

          <div class="mt-4">
            <div class="mb-1.5 text-[11px] font-medium text-[var(--text-secondary)]">
              Thành viên ({{ sortedPeers.length }})
            </div>

            <div class="max-h-[196px] space-y-0.5 overflow-y-auto">
              <div
                v-for="peer in sortedPeers"
                :key="peer.peerId"
                class="flex items-center justify-between gap-2.5 rounded-md px-1.5 py-1.5 transition hover:bg-[var(--bg-surface)]/60"
              >
                <div class="flex min-w-0 items-center gap-2.5">
                  <span
                    class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[10px] font-semibold text-white"
                    :style="{ backgroundColor: peerColor(peer.peerId) }"
                  >
                    {{ peerInitials(peer.displayName, peer.peerId) }}
                  </span>
                  <div class="flex min-w-0 items-center gap-1.5 text-[13px]">
                    <span class="truncate font-medium">{{ peer.displayName || peer.peerId }}</span>
                    <span
                      v-if="peer.peerId === 'local'"
                      class="shrink-0 text-[11px] text-[var(--text-secondary)]"
                    >
                      bạn
                    </span>
                    <span
                      v-if="peer.online && peer.peerId !== 'local'"
                      class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--success)]"
                      title="Trực tuyến"
                      aria-label="Trực tuyến"
                    />
                  </div>
                </div>

                <div class="shrink-0">
                  <span v-if="peer.peerId === 'local'" class="text-xs text-[var(--text-secondary)]">
                    {{ localIsOwner ? "Chủ phòng" : roleLabel(localRole) }}
                  </span>
                  <span v-else-if="peer.isOwner" class="text-xs text-[var(--text-secondary)]">
                    Chủ phòng
                  </span>
                  <div v-else-if="canManageRoles" class="w-[100px]">
                    <FlatSelect
                      :model-value="peer.role"
                      :options="ROLE_OPTIONS"
                      size="xs"
                      :disabled="updatingPeerId === peer.peerId"
                      :aria-label="`Quyền của ${peer.displayName || peer.peerId}`"
                      @change="(val: string) => handleRoleChange(peer.peerId, val)"
                    />
                  </div>
                  <span v-else class="text-xs text-[var(--text-secondary)]">
                    {{ roleLabel(peer.role) }}
                  </span>
                </div>
              </div>
            </div>
          </div>

          <p
            v-if="error"
            role="alert"
            class="mt-3 rounded-md bg-[var(--danger-soft)] px-2.5 py-2 text-xs text-[var(--danger)]"
          >
            {{ error }}
          </p>

          <div class="mt-5 flex items-center justify-between gap-2">
            <button
              type="button"
              :disabled="closing"
              class="inline-flex h-8 cursor-pointer items-center justify-center rounded-md px-2 text-xs font-medium text-[var(--text-secondary)] transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] disabled:cursor-not-allowed disabled:opacity-60"
              @click="emit('stop-sharing')"
            >
              {{ closing ? "Đang dừng..." : "Dừng chia sẻ" }}
            </button>

            <button
              type="button"
              class="inline-flex h-8 cursor-pointer items-center justify-center rounded-md bg-[var(--primary)] px-3.5 text-xs font-medium text-[var(--primary-fg)] transition hover:opacity-90"
              @click="emit('close')"
            >
              Xong
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
