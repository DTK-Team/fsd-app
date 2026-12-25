<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Check, Copy, Loader2, X } from "lucide-vue-next";
import { toast } from "vue-sonner";
import type { BoardAccessRole } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import FlatSelect from "../ui/FlatSelect.vue";

const PEER_COLORS = ["#059669", "#7c3aed", "#d97706", "#2563eb", "#db2777", "#0891b2"] as const;

const ROLE_OPTIONS: readonly { value: BoardAccessRole; label: string }[] = [
  { value: "can_view", label: "Chỉ xem" },
  { value: "can_edit", label: "Chỉnh sửa" },
];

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
  (e: "close-room"): void;
}>();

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

async function handleCopyLink(): Promise<void> {
  const code = props.joinCode.trim();
  if (!code) return;
  try {
    if (!navigator.clipboard?.writeText) {
      toast.error("Trình duyệt không hỗ trợ sao chép tự động. Vui lòng sao chép thủ công.");
      return;
    }
    await navigator.clipboard.writeText(code);
    copied.value = true;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied.value = false;
    }, 1800);
    toast.success("Đã sao chép mã mời P2P");
  } catch {
    toast.error("Không thể sao chép mã mời. Vui lòng sao chép thủ công.");
  }
}

function handleRoleChange(peerId: string, value: string): void {
  const role: BoardAccessRole = value === "can_edit" ? "can_edit" : "can_view";
  emit("role-change", peerId, role);
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) copied.value = false;
  }
);
</script>

<template>
  <div v-if="open" class="modal-backdrop" @click.self="emit('close')">
    <div
      class="modal-card access-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="modal-access-title"
    >
      <div class="access-head">
        <div class="access-title-wrap">
          <span id="modal-access-title" class="text-[17px] font-bold">Quản lý quyền truy cập</span>
          <span v-if="isShared" class="access-live">
            <span class="status-dot" />
            Trực tuyến
          </span>
          <span v-else class="access-offline">
            <span class="status-dot-off" />
            Chưa mở phòng
          </span>
        </div>
        <button type="button" class="access-close" aria-label="Đóng" @click="emit('close')">
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="access-body">
        <div class="text-[12.5px] text-[var(--text-secondary)]">
          Mã mời phòng P2P · Tệp: <strong>{{ spaceName }}</strong>
          <span v-if="isShared"> (Người mới mặc định: Chỉ xem)</span>
        </div>

        <p
          v-if="error"
          role="alert"
          class="rounded-lg border border-[var(--danger)]/40 bg-[var(--danger-soft)] px-3 py-2 text-xs text-[var(--danger)]"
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
          <div class="access-link-row">
            <input
              :value="joinCode"
              class="access-link-input"
              type="text"
              readonly
              aria-label="Mã mời phòng P2P"
              @focus="($event.target as HTMLInputElement | null)?.select()"
            />
            <button type="button" class="access-copy-btn" @click="handleCopyLink">
              <Check v-if="copied" class="h-3.5 w-3.5" />
              <Copy v-else class="h-3.5 w-3.5" />
              {{ copied ? "Đã chép" : "Sao chép" }}
            </button>
          </div>

          <div class="access-members-box">
            <div class="access-members-label">
              THÀNH VIÊN ĐANG KẾT NỐI ({{ sortedPeers.length }})
            </div>

            <div
              v-if="sortedPeers.length === 0"
              class="py-3 text-center text-xs text-[var(--text-secondary)]"
            >
              Chưa có thành viên nào kết nối.
            </div>
            <div v-else>
              <div v-for="peer in sortedPeers" :key="peer.peerId" class="member-row">
                <div class="member-left">
                  <span class="member-avatar" :style="{ backgroundColor: peerColor(peer.peerId) }">
                    {{ peerInitials(peer.displayName, peer.peerId) }}
                  </span>
                  <div class="min-w-0">
                    <div class="member-name truncate">
                      {{ peer.displayName || peer.peerId }}
                      <span
                        v-if="peer.peerId === 'local'"
                        class="ml-1 text-xs font-normal text-[var(--text-secondary)]"
                      >
                        (Bạn)
                      </span>
                    </div>
                    <div class="member-sub">
                      {{ peer.online ? "Đang trực tuyến" : "Ngoại tuyến" }} ·
                      {{
                        (peer.peerId === "local" ? localIsOwner : peer.isOwner)
                          ? "Chủ phòng"
                          : roleLabel(peer.peerId === "local" ? localRole : peer.role)
                      }}
                    </div>
                  </div>
                </div>

                <div class="member-actions">
                  <span
                    v-if="peer.peerId === 'local' || peer.isOwner || !canManageRoles"
                    class="role-badge"
                  >
                    {{
                      (peer.peerId === "local" ? localIsOwner : peer.isOwner)
                        ? "Chủ phòng"
                        : roleLabel(peer.peerId === "local" ? localRole : peer.role)
                    }}
                  </span>
                  <div v-else class="w-[104px]">
                    <FlatSelect
                      :model-value="peer.role"
                      :options="ROLE_OPTIONS"
                      size="sm"
                      :disabled="updatingPeerId === peer.peerId"
                      :aria-label="`Quyền của ${peer.displayName || peer.peerId}`"
                      @change="(val: string) => handleRoleChange(peer.peerId, val)"
                    />
                  </div>
                </div>
              </div>
            </div>
          </div>

          <button
            type="button"
            class="access-close-room"
            :disabled="closing"
            @click="emit('close-room')"
          >
            {{ closing ? "Đang đóng phòng..." : "Đóng phòng P2P" }}
          </button>
        </template>

        <template v-else>
          <div
            class="rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] p-4 text-[13px] text-[var(--text-secondary)]"
          >
            Phòng P2P cho tệp này hiện chưa mở (có thể do ứng dụng vừa khởi động lại hoặc phòng đã
            bị đóng). Mở lại phòng để nhận mã mời mới và kết nối thành viên thật.
          </div>
          <div class="flex gap-2">
            <button
              type="button"
              class="access-copy-btn flex-1 justify-center"
              :disabled="creating"
              @click="emit('create-room')"
            >
              <Loader2 v-if="creating" class="h-3.5 w-3.5 animate-spin" />
              {{ creating ? "Đang mở phòng..." : "Mở lại phòng P2P" }}
            </button>
            <button type="button" class="access-secondary-btn" @click="emit('move-to-solo')">
              Chuyển về Solo
            </button>
          </div>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(9, 9, 11, 0.28);
  padding: 16px;
}

