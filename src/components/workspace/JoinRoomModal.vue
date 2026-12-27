<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ClipboardPaste, Link2, Loader2, X } from "lucide-vue-next";
import { notify } from "../../lib/notify";

const DISPLAY_NAME_KEY = "fsd.profile.displayName";

const props = defineProps<{
  open: boolean;
  joining?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "submit", payload: { code: string; displayName: string; spaceName?: string }): void;
  (e: "clear-error"): void;
}>();

const joinCodeInputRef = ref<HTMLInputElement | null>(null);
const displayNameInputRef = ref<HTMLInputElement | null>(null);
const joinCode = ref("");
const joinSpaceName = ref("");
const joinDisplayName = ref("");
const codeError = ref<string | null>(null);
const nameError = ref<string | null>(null);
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

function requestClose(): void {
  if (props.joining) return;
  emit("close");
}

async function handlePasteJoinCode(): Promise<void> {
  if (props.joining) return;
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
    codeError.value = message;
    notify.info(readFailed ? "Không đọc được bộ nhớ tạm" : "Bộ nhớ tạm đang trống", {
      id: "paste-invite",
    });
    focusJoinCode();
    return;
  }

  joinCode.value = clipboardText;
  codeError.value = null;
  emit("clear-error");
  focusJoinCode();
  notify.success("Đã dán mã mời", { id: "paste-invite" });
  pastedFeedback.value = true;
  if (pasteTimer) clearTimeout(pasteTimer);
  pasteTimer = setTimeout(() => {
    pastedFeedback.value = false;
  }, 1500);
}

function handleInputPaste(event: ClipboardEvent): void {
  const text = event.clipboardData?.getData("text")?.trim();
  if (!text) return;
  event.preventDefault();
  joinCode.value = text;
  codeError.value = null;
  emit("clear-error");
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
    codeError.value = "Vui lòng dán mã mời P2P.";
    focusJoinCode();
    return;
  }
  const displayNameVal = joinDisplayName.value.trim();
  if (!displayNameVal) {
    nameError.value = "Vui lòng nhập tên hiển thị của bạn.";
    displayNameInputRef.value?.focus();
    return;
  }
  saveStoredName(displayNameVal);
  codeError.value = null;
  nameError.value = null;
  emit("clear-error");
  const trimmedSpaceName = joinSpaceName.value.trim();
  emit("submit", {
    code: trimmedCode,
    displayName: displayNameVal,
    spaceName: trimmedSpaceName || undefined,
  });
}

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return;
    codeError.value = null;
    nameError.value = null;
    joinCode.value = "";
    joinSpaceName.value = "";
    emit("clear-error");
    if (!joinDisplayName.value) {
      joinDisplayName.value = readStoredName();
    }
    await nextTick();
    focusJoinCode();
  }
);

onMounted(() => {
  joinDisplayName.value = readStoredName();
});

onBeforeUnmount(() => {
  if (pasteTimer) {
    clearTimeout(pasteTimer);
    pasteTimer = null;
  }
});
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="modal-backdrop" @click.self="requestClose">
      <div
        class="modal-card join-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="modal-join-title"
      >
        <form novalidate @submit.prevent="handleSubmit">
          <div class="join-head">
            <h2 id="modal-join-title" class="join-title">Tham gia phòng P2P</h2>
            <button
              type="button"
              class="access-close"
              aria-label="Đóng"
              :disabled="joining"
              @click="requestClose"
            >
              <X class="h-4 w-4" aria-hidden="true" />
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
                  :aria-invalid="Boolean(codeError || error)"
                  :aria-describedby="codeError || error ? 'join-code-error' : undefined"
                  @input="
                    codeError = null;
                    emit('clear-error');
                  "
                  @paste="handleInputPaste"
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
              <p
                v-if="codeError || error"
                id="join-code-error"
                role="alert"
                class="text-xs text-[var(--danger-text)]"
              >
                {{ codeError || error }}
              </p>
            </div>

            <div class="join-field">
              <label class="join-label" for="join-space-name">
                Tên tệp / Team Space
                <span class="text-[11.5px] font-normal text-[var(--text-secondary)]">
                  (tuỳ chọn)
                </span>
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
                ref="displayNameInputRef"
                v-model="joinDisplayName"
                class="join-name-input"
                type="text"
                :disabled="joining"
                :aria-invalid="Boolean(nameError)"
                :aria-describedby="nameError ? 'join-name-error' : undefined"
                placeholder="Nhập tên hiển thị..."
                @input="nameError = null"
              />
              <p
                v-if="nameError"
                id="join-name-error"
                role="alert"
                class="text-xs text-[var(--danger-text)]"
              >
                {{ nameError }}
              </p>
            </div>
          </div>

          <div class="join-foot">
            <button type="button" class="join-btn-cancel" :disabled="joining" @click="requestClose">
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
  </Teleport>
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
