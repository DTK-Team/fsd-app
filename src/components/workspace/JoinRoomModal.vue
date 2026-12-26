<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { ClipboardPaste, Link2, Loader2, X } from "lucide-vue-next";
import { notify } from "../../lib/notify";

export interface CursorColorOption {
  color: string;
  bg: string;
  label: string;
}

const DISPLAY_NAME_KEY = "fsd.profile.displayName";

const CURSOR_COLORS: readonly CursorColorOption[] = [
  { color: "#10b981", bg: "#ecfdf5", label: "Xanh lá" },
  { color: "#7c3aed", bg: "#f5f3ff", label: "Tím" },
  { color: "#f59e0b", bg: "#fffbeb", label: "Cam" },
  { color: "#ec4899", bg: "#fdf2f8", label: "Hồng" },
];

const props = defineProps<{
  open: boolean;
  joining?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (
    e: "submit",
    payload: { code: string; displayName: string; spaceName?: string; colorLabel: string }
  ): void;
  (e: "clear-error"): void;
}>();

const joinCodeInputRef = ref<HTMLInputElement | null>(null);
const joinCode = ref("");
const joinSpaceName = ref("");
const joinDisplayName = ref("");
const localError = ref<string | null>(null);
const selectedCursorColor = ref<string>(CURSOR_COLORS[0].color);
const pastedFeedback = ref(false);
let pasteTimer: ReturnType<typeof setTimeout> | null = null;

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

function focusJoinCode(): void {
  joinCodeInputRef.value?.focus();
}

async function handlePasteJoinCode(): Promise<void> {
  let clipboardText = "";
  let readFailed = false;
  try {
    if (navigator.clipboard?.readText) {
      clipboardText = (await navigator.clipboard.readText()).trim();
    } else {
      readFailed = true;
    }
  } catch {
    readFailed = true;
  }

  if (!clipboardText) {
    const message = readFailed
      ? "Không đọc được bộ nhớ tạm — hãy dán mã mời thủ công."
      : "Bộ nhớ tạm đang trống — hãy sao chép mã mời từ chủ phòng.";
    localError.value = message;
    notify.info(readFailed ? "Không thể đọc bộ nhớ tạm" : "Bộ nhớ tạm đang trống", {
      description: readFailed
        ? "Hãy dán mã mời thủ công vào ô bên dưới."
        : "Sao chép liên kết mời từ chủ phòng rồi thử lại.",
      id: "paste-invite",
    });
    focusJoinCode();
    return;
  }

  joinCode.value = clipboardText;
  localError.value = null;
  emit("clear-error");
  focusJoinCode();
  notify.success("Đã dán mã mời", { id: "paste-invite" });
  pastedFeedback.value = true;
  if (pasteTimer) clearTimeout(pasteTimer);
  pasteTimer = setTimeout(() => {
    pastedFeedback.value = false;
  }, 1500);
}

function handleSubmit(): void {
  if (props.joining) return;
  const trimmedCode = joinCode.value.trim();
  if (!trimmedCode) {
    localError.value = "Vui lòng dán mã mời P2P.";
    focusJoinCode();
    return;
  }
  const displayNameVal = joinDisplayName.value.trim();
  if (!displayNameVal) {
    localError.value = "Vui lòng nhập tên hiển thị của bạn.";
    return;
  }
  saveStoredName(displayNameVal);
  const selectedColor =
    CURSOR_COLORS.find((c) => c.color === selectedCursorColor.value) ?? CURSOR_COLORS[0];
  localError.value = null;
  emit("clear-error");
  const trimmedSpaceName = joinSpaceName.value.trim();
  emit("submit", {
    code: trimmedCode,
    displayName: displayNameVal,
    spaceName: trimmedSpaceName || undefined,
    colorLabel: selectedColor.label,
  });
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return;
    localError.value = null;
    joinCode.value = "";
    joinSpaceName.value = "";
    emit("clear-error");
    if (!joinDisplayName.value) {
      joinDisplayName.value = readStoredName();
    }
  }
);

onMounted(() => {
  joinDisplayName.value = readStoredName();
});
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
                placeholder="fsd-invite:..."
                :disabled="joining"
                @input="
                  localError = null;
                  emit('clear-error');
                "
              />
              <button
                type="button"
                class="join-paste-btn"
                :class="{ copied: pastedFeedback }"
                :disabled="joining"
                @click.stop="handlePasteJoinCode"
              >
                <ClipboardPaste v-if="!pastedFeedback" class="h-3 w-3" aria-hidden="true" />
                <span>{{ pastedFeedback ? "Đã dán" : "Dán" }}</span>
              </button>
            </div>
            <p v-if="localError || error" role="alert" class="text-xs text-[var(--danger)]">
              {{ localError || error }}
            </p>
          </div>

          <div class="join-field">
            <label class="join-label" for="join-space-name">
              Tên tệp / Team Space
              <span class="text-[11.5px] font-normal text-[var(--text-secondary)]">(tuỳ chọn)</span>
            </label>
            <input
              id="join-space-name"
              v-model="joinSpaceName"
              class="join-name-input"
              type="text"
              :disabled="joining"
              placeholder="Ví dụ: thiet-ke-login"
            />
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
              :disabled="joining"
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
          <button type="button" class="join-btn-cancel" :disabled="joining" @click="emit('close')">
            Hủy
          </button>
          <button
            type="submit"
            class="join-btn-submit inline-flex items-center justify-center gap-1.5"
            :disabled="joining"
          >
            <Loader2 v-if="joining" class="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
            <span>{{ joining ? "Đang tham gia..." : "Tham gia phòng" }}</span>
          </button>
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