.modal-card {
  border: 1px solid var(--border-default);
  border-radius: 16px;
  background: var(--bg-elevated);
  color: var(--text-primary);
  box-shadow: 0 24px 60px rgba(9, 9, 11, 0.22);
  max-width: 100%;
}

.access-dialog {
  width: 500px;
}

.access-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 18px 20px 12px;
}

.access-title-wrap {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.access-live {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  background: var(--success-soft);
  color: var(--success);
}

.access-offline {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  background: var(--bg-surface);
  color: var(--text-secondary);
}

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--success);
}

.status-dot-off {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--text-secondary);
}

.access-close {
  width: 30px;
  height: 30px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.access-close:hover {
  background: var(--bg-surface);
  color: var(--text-primary);
}

.access-body {
  padding: 0 20px 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.access-link-row {
  display: flex;
  gap: 8px;
}

.access-link-input {
  flex: 1;
  min-width: 0;
  height: 38px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  background: var(--bg-canvas);
  padding: 0 12px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 12px;
  color: var(--text-secondary);
}

.access-copy-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 38px;
  padding: 0 14px;
  border-radius: 8px;
  border: 0;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  flex-shrink: 0;
}

.access-copy-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.access-secondary-btn {
  height: 38px;
  padding: 0 14px;
  border-radius: 8px;
  border: 1px solid var(--border-default);
  background: var(--bg-app);
  color: var(--text-primary);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  flex-shrink: 0;
}

.access-secondary-btn:hover {
  background: var(--bg-surface);
}

.access-members-box {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.access-members-label {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--text-secondary);
}

.member-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 0;
  border-top: 1px solid var(--bg-canvas);
}

.member-row:first-child {
  border-top: 0;
  padding-top: 0;
}

.member-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.member-avatar {
  width: 32px;
  height: 32px;
  border-radius: 999px;
  color: #ffffff;
  font-size: 11.5px;
  font-weight: 600;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.member-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
}

.role-badge {
  display: inline-flex;
  align-items: center;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 500;
  border: 1px solid var(--border-default);
  background: var(--bg-canvas);
  color: var(--text-secondary);
}

.member-sub {
  font-size: 11.5px;
  color: var(--text-secondary);
}

.member-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.access-close-room {
  width: 100%;
  height: 40px;
  border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
  border-radius: 8px;
  background: var(--bg-app);
  color: var(--danger);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
}

.access-close-room:hover:not(:disabled) {
  background: var(--danger-soft);
}

.access-close-room:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>
