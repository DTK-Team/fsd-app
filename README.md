# DrawTeam (FSD)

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

## Giấy phép

Apache 2.0 — xem chi tiết tại [`LICENSE`](./LICENSE).
