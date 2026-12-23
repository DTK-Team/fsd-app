<script setup lang="ts">
import { ref } from "vue";
import { ClipboardPaste, Link2, X } from "lucide-vue-next";
import { toast } from "vue-sonner";

export interface CursorColorOption {
  color: string;
  bg: string;
  label: string;
}

const SAMPLE_ROOM_LINK = "fsd.app/room/wf-8a92k";

const CURSOR_COLORS: readonly CursorColorOption[] = [
  { color: "#10b981", bg: "#ecfdf5", label: "Xanh lá" },
  { color: "#7c3aed", bg: "#f5f3ff", label: "Tím" },
  { color: "#f59e0b", bg: "#fffbeb", label: "Cam" },
  { color: "#ec4899", bg: "#fdf2f8", label: "Hồng" },
];

defineProps<{ open: boolean }>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "submit", payload: { code: string; displayName: string; colorLabel: string }): void;
}>();

const joinCodeInputRef = ref<HTMLInputElement | null>(null);
const joinCode = ref("");
const joinDisplayName = ref("Lâm Thư");
const joinError = ref<string | null>(null);
const selectedCursorColor = ref<string>(CURSOR_COLORS[0].color);
const pastedFeedback = ref(false);
let pasteTimer: ReturnType<typeof setTimeout> | null = null;

function focusJoinCode(): void {
  joinCodeInputRef.value?.focus();
}

async function handlePasteJoinCode(): Promise<void> {
  let clipboardText = "";
  let usedFallback = false;
  try {
    if (navigator.clipboard?.readText) {
      clipboardText = (await navigator.clipboard.readText()).trim();
    } else {
      usedFallback = true;
    }
  } catch {
    usedFallback = true;
  }

  joinCode.value = clipboardText || SAMPLE_ROOM_LINK;
  joinError.value = null;
  focusJoinCode();
  pastedFeedback.value = true;
  if (pasteTimer) clearTimeout(pasteTimer);
  pasteTimer = setTimeout(() => {
    pastedFeedback.value = false;
  }, 1500);

  if (clipboardText) {
    toast.success("Đã dán link phòng");
  } else if (usedFallback) {
    toast.info("Không đọc được clipboard — đã điền mã phòng mẫu");
  } else {
    toast.info("Clipboard trống — đã điền mã phòng mẫu");
  }
}

function handleSubmit(): void {
  const trimmedCode = joinCode.value.trim();
  if (!trimmedCode) {
    joinError.value = "Vui lòng nhập link hoặc mã phòng.";
    return;
  }
  const displayNameVal = joinDisplayName.value.trim() || "Lâm Thư";
  const selectedColor =
    CURSOR_COLORS.find((c) => c.color === selectedCursorColor.value) ?? CURSOR_COLORS[0];
  joinError.value = null;
  emit("submit", {
    code: trimmedCode,
    displayName: displayNameVal,
    colorLabel: selectedColor.label,
  });
  joinCode.value = "";
}
</script>

