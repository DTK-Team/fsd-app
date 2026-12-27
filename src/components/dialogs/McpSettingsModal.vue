<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { AlertTriangle, Check, Copy, Terminal, X } from "lucide-vue-next";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter, McpServerInfo } from "../../adapters/backendAdapter";

type ClientTabId = "claude-desktop" | "claude-code" | "cursor" | "antigravity" | "generic";
type ScopeMode = "all" | "active";

interface ClientTabMeta {
  id: ClientTabId;
  label: string;
  targetPath: (platform: McpServerInfo["platform"]) => string;
  isCli?: boolean;
}

const CLIENT_TABS: readonly ClientTabMeta[] = [
  {
    id: "claude-desktop",
    label: "Claude Desktop",
    targetPath: (platform) =>
      platform === "windows"
        ? "%APPDATA%\\Claude\\claude_desktop_config.json"
        : platform === "linux"
          ? "~/.config/Claude/claude_desktop_config.json"
          : "~/Library/Application Support/Claude/claude_desktop_config.json",
  },
  {
    id: "claude-code",
    label: "Claude Code",
    targetPath: () => "Terminal",
    isCli: true,
  },
  {
    id: "cursor",
    label: "Cursor",
    targetPath: () => "~/.cursor/mcp.json",
  },
  {
    id: "antigravity",
    label: "Antigravity",
    targetPath: () => "~/.gemini/config/mcp_config.json",
  },
  {
    id: "generic",
    label: "JSON",
    targetPath: () => "mcpServers",
  },
];

const BUILD_COMMAND = "cargo build --manifest-path src-tauri/Cargo.toml --bin fsd-mcp";

