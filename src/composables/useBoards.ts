import { ref } from "vue";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";

export function useBoards(adapter: BackendAdapter) {
  const soloBoards = ref<BoardMeta[]>([]);
  const loading = ref(false);
  const error = ref<string | null>(null);

  async function loadBoards(): Promise<void> {
    loading.value = true;
    error.value = null;
    try {
      soloBoards.value = await adapter.listBoards();
    } catch (err: unknown) {
      error.value = err instanceof Error ? err.message : "Không thể tải danh sách trang.";
    } finally {
      loading.value = false;
    }
  }

  return {
    soloBoards,
    loading,
    error,
    loadBoards,
  };
}
