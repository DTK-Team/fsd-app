import test from "node:test";
import assert from "node:assert/strict";
import { effectScope } from "vue";
import type { BackendAdapter } from "../src/adapters/backendAdapter";
import { provideImageAssets } from "../src/composables/useImageAssets";

test("useImageAssets: tự tải lại khi asset-ready đến trong lúc readAsset lần đầu đang chờ", async () => {
  const prevURL = globalThis.URL;
  const prevImage = globalThis.Image;
  (globalThis as unknown as { URL: unknown }).URL = {
    createObjectURL: () => "blob:test-image",
    revokeObjectURL: () => {},
  };
  (globalThis as unknown as { Image: unknown }).Image = class FakeImage {
    src = "";
    async decode() {}
  };

  try {
    let readyListener: ((hash: string) => void) | null = null;
    let readCalls = 0;
    let resolveFirstRead: ((val: Uint8Array | null) => void) | null = null;
    const hash = "a".repeat(64);
    const assetRef = `assets/${hash}.png`;

    const adapter = {
      mode: "tauri",
      async readAsset() {
        readCalls += 1;
        if (readCalls === 1) {
          return new Promise<Uint8Array | null>((resolve) => {
            resolveFirstRead = resolve;
          });
        }
        return new Uint8Array([137, 80, 78, 71]);
      },
      async subscribeAssetReady(_boardId: string, listener: (h: string) => void) {
        readyListener = listener;
        return () => {};
      },
    } as unknown as BackendAdapter;

    const scope = effectScope();
    let assets!: ReturnType<typeof provideImageAssets>;
    scope.run(() => {
      assets = provideImageAssets(adapter, "board-1");
    });

    assert.equal(assets.get(assetRef), null);
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(readCalls, 1);

    // Sự kiện P2P asset-ready đến trước khi lệnh readAsset lần 1 kịp resolve.
    readyListener!(hash);
    resolveFirstRead!(null);
    await new Promise((r) => setTimeout(r, 20));

    assert.equal(readCalls, 2);
    assert.notEqual(assets.get(assetRef), null);
    scope.stop();
  } finally {
    (globalThis as unknown as { URL: unknown }).URL = prevURL;
    (globalThis as unknown as { Image: unknown }).Image = prevImage;
  }
});

test("useImageAssets: chờ subscribeAssetReady xong trước khi gọi readAsset để không rơi sự kiện", async () => {
  const prevURL = globalThis.URL;
  const prevImage = globalThis.Image;
  (globalThis as unknown as { URL: unknown }).URL = {
    createObjectURL: () => "blob:test-image-2",
    revokeObjectURL: () => {},
  };
  (globalThis as unknown as { Image: unknown }).Image = class FakeImage {
    src = "";
    async decode() {}
  };

  try {
    let readyListener: ((hash: string) => void) | null = null;
    let readCalls = 0;
    const hash = "b".repeat(64);
    const assetRef = `assets/${hash}.png`;

    const adapter = {
      mode: "tauri",
      async readAsset() {
        readCalls += 1;
        if (readCalls === 1) {
          setTimeout(() => {
            readyListener?.(hash);
          }, 5);
          return null;
        }
        return new Uint8Array([137, 80, 78, 71]);
      },
      async subscribeAssetReady(_boardId: string, listener: (h: string) => void) {
        await new Promise((r) => setTimeout(r, 15));
        readyListener = listener;
        return () => {};
      },
    } as unknown as BackendAdapter;

    const scope = effectScope();
    let assets!: ReturnType<typeof provideImageAssets>;
    scope.run(() => {
      assets = provideImageAssets(adapter, "board-1");
    });

    assert.equal(assets.get(assetRef), null);
    await new Promise((r) => setTimeout(r, 50));

    assert.equal(readCalls, 2);
    assert.notEqual(assets.get(assetRef), null);
    scope.stop();
  } finally {
    (globalThis as unknown as { URL: unknown }).URL = prevURL;
    (globalThis as unknown as { Image: unknown }).Image = prevImage;
  }
});