const props = defineProps<{
  open: boolean;
  adapter: BackendAdapter;
  activeBoard?: BoardMeta | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const loadError = ref<string | null>(null);
const serverInfo = ref<McpServerInfo | null>(null);
const activeTab = ref<ClientTabId>("claude-desktop");
const scopeMode = ref<ScopeMode>("all");
const copiedKey = ref<string | null>(null);
const closeBtnRef = ref<HTMLButtonElement | null>(null);
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const isMockMode = computed(() => props.adapter.mode === "mock");

const statusMeta = computed(() => {
  if (isMockMode.value) {
    return {
      label: "Web preview",
      dotClass: "bg-[var(--text-secondary)]/60",
      pillClass:
        "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]",
    };
  }
  if (serverInfo.value?.bridgeActive) {
    return {
      label: "Live",
      dotClass: "bg-[var(--success)]",
      pillClass: "border-[var(--success)]/30 bg-[var(--success-soft)] text-[var(--success-text)]",
    };
  }
  return {
    label: "Standalone",
    dotClass: "bg-[var(--warning)]",
    pillClass: "border-[var(--warning)]/30 bg-[var(--warning-soft)] text-[var(--warning-text)]",
  };
});

const effectivePlatform = computed<McpServerInfo["platform"]>(() => {
  if (serverInfo.value) return serverInfo.value.platform;
  if (typeof navigator !== "undefined") {
    const ua = navigator.platform || navigator.userAgent;
    if (/Win/i.test(ua)) return "windows";
    if (/Linux/i.test(ua)) return "linux";
  }
  return "macos";
});

const effectiveBinaryPath = computed(
  () =>
    serverInfo.value?.binaryPath ||
    (effectivePlatform.value === "windows"
      ? "C:\\path\\to\\fsd-mcp.exe"
      : "/path/to/src-tauri/target/debug/fsd-mcp")
);

const effectiveDataRoot = computed(
  () =>
    serverInfo.value?.dataRoot ||
    (effectivePlatform.value === "windows"
      ? "%APPDATA%\\com.drawteam.fsd"
      : effectivePlatform.value === "linux"
        ? "~/.local/share/com.drawteam.fsd"
        : "~/Library/Application Support/com.drawteam.fsd")
);

const cliArgs = computed<string[]>(() => {
  const args = ["--data-root", effectiveDataRoot.value];
  if (scopeMode.value === "active" && props.activeBoard?.id) {
    args.push("--board-id", props.activeBoard.id);
  }
  return args;
});

function quoteShellArg(arg: string, isWindows: boolean): string {
  if (!/[\s"'\\$`]/.test(arg)) return arg;
  if (isWindows) return `"${arg.replace(/"/g, '\\"')}"`;
  return `'${arg.replace(/'/g, "'\\''")}'`;
}

const currentTabMeta = computed(
  () => CLIENT_TABS.find((t) => t.id === activeTab.value) ?? CLIENT_TABS[0]
);

const configTargetPath = computed(() => currentTabMeta.value.targetPath(effectivePlatform.value));

const snippetText = computed(() => {
  if (activeTab.value === "claude-code") {
    const isWin = effectivePlatform.value === "windows";
    const parts = [
      quoteShellArg(effectiveBinaryPath.value, isWin),
      ...cliArgs.value.map((a) => quoteShellArg(a, isWin)),
    ];
    return `claude mcp add fsd -- ${parts.join(" ")}`;
  }

  const serverEntry: Record<string, unknown> = {
    command: effectiveBinaryPath.value,
    args: cliArgs.value,
  };
  if (activeTab.value === "antigravity") {
    serverEntry.disabled = false;
  }

  return JSON.stringify({ mcpServers: { fsd: serverEntry } }, null, 2);
});

async function fetchInfo(): Promise<void> {
  if (!props.adapter.getMcpServerInfo) return;
  loadError.value = null;
  try {
    serverInfo.value = await props.adapter.getMcpServerInfo();
  } catch (err: unknown) {
    loadError.value = err instanceof Error ? err.message : "Could not load MCP bridge status.";
  }
}

function selectScope(next: ScopeMode): void {
  if (next === "active" && !props.activeBoard) return;
  scopeMode.value = next;
}

function handleTabKeydown(event: KeyboardEvent, index: number): void {
  if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
  event.preventDefault();
  const dir = event.key === "ArrowRight" ? 1 : -1;
  const nextIndex = (index + dir + CLIENT_TABS.length) % CLIENT_TABS.length;
  activeTab.value = CLIENT_TABS[nextIndex].id;
}

async function copyText(key: string, value: string): Promise<void> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(value);
    } else {
      const textarea = document.createElement("textarea");
      textarea.value = value;
      textarea.style.position = "fixed";
      textarea.style.opacity = "0";
      document.body.appendChild(textarea);
      textarea.select();
      document.execCommand("copy");
      document.body.removeChild(textarea);
    }
    copiedKey.value = key;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copiedKey.value = null;
    }, 1800);
  } catch {
    // Ignore when clipboard permission is unavailable.
  }
}

function handleGlobalKeydown(e: KeyboardEvent): void {
  if (!props.open || e.key !== "Escape") return;
  e.preventDefault();
  e.stopPropagation();
  emit("close");
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return;
    copiedKey.value = null;
    if (!props.activeBoard && scopeMode.value === "active") {
      scopeMode.value = "all";
    }
    void fetchInfo();
    requestAnimationFrame(() => closeBtnRef.value?.focus());
  }
);

watch(
  () => props.activeBoard?.id,
  (id) => {
    if (!id && scopeMode.value === "active") {
      scopeMode.value = "all";
    }
  }
);

onMounted(() => window.addEventListener("keydown", handleGlobalKeydown, true));
onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalKeydown, true);
  if (copyTimer) clearTimeout(copyTimer);
});
</script>

