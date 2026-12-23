<script setup lang="ts">
import { computed } from "vue";
import { X } from "lucide-vue-next";
import { toast } from "vue-sonner";
import FlatSelect from "../ui/FlatSelect.vue";

export interface RoomMember {
  id: string;
  name: string;
  initials: string;
  color: string;
  role: "owner" | "edit" | "view";
  badge?: string;
  tag?: string;
  sub: string;
}

const ROLE_OPTIONS: readonly { value: "edit" | "view"; label: string }[] = [
  { value: "edit", label: "Edit" },
  { value: "view", label: "View" },
];

const props = defineProps<{
  open: boolean;
  spaceName: string;
  members: readonly RoomMember[];
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "role-change", memberId: string, role: "edit" | "view"): void;
  (e: "kick", memberId: string): void;
  (e: "close-room"): void;
}>();

const roomLink = computed(() => `fsd.app/room/${props.spaceName.toLowerCase()}-8a92k`);

async function handleCopyLink(): Promise<void> {
  const link = roomLink.value;
  try {
    if (!navigator.clipboard?.writeText) {
      toast.error("Trình duyệt không hỗ trợ sao chép tự động. Vui lòng sao chép thủ công.");
      return;
    }
    await navigator.clipboard.writeText(link);
    toast.success(`Đã sao chép ${link}`);
  } catch {
    toast.error("Không thể sao chép liên kết. Vui lòng sao chép thủ công.");
  }
}

function handleRoleChange(memberId: string, value: string): void {
  emit("role-change", memberId, value === "edit" ? "edit" : "view");
}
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
          <span class="access-live">
            <span class="status-dot" />
            Trực tuyến
          </span>
        </div>
        <button type="button" class="access-close" aria-label="Đóng" @click="emit('close')">
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="access-body">
        <div class="text-[12.5px] text-[var(--text-secondary)]">
          Đường dẫn phòng P2P · Space: <strong>{{ spaceName }}</strong> (Người mới mặc định: View)
        </div>

        <div class="access-link-row">
          <input
            :value="roomLink"
            class="access-link-input"
            type="text"
            readonly
            aria-label="Đường dẫn phòng P2P"
          />
          <button type="button" class="access-copy-btn" @click="handleCopyLink">Sao chép</button>
        </div>

        <div class="access-members-box">
          <div class="access-members-label">THÀNH VIÊN TRONG PHÒNG ({{ members.length }})</div>

          <div>
            <div v-for="member in members" :key="member.id" class="member-row">
              <div class="member-left">
                <span class="member-avatar" :style="{ backgroundColor: member.color }">
                  {{ member.initials }}
                </span>
                <div class="min-w-0">
                  <div class="member-name">
                    {{ member.name }}
                    <span v-if="member.tag" class="role-badge member-tag">{{ member.tag }}</span>
                  </div>
                  <div class="member-sub">{{ member.sub }}</div>
                </div>
              </div>

              <div class="member-actions">
                <span v-if="member.role === 'owner'" class="role-badge">{{ member.badge }}</span>
                <template v-else>
                  <div class="w-[82px]">
                    <FlatSelect
                      :model-value="member.role"
                      :options="ROLE_OPTIONS"
                      size="sm"
                      :aria-label="`Quyền của ${member.name}`"
                      @change="(val: string) => handleRoleChange(member.id, val)"
                    />
                  </div>
                  <button type="button" class="member-kick-btn" @click="emit('kick', member.id)">
                    Mời ra
                  </button>
                </template>
              </div>
            </div>
          </div>
        </div>

        <button type="button" class="access-close-room" @click="emit('close-room')">
          Đóng phòng P2P
        </button>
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

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--success);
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
  font-size: 13px;
  color: var(--text-secondary);
}

.access-copy-btn {
  height: 38px;
  padding: 0 16px;
  border-radius: 8px;
  border: 0;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  flex-shrink: 0;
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

.member-tag {
  margin-left: 4px;
  background: var(--warning-soft);
  border-color: color-mix(in srgb, var(--warning) 35%, transparent);
  color: var(--warning);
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

.member-kick-btn {
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  background: var(--bg-app);
  color: var(--danger);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.member-kick-btn:hover {
  background: var(--danger-soft);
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

.access-close-room:hover {
  background: var(--danger-soft);
}
</style>
