# Plan: Auto-updater (FSD-20/21 — chỉ tính năng auto update)

## Scope & Files
- `src-tauri/Cargo.toml`: thêm `tauri-plugin-updater = "2"`.
- `src-tauri/src/lib.rs`: đăng ký plugin trong `run()`.
- `src-tauri/tauri.conf.json`: khối `plugins.updater` (endpoint GitHub Releases + pubkey minisign placeholder).
- `src-tauri/capabilities/default.json`: thêm `updater:default`.
- `package.json` + `src/composables/useUpdater.ts` (mới): check/download/install qua `@tauri-apps/plugin-updater`, toast qua `src/lib/notify.ts`.
- `src/App.vue`: gọi check update khi `hasTauriRuntime`.
- `README.md`: mục ngắn hướng dẫn tạo keys minisign + endpoint.

## TODO
- [x] G1: Rust — Cargo.toml, lib.rs, tauri.conf.json, capabilities
- [x] G2: Frontend — cài `@tauri-apps/plugin-updater`, tạo `useUpdater.ts`
- [x] G3: App.vue — khởi động check update (Tauri runtime only)
- [x] G4: README — hướng dẫn minisign key + GitHub Releases endpoint
- [x] G5: Kiểm chứng — `cargo check`, `npm run build`

<!-- NEXT_SECTION -->
