# FSD

Local-first & P2P collaborative wireframe desktop application built with Tauri, Vue 3, TypeScript, and Rust.

## Yêu cầu môi trường

- **Node.js** (>= 20) & **npm**
- **Rust** (`rustc` & `cargo` via `rustup`)
- **macOS Apple Silicon** (`aarch64-apple-darwin`) hoặc **Windows** (`x86_64-pc-windows-msvc` / WebView2)

## Khởi chạy local

```bash
npm install
npm run tauri dev
```

## Kiểm tra lint, test & build

```bash
npm run lint
npm run format:check
npm test
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Auto-updater (Tauri Updater + minisign)

App tự kiểm tra bản mới trên GitHub Releases khi khởi động (chỉ trong bản đóng gói Tauri).

1. Tạo cặp khóa minisign (miễn phí): `npx @tauri-apps/cli signer generate -w keys/fsd-updater.key` — giữ khóa riêng tư an toàn, chỉ công bố **public key**.
2. Điền public key vào `pubkey` và URL endpoint GitHub Releases (`latest.json`) vào `endpoints` trong [`src-tauri/tauri.conf.json`](./src-tauri/tauri.conf.json).
3. Workflow release (GitHub Actions) phải tạo `latest.json` + artifact chữ ký và đính kèm vào Release — xem ticket FSD-20/FSD-21 (CI/CD).

> Người dùng thử nghiệm chưa có Code Signing: làm theo hướng dẫn 2 bước mở app trong README (SmartScreen / Gatekeeper) — xem ticket FSD-21.

## Giấy phép

Apache 2.0 — xem chi tiết tại [`LICENSE`](./LICENSE).
