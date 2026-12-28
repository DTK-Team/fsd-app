import { inject, provide, shallowReactive, type InjectionKey } from "vue";
import type { BackendAdapter } from "../adapters/backendAdapter";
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

  async function load(assetRef: string) {
    try {
      const bytes = await adapter.readAsset(boardId, assetRef);
      if (!bytes) return;
      const url = URL.createObjectURL(
        new Blob([new Uint8Array(bytes)], { type: imageMimeOf(assetRef) })
      );
      const image = new Image();
      image.src = url;
      await image.decode();
      URL.revokeObjectURL(url);
      images.set(assetRef, image);
    } catch (error) {
      console.warn("[image] không đọc được ảnh", assetRef, error);
    }
  }

  const assets: ImageAssets = {
    get(assetRef) {
      const known = images.get(assetRef);
      if (known !== undefined) return known;
      // Đánh dấu "đang nạp" ngoài lượt tính hiện tại để computed không tự sửa dữ liệu nó đọc.
      queueMicrotask(() => {
        if (images.has(assetRef)) return;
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