<template>
  <Teleport to="body">
    <Transition name="fsd-modal">
      <div
        v-if="open"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[2px]"
        @click.self="emit('close')"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="mcp-modal-title"
          class="fsd-modal-panel flex w-full max-w-[580px] flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_24px_64px_-16px_rgba(9,9,11,0.28),0_4px_16px_-4px_rgba(9,9,11,0.08)] dark:shadow-[0_24px_64px_-16px_rgba(0,0,0,0.72)]"
        >
          <!-- Header -->
          <div class="flex items-center justify-between gap-3 px-5 pt-4 pb-3.5">
            <div class="flex min-w-0 items-center gap-2.5">
              <h2
                id="mcp-modal-title"
                class="text-[15px] leading-6 font-semibold tracking-[-0.015em]"
              >
                MCP Server
              </h2>
              <span
                class="inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium leading-none"
                :class="statusMeta.pillClass"
              >
                <span
                  class="h-1.5 w-1.5 rounded-full"
                  :class="[
                    statusMeta.dotClass,
                    serverInfo?.bridgeActive ? 'animate-pulse motion-reduce:animate-none' : '',
                  ]"
                  aria-hidden="true"
                />
                {{ statusMeta.label }}
              </span>
            </div>

            <button
              ref="closeBtnRef"
              type="button"
              aria-label="Close"
              class="-mr-1 inline-flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
              @click="emit('close')"
            >
              <X class="h-4 w-4" />
            </button>
          </div>

          <!-- Body -->
          <div class="space-y-3.5 px-5 pb-4">
            <div
              v-if="loadError"
              role="alert"
              class="flex items-center gap-2 rounded-lg border border-[var(--danger)]/25 bg-[var(--danger-soft)] px-3 py-2 text-[12px] text-[var(--danger-text)]"
            >
              <AlertTriangle class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
              <span class="truncate">{{ loadError }}</span>
            </div>

            <!-- Client tabs + config block -->
            <div
              class="overflow-hidden rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/70"
            >
              <div
                role="tablist"
                aria-label="AI client"
                class="flex items-center gap-0.5 overflow-x-auto border-b border-[var(--border-default)] bg-[var(--bg-app)]/75 px-2 pt-1.5"
              >
                <button
                  v-for="(tab, idx) in CLIENT_TABS"
                  :key="tab.id"
                  type="button"
                  role="tab"
                  :aria-selected="activeTab === tab.id"
                  :tabindex="activeTab === tab.id ? 0 : -1"
                  class="relative shrink-0 cursor-pointer whitespace-nowrap rounded-t-md px-2.5 pt-1 pb-2 text-[12px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent-primary)]"
                  :class="
                    activeTab === tab.id
                      ? 'text-[var(--text-primary)]'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  "
                  @click="activeTab = tab.id"
                  @keydown="handleTabKeydown($event, idx)"
                >
                  {{ tab.label }}
                  <span
                    v-if="activeTab === tab.id"
                    class="absolute inset-x-1.5 bottom-0 h-[2px] rounded-full bg-[var(--accent-primary)]"
                    aria-hidden="true"
                  />
                </button>
              </div>

              <div
                class="flex items-center justify-between gap-2 border-b border-[var(--border-default)]/70 px-3.5 py-2"
              >
                <div
                  class="flex min-w-0 items-center gap-1.5 text-[11px] text-[var(--text-secondary)]"
                >
                  <Terminal
                    v-if="currentTabMeta.isCli"
                    class="h-3.5 w-3.5 shrink-0"
                    aria-hidden="true"
                  />
                  <code class="truncate font-mono" :title="configTargetPath">
                    {{ configTargetPath }}
                  </code>
                </div>

                <button
                  type="button"
                  class="inline-flex h-6.5 shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-2 text-[11.5px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
                  :class="
                    copiedKey === 'snippet'
                      ? 'border-[var(--success)]/35 bg-[var(--success-soft)] text-[var(--success-text)]'
                      : 'border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-primary)] hover:border-[var(--border-strong)]'
                  "
                  @click="copyText('snippet', snippetText)"
                >
                  <Check v-if="copiedKey === 'snippet'" class="h-3 w-3" aria-hidden="true" />
                  <Copy v-else class="h-3 w-3 text-[var(--text-secondary)]" aria-hidden="true" />
                  <span>{{ copiedKey === "snippet" ? "Copied" : "Copy" }}</span>
                </button>
              </div>

              <pre
                class="overflow-x-auto px-3.5 py-3 font-mono text-[11.5px] leading-[1.6] whitespace-pre text-[var(--text-primary)] select-all"
              ><code>{{ snippetText }}</code></pre>
            </div>

            <!-- Compact scope row (only shown when a board is open) -->
            <div v-if="activeBoard" class="flex items-center justify-between gap-3 pt-0.5">
              <span class="truncate text-[12px] text-[var(--text-secondary)]">
                Scope
                <span v-if="scopeMode === 'active'" class="text-[var(--text-primary)]">
                  · {{ activeBoard.title }}
                </span>
              </span>

              <div
                role="radiogroup"
                aria-label="MCP scope"
                class="inline-flex shrink-0 items-center rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5"
              >
                <button
                  type="button"
                  role="radio"
                  :aria-checked="scopeMode === 'all'"
                  class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
                  :class="
                    scopeMode === 'all'
                      ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  "
                  @click="selectScope('all')"
                >
                  All boards
                </button>
                <button
                  type="button"
                  role="radio"
                  :aria-checked="scopeMode === 'active'"
                  class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
                  :class="
                    scopeMode === 'active'
                      ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  "
                  @click="selectScope('active')"
                >
                  Current board
                </button>
              </div>
            </div>

            <!-- Binary missing notice (only when missing) -->
            <div
              v-if="serverInfo && !serverInfo.binaryExists"
              class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-[11.5px] text-[var(--warning-text)]"
            >
              <span class="inline-flex items-center gap-1.5">
                <AlertTriangle class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span><code class="font-mono font-semibold">fsd-mcp</code> binary not built.</span>
              </span>
              <button
                type="button"
                class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-md border border-[var(--warning)]/35 bg-[var(--bg-app)]/80 px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--warning-text)] transition hover:bg-[var(--bg-app)]"
                @click="copyText('build', BUILD_COMMAND)"
              >
                <Check v-if="copiedKey === 'build'" class="h-3 w-3" aria-hidden="true" />
                <Copy v-else class="h-3 w-3" aria-hidden="true" />
                <span>{{ copiedKey === "build" ? "Copied" : "Copy build cmd" }}</span>
              </button>
            </div>
          </div>

          <!-- Minimal Footer -->
          <div
            class="flex items-center justify-end border-t border-[var(--border-default)] bg-[var(--bg-surface)]/45 px-5 py-2.5"
          >
            <button
              type="button"
              class="inline-flex h-7.5 shrink-0 cursor-pointer items-center justify-center rounded-lg bg-[var(--primary)] px-3.5 text-[12px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] focus-visible:ring-offset-1"
              @click="emit('close')"
            >
              Done
            </button>
          </div>

          <span class="sr-only" aria-live="polite">
            {{ copiedKey ? "Copied to clipboard" : "" }}
          </span>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.fsd-modal-enter-active,
.fsd-modal-leave-active {
  transition: opacity 140ms ease;
}

.fsd-modal-enter-active .fsd-modal-panel,
.fsd-modal-leave-active .fsd-modal-panel {
  transition:
    transform 160ms cubic-bezier(0.22, 1, 0.36, 1),
    opacity 140ms ease;
}

.fsd-modal-enter-from,
.fsd-modal-leave-to {
  opacity: 0;
}

.fsd-modal-enter-from .fsd-modal-panel,
.fsd-modal-leave-to .fsd-modal-panel {
  opacity: 0;
  transform: translateY(5px) scale(0.985);
}

@media (prefers-reduced-motion: reduce) {
  .fsd-modal-enter-active,
  .fsd-modal-leave-active,
  .fsd-modal-enter-active .fsd-modal-panel,
  .fsd-modal-leave-active .fsd-modal-panel {
    transition: none;
  }
}
</style>
