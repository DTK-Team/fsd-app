import { inject, onScopeDispose, provide, shallowReactive, type InjectionKey } from "vue";
import type { BackendAdapter, Unsubscribe } from "../adapters/backendAdapter";
import { imageMimeOf } from "../lib/canvas/imageFile";

interface ImageAssets {
  /** Ảnh đã nạp; `null` khi đang nạp hoặc máy này không có tệp. Đọc trong computed để tự vẽ lại. */
  get: (assetRef: string) => HTMLImageElement | null;
  /** Lưu tệp vào board, trả về `assetRef` để gán cho khối. */
  add: (file: File, extension: string) => Promise<string>;
}

const IMAGE_ASSETS: InjectionKey<ImageAssets> = Symbol("image-assets");

export function provideImageAssets(adapter: BackendAdapter, boardId: string): ImageAssets {
  const images = shallowReactive(new Map<string, HTMLImageElement | null>());
  const inFlight = new Set<string>();
  const retryQueued = new Set<string>();
  let disposed = false;
  let unsubscribeAssetReady: Unsubscribe | null = null;

  const readySubscription = adapter.subscribeAssetReady
    ? adapter
        .subscribeAssetReady(boardId, (hash) => {
          if (disposed || !hash) return;
          for (const [assetRef, loaded] of images.entries()) {
            if (loaded === null && assetRef.includes(hash)) {
              void load(assetRef);
            }
          }
        })
        .then((unsub) => {
          if (disposed) unsub();
          else unsubscribeAssetReady = unsub;
        })
        .catch(() => {})
    : Promise.resolve();

  async function load(assetRef: string) {
    if (inFlight.has(assetRef)) {
      retryQueued.add(assetRef);
      return;
    }
    inFlight.add(assetRef);
    try {
      await readySubscription;
      if (disposed) return;
      const bytes = await adapter.readAsset(boardId, assetRef);
      if (!bytes || disposed) return;
      const url = URL.createObjectURL(
        new Blob([new Uint8Array(bytes)], { type: imageMimeOf(assetRef) })
      );
      const image = new Image();
      image.src = url;
      await image.decode();
      URL.revokeObjectURL(url);
      if (!disposed) {
        images.set(assetRef, image);
      }
    } catch (error) {
      console.warn("[image] không đọc được ảnh", assetRef, error);
    } finally {
      inFlight.delete(assetRef);
      if (retryQueued.delete(assetRef) && !disposed && images.get(assetRef) === null) {
        void load(assetRef);
      }
    }
  }

  onScopeDispose(() => {
    disposed = true;
    unsubscribeAssetReady?.();
    unsubscribeAssetReady = null;
  });

  const assets: ImageAssets = {
    get(assetRef) {
      const known = images.get(assetRef);
      if (known !== undefined) return known;
      // Đánh dấu "đang nạp" ngoài lượt tính hiện tại để computed không tự sửa dữ liệu nó đọc.
      queueMicrotask(() => {
        if (disposed || images.has(assetRef)) return;
        images.set(assetRef, null);
        void load(assetRef);
      });
      return null;
    },
    async add(file, extension) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      return adapter.addAsset(boardId, bytes, extension);
    },
  };
  provide(IMAGE_ASSETS, assets);
  return assets;
}

export function useImageAssets(): ImageAssets | null {
  return inject(IMAGE_ASSETS, null);
}
