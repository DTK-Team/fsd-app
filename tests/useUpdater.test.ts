import test from "node:test";
import assert from "node:assert/strict";
import type { DownloadEvent, Update } from "@tauri-apps/plugin-updater";
import { useUpdater } from "../src/composables/useUpdater";

class FakePrivateUpdate {
  #rid: number;
  version: string;
  installedRid: number | null = null;

  constructor(rid: number, version: string) {
    this.#rid = rid;
    this.version = version;
  }

  async downloadAndInstall(onEvent?: (event: DownloadEvent) => void): Promise<void> {
    // Truy cập JS private field sẽ ném TypeError nếu instance bị bọc trong Vue reactive Proxy.
    this.installedRid = this.#rid;
    onEvent?.({ event: "Started", data: { contentLength: 2048 } });
    onEvent?.({ event: "Progress", data: { chunkLength: 1024 } });
    onEvent?.({ event: "Progress", data: { chunkLength: 1024 } });
    onEvent?.({ event: "Finished" });
  }
}

test("useUpdater: giữ nguyên instance Update dùng private field (không bọc Vue Proxy)", async () => {
  const fake = new FakePrivateUpdate(42, "0.1.2");
  const updater = useUpdater({
    isTauriRuntime: () => true,
    checkFn: async () => fake as unknown as Update,
  });

  const found = await updater.checkForUpdate();
  assert.equal(found?.version, "0.1.2");
  assert.equal(updater.availableVersion.value, "0.1.2");
  assert.strictEqual(updater.pendingUpdate.value, fake as unknown as Update);

  const ok = await updater.installUpdate();
  assert.equal(ok, true);
  assert.equal(updater.lastError.value, null);
  assert.equal(fake.installedRid, 42);
  assert.equal(updater.downloadedBytes.value, 2048);
  assert.equal(updater.contentLength.value, 2048);
  assert.equal(updater.pendingUpdate.value, null);
});