<template>
  <div v-if="open" class="modal-backdrop" @click.self="emit('close')">
    <div
      class="modal-card join-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="modal-join-title"
    >
      <form @submit.prevent="handleSubmit">
        <div class="join-head">
          <span id="modal-join-title" class="join-title">Tham gia phòng P2P</span>
          <button type="button" class="access-close" aria-label="Đóng" @click="emit('close')">
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="join-body">
          <div class="join-field">
            <label class="join-label" for="join-code-input">
              Link hoặc mã phòng
              <span class="join-required" aria-hidden="true">*</span>
            </label>
            <div class="join-code-wrap" @click="focusJoinCode">
              <span class="join-code-icon" aria-hidden="true">
                <Link2 class="h-[15px] w-[15px]" />
              </span>
              <input
                id="join-code-input"
                ref="joinCodeInputRef"
                v-model="joinCode"
                type="text"
                :placeholder="SAMPLE_ROOM_LINK"
                @input="joinError = null"
              />
              <button
                type="button"
                class="join-paste-btn"
                :class="{ copied: pastedFeedback }"
                @click.stop="handlePasteJoinCode"
              >
                <ClipboardPaste v-if="!pastedFeedback" class="h-3 w-3" aria-hidden="true" />
                <span>{{ pastedFeedback ? "Đã dán" : "Dán" }}</span>
              </button>
            </div>
            <p v-if="joinError" role="alert" class="text-xs text-[var(--danger)]">
              {{ joinError }}
            </p>
          </div>

          <div class="join-field">
            <label class="join-label" for="join-display-name">
              Tên hiển thị của bạn
              <span class="join-required" aria-hidden="true">*</span>
            </label>
            <input
              id="join-display-name"
              v-model="joinDisplayName"
              class="join-name-input"
              type="text"
              required
              placeholder="Nhập tên hiển thị..."
            />
          </div>

          <div class="join-field">
            <span class="join-label">Màu con trỏ chuột trên Canvas</span>
            <div class="join-color-grid" role="group" aria-label="Màu con trỏ chuột trên Canvas">
              <button
                v-for="chip in CURSOR_COLORS"
                :key="chip.color"
                type="button"
                class="join-color-chip"
                :class="{ active: selectedCursorColor === chip.color }"
                :aria-pressed="selectedCursorColor === chip.color"
                :style="{ '--chip-color': chip.color, '--chip-bg': chip.bg }"
                @click="selectedCursorColor = chip.color"
              >
                <span class="join-color-dot" aria-hidden="true" />
                <span>{{ chip.label }}</span>
              </button>
            </div>
          </div>
        </div>

        <div class="join-foot">
          <button type="button" class="join-btn-cancel" @click="emit('close')">Hủy</button>
          <button type="submit" class="join-btn-submit">Tham gia phòng</button>
        </div>
      </form>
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

.join-dialog {
  width: 480px;
}

.join-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 22px 16px;
  border-bottom: 1px solid var(--border-default);
}

.join-title {
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.015em;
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

.join-body {
  padding: 20px 22px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.join-field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.join-label {
  font-size: 13px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  gap: 3px;
}

.join-required {
  color: var(--danger);
  font-weight: 600;
}

.join-code-wrap {
  height: 44px;
  padding: 0 6px 0 12px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: text;
}

.join-code-wrap:focus-within {
  border-color: var(--accent-primary);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.join-code-icon {
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

.join-code-wrap input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 14px;
  color: var(--text-primary);
  outline: none;
}

.join-paste-btn {
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--border-default);
  border-radius: 7px;
  background: var(--bg-canvas);
  color: var(--text-secondary);
  font-size: 12.5px;
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  flex-shrink: 0;
}

.join-paste-btn.copied {
  background: var(--success-soft);
  border-color: color-mix(in srgb, var(--success) 45%, transparent);
  color: var(--success);
}

.join-name-input {
  width: 100%;
  height: 44px;
  padding: 0 14px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  font-size: 14px;
  color: var(--text-primary);
  outline: none;
}

.join-name-input:focus {
  border-color: var(--accent-primary);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.join-color-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.join-color-chip {
  height: 40px;
  padding: 0 10px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  cursor: pointer;
  white-space: nowrap;
}

.join-color-chip.active {
  border-color: var(--chip-color);
  background: var(--chip-bg);
  color: var(--text-primary);
  font-weight: 600;
}

.join-color-dot {
  width: 12px;
  height: 12px;
  border-radius: 999px;
  background: var(--chip-color);
  flex-shrink: 0;
}

.join-foot {
  padding: 14px 22px 18px;
  border-top: 1px solid var(--border-default);
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.join-btn-cancel {
  height: 40px;
  padding: 0 18px;
  border: 1px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  color: var(--text-primary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
}

.join-btn-submit {
  height: 40px;
  padding: 0 20px;
  border: 0;
  border-radius: 10px;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
}

@media (max-width: 520px) {
  .join-color-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
