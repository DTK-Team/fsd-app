import { computed, ref } from "vue";

export type ThemeMode = "light" | "dark";

const THEME_STORAGE_KEY = "fsd.theme";

function readInitialTheme(): ThemeMode {
  try {
    const stored = localStorage.getItem(THEME_STORAGE_KEY);
    if (stored === "dark" || stored === "light") return stored;
  } catch {
    // Bỏ qua khi storage bị chặn.
  }
  if (typeof document !== "undefined" && document.documentElement.classList.contains("dark")) {
    return "dark";
  }
  return "light";
}

function applyThemeToDom(mode: ThemeMode): void {
  if (typeof document === "undefined") return;
  document.documentElement.classList.toggle("dark", mode === "dark");
}

const theme = ref<ThemeMode>(readInitialTheme());
applyThemeToDom(theme.value);

function setTheme(next: ThemeMode): void {
  theme.value = next;
  applyThemeToDom(next);
  try {
    localStorage.setItem(THEME_STORAGE_KEY, next);
  } catch {
    // Bỏ qua khi storage bị chặn.
  }
}

function toggleTheme(): void {
  setTheme(theme.value === "dark" ? "light" : "dark");
}

const isDark = computed(() => theme.value === "dark");

export function useTheme() {
  return {
    theme,
    isDark,
    setTheme,
    toggleTheme,
  };
}
