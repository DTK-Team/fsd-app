# DrawTeam (FSD) — Full AI Project Context Pack

> **Snapshot Date:** 2026-12-18
> **Git Commit:** `fa20bfa`
> **Purpose:** Single-file, AI-ready context pack containing all project rules, coding standards, glossary, ADRs, Linear specifications, backlog status, data contracts, current code, and QA test cases.

## Table of Contents

1. [Project Overview & MVP v1 Scope](#1-project-overview--mvp-v1-scope)
2. [Engineering Rules, Coding Standards & Glossary](#2-engineering-rules-coding-standards--glossary)
3. [Architecture Decision Records (ADRs)](#3-architecture-decision-records-adrs)
4. [Product & Technical Specifications (Linear)](#4-product--technical-specifications-linear)
5. [Linear Backlog & Current Status](#5-linear-backlog--current-status)
6. [Repository Structure, Config & CI](#6-repository-structure-config--ci)
7. [Data Contract (Single Source of Truth)](#7-data-contract-single-source-of-truth)
8. [Current Implementation (Frontend & Rust Backend)](#8-current-implementation-frontend--rust-backend)
9. [QA & Test Cases](#9-qa--test-cases)

---

## 1. Project Overview & MVP v1 Scope

# AGENTS.md

## Project & MVP scope

- **FSD**: Local-first & P2P collaborative wireframe desktop app (**Tauri**: **Vue** frontend + **Rust** backend, Apache 2.0).
- **MVP v1 in-scope**:
  - 7 components only: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`.
  - Local-first storage (offline-capable, crash-safe), `.fsd` ZIP export/import (`manifest.json` with `schemaVersion`, `document.json`, `assets/`).
  - **Team Space** (a shared folder containing multiple `.fsd` files) + P2P Room/Mesh (`iroh`) + CRDT sync (`loro` with Shallow Snapshot and a GitHub-style Diff View for conflicts), `joinCode` auth/discovery, folder-level `Can view` / `Can edit` roles, cursor `< 100ms` / data `< 1s` / LAN `< 50ms`.
  - Vietnamese IME (`Telex` / `VNI`), Hybrid Undo/Redo + Snapshot history, PDF export, Dark Mode, Tauri Updater (`minisign`).
- **Out of scope for v1**: `select`, `checkbox`, `sidebar`, `table`, `line`, MCP server, mobile, Linux/macOS Intel, paid code signing. Target platforms: Windows & macOS Apple Silicon.

## Engineering & code quality

Apply pragmatic senior-engineer standards to every change:

1. **Scope first**: inspect relevant callers, types, tests, and configs before editing; fix shared root causes rather than patching symptoms.
2. **Simplest complete solution (YAGNI)**: omit unrequested features; reuse existing helpers, standard library, and installed dependencies before adding abstractions or new packages.
3. **Explicit clean code**: use precise names, single-purpose functions, shallow control flow with early returns, explicit error paths, and named constants instead of magic values; comment only non-obvious *why*.
4. **Rust & data integrity**: return typed `Result` errors and keep Tauri IPC commands thin; guard local-first persistence, `.fsd` ZIP/`schemaVersion` compatibility, CRDT merge invariants, and `Can view` write-blocking against crashes and race conditions.
5. **Vue & canvas UX**: keep components focused on UI and extract canvas/state logic into composables or stores; preserve Vietnamese IME (`Telex`/`VNI`) composition events and smooth rendering at `>= 200` elements.
6. **Verify before finishing**: add focused tests for non-trivial logic (CRDT conflict/merge, `.fsd` round-trip, permissions, crash safety) and run relevant checks (`cargo test`, `cargo clippy`, frontend lint/typecheck/tests when present); report any unverified checks explicitly.

## Agent skills

### Issue tracker

Issues live in Linear under team `FSD app` (`DRA`), project `FSD MVP (v1)`, managed via the `linear_linear` MCP tools. See `docs/agents/issue-tracker.md`.

### Triage labels

Canonical 5-role triage vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.

### Data Contract (Single Source of Truth)

Shared `.fsd` schemas and IPC contracts live in `schemas/` (`manifest.schema.json`, `document.schema.json`), `crates/fsd-contract/` (Rust `serde`), and `packages/contract/` (TypeScript types). Frontend and backend must import from these contracts instead of redefining duplicate types.

### Architecture & Tech Stack

- **Frontend**: `Vue 3 + Konva (vue-konva)`, `shadcn-vue`, `Tailwind CSS`, `BackendAdapter` (`TauriAdapter` / `MockAdapter`), `tauri-specta` type-safe IPC bindings.
- **Backend & Sync**: Rust (`Tauri v2`), `loro` (`LoroMap` + `LoroMovableList` + `Shallow Snapshot`), `iroh` (P2P QUIC + Dynamic Introducer), atomic file-based storage, `Export PDF` (selected, specific wireframes, or all).
- **Internal team specs**: Indexed in `docs/agents/issue-tracker.md`.

---

## 2. Engineering Rules, Coding Standards & Glossary

### Coding Standards (`CODING_STANDARDS.md`)

# Coding Standards — FSD

Tài liệu này quy định các luật bắt buộc để giữ code sạch, tường minh và tránh các lỗi thường gặp khi dùng AI hỗ trợ lập trình (vibe-code traps). Mọi PR/nhánh khi chạy `/code-review` đều được đối chiếu trực tiếp với các quy tắc dưới đây.

## 1. Rust (Tauri Backend)

- **Cấm `.unwrap()` / `.expect()` / `panic!()` ở code production**: chỉ được phép dùng trong `#[cfg(test)]`. Mọi hàm có thể lỗi phải trả về `Result<T, E>` với typed error rõ ràng và map thông báo dễ hiểu qua Tauri IPC.
- **Tauri commands phải mỏng**: hàm gắn `#[tauri::command]` chỉ nhận input, validate biên và gọi sang domain/service layer; không viết logic CRDT, P2P hay xử lý ZIP/file trực tiếp trong command.
- **Ghi file an toàn (Crash Safety)**: khi lưu dữ liệu local-first hoặc xuất `.fsd`, luôn ghi ra file tạm rồi `atomic rename`; không ghi đè trực tiếp lên file đang tồn tại để tránh hỏng dữ liệu nếu app crash giữa chừng.

## 2. Vue & TypeScript (Frontend)

- **Không nuốt lỗi**: cấm `catch {}` rỗng hoặc chỉ `console.log(err)` cho qua; mọi lỗi I/O, export/import `.fsd`, hoặc P2P phải cập nhật state lỗi / thông báo rõ cho người dùng hoặc xử lý fallback tường minh.
- **Không lách type**: không dùng `any`, `as unknown as ...`, hay `@ts-ignore`; mọi payload giao tiếp Tauri IPC và dữ liệu của 7 khối v1 (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`) phải có type/interface tường minh.
- **Tách logic khỏi UI**: giữ Vue SFC tập trung vào giao diện và binding; đưa logic canvas, pan/zoom, lịch sử Undo/Redo và đồng bộ P2P/CRDT vào `composables/` hoặc `stores/`.
- **Bảo toàn bộ gõ tiếng Việt (Telex / VNI)**: trên các khối nhập chữ (`text`, `button`, `input`, `navbar`), không cắt ngang hoặc reset input khi đang ở trạng thái IME composition (`compositionstart` → `compositionend`).

## 3. CRDT, P2P & Bảo mật phòng họp

- **Chặn ghi tuyệt đối với `Can view`**: kiểm tra quyền `Can edit` ở cả UI và tầng nhận/xử lý CRDT update; mọi mutation phát sinh từ hoặc gửi bởi peer `Can view` phải bị từ chối.
- **Không tự chế cơ chế merge**: không dùng timestamp máy cục bộ để tự resolve conflict; mọi đồng bộ trạng thái phải đi qua CRDT engine và có unit test deterministic cho trường hợp offline rồi reconnect / sửa trùng element.
- **Xác thực `joinCode`**: không cho phép đọc/ghi dữ liệu trang Team Space khi chưa xác thực `joinCode` hợp lệ.

## 4. Định dạng `.fsd` & Phạm vi MVP v1

- **Đồng bộ schema `.fsd`**: mọi thay đổi cấu trúc `manifest.json`, `document.json` hoặc thư mục `assets/` phải cập nhật `schemaVersion`, có kiểm tra tương thích khi mở file và kèm test round-trip (export ZIP → import khôi phục nguyên vẹn).
- **Giữ đúng scope v1**: không thêm component ngoài 7 khối v1 (`select`, `checkbox`, `sidebar`, `table`, `line`) và không đưa logic phụ thuộc server trung tâm vào luồng chạy chính.

## 5. Chống bẫy Vibe Code chung

- **Không để lại code giả / code chết**: không merge code mock cứng dữ liệu trong luồng production, biến/import thừa, hay `TODO` không gắn mã issue Linear (`DRA-...`).
- **Không thêm dependency tùy tiện**: ưu tiên stdlib và các package đã chốt trong repo trước khi cài thư viện mới.

### Domain Glossary (`GLOSSARY.md`)

# DrawTeam (FSD)

A local-first & P2P collaborative wireframe desktop application built with Tauri, Vue 3, Konva, Rust, and `loro` CRDT.

## Language

**ShapeNode**:
A single flat wireframe node rendered on the canvas, identified by a unique ID and typed by one of the seven v1 kinds (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).
_Avoid_: Element, widget, component, canvas item

**BoardMeta**:
The lightweight metadata of a board (`id`, `title`, `schemaVersion`, `appVersion`, `createdAt`, `updatedAt`), stored in `manifest.json` so the Home screen can list boards without parsing full documents.
_Avoid_: Manifest header, board info, file header

**BoardDocument**:
The persistent canvas state stored in `document.json`, containing flat **ShapeNode** entries and saved **DocumentSnapshot** history without duplicating **BoardMeta**.
_Avoid_: Document data, canvas file

**BoardSnapshot**:
The runtime IPC payload sent from Rust to Vue when opening a board, combining **BoardMeta**, **ShapeNode** list, and **DocumentSnapshot** list.
_Avoid_: Full state, board dump

**DocumentSnapshot**:
A point-in-time saved state entry inside **BoardDocument** used for version history and recovery.
_Avoid_: Save point, checkpoint

**BoardCommand**:
A discrete, durable state mutation sent from Vue to the Rust command dispatcher (`CreateShape`, `CommitTransform`, `UpdateProps`, `DeleteShapes`, `ReorderLayer`, `Group`, `Ungroup`).
_Avoid_: Action, event, mutation

**BoardDelta**:
The incremental state change (`added`, `updated`, `removedIds`) emitted from Rust to Vue during runtime sync from peers or external tools.
_Avoid_: Patch, diff

**EphemeralPayload**:
Transient peer presence state (`peerId`, `peerName`, `cursor`, `selectedIds`, `draggingGhost`) broadcast at runtime without being persisted to **BoardDocument**.
_Avoid_: Presence state, cursor event

**DraggingGhost**:
A lightweight transform preview (`id`, `x`, `y`, optional `width`, `height`, `rotation`) inside **EphemeralPayload** used to render peer drag previews over P2P before `CommitTransform` is committed.
_Avoid_: Ghost shape, preview node

**TeamSpace**:
A shared P2P folder containing multiple `.fsd` boards, discovered via a single `joinCode` with folder-level `Can view` / `Can edit` permissions (each `.fsd` board inside still maps to its own `LoroDoc`).
_Avoid_: Workspace room, shared drive

### Local Setup & Verification Commands (`README.md`)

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

### Issue Tracker & Triage Conventions (`docs/agents/issue-tracker.md` & `triage-labels.md`)

# Issue tracker: Linear

Issues and specs for this repo live in **Linear** under team **FSD app** (`DRA`), project **FSD MVP (v1)** (`https://linear.app/drawteam/project/fsd-mvp-v1-cc5724097c10`). Use the `linear_linear` MCP server tools for all operations.

## Conventions

- **Team & Project scope**: Always target team `DRA` (`FSD app`) and project `FSD MVP (v1)` unless the user specifies another project.
- **Create an issue**: Use `save_issue` with `team: "DRA"`, `project: "FSD MVP (v1)"`, `title`, `description`, and `labels`.
- **Read an issue**: Use `get_issue` (by issue ID like `DRA-12`) and `list_comments` to read comments.
- **List issues**: Use `list_issues` filtered by `team: "DRA"`, `project: "FSD MVP (v1)"`, and relevant `state` or `label`.
- **Make an issue a sub-issue of a parent**: Use `save_issue` with `parentId` set to the parent issue's ID.
- **Blocking**: Use Linear's native `blockedBy` / `blocks` relations via `save_issue`, or fall back to `Blocked by: DRA-<n>` at the top of the description when needed. A ticket is unblocked when all blockers are in a completed/canceled state.
- **Comment on an issue**: Use `save_comment` with `issueId` and `body`.
- **Apply / remove labels**: Use `save_issue` with updated `labels` (include existing labels you want to keep).
- **Close / complete**: Post a summary comment with `save_comment`, then update `state` via `save_issue` (e.g., `Done` or `Canceled`).

## When a skill says "publish to the issue tracker"

Create a Linear issue in team `DRA` (`FSD app`), project `FSD MVP (v1)` via `save_issue`.

## When a skill says "fetch the relevant ticket"

Read it with `get_issue` and `list_comments`.

## Canonical Project Docs (Internal Linear Workspace)

- **PRD**: https://linear.app/drawteam/document/fsd-mvp-prd-a5a05e42d634
- **HLD & Tech Stack**: https://linear.app/drawteam/document/fsd-high-level-design-hld-and-tech-stack-e002312a4c9b
- **UI/UX & Style Guide**: https://linear.app/drawteam/document/fsd-figma-uiux-thiet-ke-giao-dien-and-trai-nghiem-ec0ee5c1895e
- **User Flows, US/AC & RBAC**: https://linear.app/drawteam/document/fsd-user-flows-user-stories-and-acceptance-criteria-ma-tran-phan-quyen-d5870fe73841
- **Technical Constraints & Milestones**: https://linear.app/drawteam/document/fsd-rang-buoc-ky-thuat-api-ben-thu-3-and-milestone-ban-giao-00e317a8c20e
- **Gantt & Dependencies**: https://linear.app/drawteam/document/fsd-mvp-gantt-and-lo-trinh-phu-thuoc-1512-0301-6c28185c8528

# Triage Labels

The skills speak in terms of five canonical triage roles. This file maps those roles to the actual label strings used in this repo's issue tracker.

| Label in mattpocock/skills | Label in our tracker | Meaning                                  |
| -------------------------- | -------------------- | ---------------------------------------- |
| `needs-triage`             | `needs-triage`       | Maintainer needs to evaluate this issue  |
| `needs-info`               | `needs-info`         | Waiting on reporter for more information |
| `ready-for-agent`          | `ready-for-agent`    | Fully specified, ready for an AFK agent  |
| `ready-for-human`          | `ready-for-human`    | Requires human implementation            |
| `wontfix`                  | `wontfix`            | Will not be actioned                     |

When a skill mentions a role (e.g. "apply the AFK-ready triage label"), use the corresponding label string from this table.

Edit the "Label in our tracker" column to match whatever vocabulary you actually use.

---

## 3. Architecture Decision Records (ADRs)

### ADR-0001: Flat ShapeNode list with optional groupId (`docs/adr/0001-flat-shape-nodes-with-group-id.md`)

# Flat ShapeNode list with optional groupId instead of nested tree

All **ShapeNode** nodes—including `frame`—are stored in a single flat list inside **BoardDocument**, using an optional `groupId` string for grouping rather than nested `children` arrays.

- **Considered Options**: Nested `frame.children` tree structure; rejected because concurrent CRDT reparenting and nested tree moves in `loro` risk structural conflicts and complex merge resolution.
- **Consequences**: `zIndex` ordering and `groupId` membership are independent flat fields, making `ReorderLayer`, `Group`, and `Ungroup` commands CRDT-safe and straightforward to merge.

### ADR-0002: Split manifest.json and document.json (`docs/adr/0002-split-manifest-and-document-data-contract.md`)

# Split manifest.json (BoardMeta) and document.json inside .fsd archive

An `.fsd` file separates `manifest.json` (**BoardMeta**) from `document.json` (**BoardDocument**), and only merges them into **BoardSnapshot** in the Rust-to-Vue IPC layer when opening a board.

- **Considered Options**: Single monolithic JSON file containing both metadata and all `ShapeNode` entries; rejected because the Home screen needs to list many boards quickly without parsing potentially large node arrays or snapshot histories.
- **Consequences**: `manifest.json` is the single source of truth for `BoardMeta`, `document.json` never duplicates `id` or `title`, and `schemaVersion` validation can fail fast on `manifest.json` before reading `document.json`.

---

## 4. Product & Technical Specifications (Linear)

### 4.1. FSD - MVP PRD
Source: https://linear.app/drawteam/document/fsd-mvp-prd-a5a05e42d634

| Hạng mục | Thông tin |
| -- | -- |
| **Tên sản phẩm** | **FSD** (Collaborative Wireframe Desktop App) |
| **Loại sản phẩm** | Desktop App — Local-first & P2P (Tauri: Frontend Vue + Backend Rust) |
| **Quy mô đội ngũ** | 4 thành viên (Vue + Rust) |
| **Mục tiêu phát hành** | Đưa vào vận hành thực tế, phát hành mã nguồn mở (**Apache 2.0**), tái sử dụng cho các dự án sau |
| **Thời hạn hoàn thành MVP** | Trước ngày **04/01/2027** |
| **Người duyệt nghiệm thu** | Cả 4 thành viên cùng duyệt (4/4 Approve) |

---

## 1. Bối cảnh & Tuyên bố vấn đề (Problem Statement)

### 1.1. Hiện trạng (As-Is)

Nhóm phát triển và người dùng mục tiêu hiện đang sử dụng **Figma** và **MockFlow** để thiết kế wireframe:

* **Figma**: Chi phí bản quyền cao và giao diện/tính năng quá phức tạp so với nhu cầu dựng khung wireframe nhanh.
* **MockFlow**: Có gói miễn phí nhưng ứng dụng nặng, giật lag; đồng thời gói miễn phí **không hỗ trợ nhiều người cùng chỉnh sửa đồng thời**.

### 1.2. Tuyên bố vấn đề

Người dùng thiếu một công cụ dựng wireframe **nhẹ, miễn phí/mã nguồn mở, hoạt động mượt ngay cả khi offline** và cho phép **nhiều người cùng chỉnh sửa realtime** mà không bị giới hạn bởi tài khoản trả phí hay phụ thuộc server trung tâm.

### 1.3. Hậu quả nếu không giải quyết

* Mất nhiều thời gian dựng khung giao diện trên các công cụ chậm chạp (như MockFlow).
* Không thể cùng đồng đội chỉnh sửa trực tiếp trên cùng một trang để chốt ý tưởng kịp thời nếu chỉ dùng gói miễn phí.

---

## 2. Người dùng mục tiêu & Các bên liên quan (Target Users & Stakeholders)

### 2.1. Người dùng mục tiêu (Target Users)

* **Nhóm chính**: **Sinh viên IT và Designer**.
* **Bối cảnh sử dụng (2 chế độ song song)**:
  1. **Vẽ cá nhân (Solo / Local-first)**: Phác thảo nhanh ý tưởng mọi lúc, kể cả khi không có kết nối Internet.
  2. **Vẽ cộng tác nhóm (Team Space)**: Ngồi họp từ xa hoặc tại chỗ để cùng kéo thả, chỉnh sửa và chốt màn hình trực tiếp với đồng đội.

### 2.2. Các bên liên quan (Stakeholder Register tóm tắt)

| Nhóm bên liên quan | Vai trò | Mức độ ảnh hưởng / Quan tâm | Mối bận tâm chính |
| -- | -- | -- | -- |
| **Đội ngũ phát triển (4 người)** | Chủ sản phẩm, Dev (Vue/Rust), Người nghiệm thu | Cao / Cao | Hoàn thành đúng hạn 04/01/2027; xử lý ổn định P2P & CRDT; không bị phình phạm vi (scope creep). |
| **Sinh viên IT / Designer (Nhóm 10 người thử nghiệm)** | Người dùng cuối trực tiếp (MVP Beta) | Cao / Cao | Cài đặt dễ, gõ tiếng Việt mượt, kéo thả không cần hướng dẫn, cộng tác không lag/mất dữ liệu. |
| **Cộng đồng Open-source** | Người dùng & người đóng góp tương lai | Trung bình / Trung bình | Giấy phép rõ ràng (Apache 2.0), dễ cài đặt/cập nhật, mã nguồn sạch để mở rộng. |

---

## 3. Mục tiêu & Chỉ số thành công (Goals & Success Metrics)

### 3.1. Giả thuyết cốt lõi (Core Hypothesis)

> *“Một nhóm người dùng có thể cùng vẽ wireframe realtime trên một trang một cách mượt mà mà **không cần server trung tâm** (dựa trên kiến trúc P2P Local-first + CRDT).”*

### 3.2. Thời gian & Đối tượng đánh giá

* **Chu kỳ đánh giá**: Sau **1 tháng** kể từ ngày phát hành bản MVP.
* **Tập mẫu đánh giá ban đầu**: **10 người quen** thuộc nhóm đối tượng mục tiêu.

### 3.3. Chỉ số đo lường (Success Metrics / KPIs)

| Chỉ số | Mục tiêu (Target) | Phương pháp đo lường (Đã chốt) |
| -- | -- | -- |
| **Tỷ lệ hoàn thành luồng chính** | **≥ 90%** | Tỷ lệ người dùng mới tự cài app, tạo trang và kéo thả thành công mà không cần hướng dẫn trực tiếp. |
| **Số phiên cộng tác thực tế** | **≥ 10 phiên** | Số phiên có từ **2 máy trở lên cùng online** trên một trang trong tháng đánh giá. |
| **Tỷ lệ quay lại sau 7 ngày (D7 Retention)** | **30% – 40%** | **Đến ngày thứ 7**, nhắn hỏi trực tiếp 10 người dùng thử nghiệm để lấy số liệu thật từ app (độ chính xác cao), kết hợp hỏi thêm lý do tiếp tục dùng hoặc ngừng dùng để thu thập insight cải thiện sản phẩm. *(Giữ nguyên cam kết không server, không làm chậm tiến độ v1).* |

---

## 4. Luồng người dùng cốt lõi (Core Workflow)

### 4.1. Luồng tổng quan & “Aha Moment”

* **Luồng tham chiếu**: `Mở app` → `Tạo trang` → `Kéo thả & chỉnh sửa` → `Chia sẻ (joinCode)` → `Cộng tác` → `Export (.fsd / PDF)`. *(Ghi chú: Chi tiết tinh giản các bước của luồng 6 bước được quy định tại tài liệu [User Flow](<https://ojp8omnzlf9a.jp.larksuite.com/docx/WhjUdu9O7oPYcaxWXvXj4mtnpdc?from=from_copylink>)).*
* **Aha Moment (Khoảnh khắc nhận ra giá trị)**: Ngay khi **máy thứ hai tham gia phòng** và người dùng nhìn thấy **con trỏ cùng hình vẽ của đồng đội cập nhật tức thì** trên canvas.

### 4.2. Kiến trúc luồng cộng tác P2P Room/Mesh (Đã chốt)

1. **Khám phá Peer**: Mã phòng (`joinCode`) chỉ dùng để xác thực và khám phá peer lúc mới vào phòng.
2. **Kết nối Full Mesh**: Sau khi vào phòng, các máy kết nối trực tiếp với nhau (full mesh), không đi qua máy chủ trung tâm.
3. **Vai trò máy giới thiệu động (Dynamic Introducer)**: Bất kỳ máy nào đang online trong phòng đều có thể đóng vai trò giới thiệu cho máy mới vào; vai trò này tự động chuyển giao nếu máy đó tắt → **không có điểm chết duy nhất (No SPOF)**.
4. **Nhân bản & Đồng bộ CRDT**: Dữ liệu CRDT được nhân bản trên mọi máy. Nếu người tạo/chia sẻ phòng tắt máy giữa chừng, dữ liệu không bị mất; các thay đổi thực hiện lúc offline sẽ tự động merge khi kết nối lại.

---

## 5. Phạm vi MVP — Tính năng v1 (In-Scope Features)

### 5.1. Yêu cầu chức năng (Functional Requirements — FR)

<!-- linear:table-colwidths:86,344,355,207 -->
| Mã | Nhóm tính năng | Mô tả chi tiết | Độ ưu tiên (MoSCoW) |
| -- | -- | -- | -- |
| **FR-01** | **Bộ Component Wireframe v1 (7 khối)** | Hỗ trợ kéo thả, di chuyển, chỉnh sửa thuộc tính cơ bản cho đúng **7 khối**: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`. | **Must Have** |
| **FR-02** | **Quản lý trang & Lưu trữ Local-first** | Cho phép tạo mới, lưu và mở lại trang wireframe trên máy cục bộ; chạy hoàn toàn offline. | **Must Have** |
| **FR-03** | **Xuất & Mở tệp định dạng** `.fsd` **(JSON + ZIP)** | Cho phép xuất (export) và mở lại tệp định dạng riêng `.fsd` — gói **ZIP** có cấu trúc gồm: `manifest.json` (chứa `schemaVersion`), `document.json` (dữ liệu trang & các khối), và thư mục `assets/` (chứa tệp ảnh của khối `image`). | **Must Have** |
| **FR-04** | **Cộng tác Team Space (Room/Mesh)** | Tạo/tham gia phòng bằng `joinCode`; hiển thị con trỏ và thay đổi của đồng đội realtime; hỗ trợ chỉnh sửa offline và tự merge khi online lại. | **Must Have** |
| **FR-05** | **Kiểm soát truy cập & Phân quyền** | Chỉ người có `joinCode` mới được vào trang; hỗ trợ quản lý quyền trong Team Space gồm `Can view` (chỉ xem) và `Can edit` (chỉnh sửa). | **Must Have** |
| **FR-06** | **Hỗ trợ gõ tiếng Việt** | Nhập liệu văn bản tiếng Việt chuẩn (Telex / VNI) mượt mà trong các khối có chữ (`text`, `button`, `input`, `navbar`). | **Must Have** |
| **FR-07** | **Auto-update** | Tích hợp cơ chế tự động kiểm tra và cập nhật phiên bản mới thông qua **Tauri Updater** (ký bằng `minisign` key, miễn phí). | **Must Have** |
| **FR-08** | **Lịch sử phiên bản & Hoàn tác (Hybrid)** | Kết hợp **Undo/Redo trong phiên làm việc** + **Snapshot cho Version History** để xem lại và khôi phục các mốc trạng thái trước đó. | **Should Have** *(In-Scope)* |
| **FR-09** | **Export PDF** | Xuất trang wireframe đang thiết kế ra tệp định dạng PDF để xem/chia sẻ tĩnh. | **Should Have** *(In-Scope)* |
| **FR-10** | **Giao diện tối (Dark Mode)** | Hỗ trợ chuyển đổi/sử dụng theme tối trên toàn ứng dụng. | **Should Have** *(In-Scope)* |

### 5.2. Yêu cầu phi chức năng (Non-Functional Requirements — NFR)

| Mã | Hạng mục | Tiêu chuẩn bắt buộc trong v1 |
| -- | -- | -- |
| **NFR-01** | **Độ trễ Realtime** | Con trỏ đồng đội cập nhật **< 100ms**; đồng bộ dữ liệu phần tử **< 1s**; nếu các máy trong cùng mạng LAN độ trễ **< 50ms**. |
| **NFR-02** | **Hiệu năng Canvas** | Vẽ, kéo thả, phóng to/thu nhỏ mượt mà (không giật lag) với trang có **≥ 200 elements**. |
| **NFR-03** | **Toàn vẹn dữ liệu & Crash Safety** | Dữ liệu local **không bị mất** khi tắt app; dữ liệu **không bị hỏng** nếu app bị crash giữa chừng; tệp `.fsd` xuất ra phải đúng chuẩn ZIP chứa đủ `manifest.json` (`schemaVersion`), `document.json` và `assets/`. |
| **NFR-04** | **Khả dụng Offline** | Toàn bộ tính năng vẽ cá nhân và xuất/mở tệp `.fsd` hoạt động bình thường khi không có kết nối Internet. |
| **NFR-05** | **Bảo mật phòng họp** | Trang cộng tác không thể truy cập trái phép nếu không có `joinCode` hợp lệ; quyền `Can view` bị chặn mọi thay đổi lên dữ liệu chung của trang. |

---

## 6. Ngoài phạm vi — Non-Goals (Out of Scope)

Các hạng mục dưới đây **chắc chắn KHÔNG triển khai trong bản MVP v1**:

| Hạng mục loại trừ | Lý do đẩy sang v2 / giai đoạn sau |
| -- | -- |
| **5 khối Component**: `select`, `checkbox`, `sidebar`, `table`, `line` | Đặc biệt `table` (cấu trúc dữ liệu riêng) và `line` (vẽ mũi tên/arrow) có độ phức tạp cao; loại bỏ giúp tiết kiệm thời gian để giữ deadline. |
| **MCP Server cho AI** | Thuộc lộ trình Giai đoạn 4, không cần thiết cho giả thuyết cốt lõi của MVP. |
| **Phiên bản Mobile (iOS / Android)** | MVP tập trung hoàn toàn cho trải nghiệm Desktop (Tauri). |
| **Hỗ trợ Linux & macOS Intel** | Giới hạn nền tảng ở v1 để giảm tải công sức build và kiểm thử. |
| **Code Signing (macOS / Windows)** | Không đầu tư chứng chỉ trả phí ở giai đoạn MVP; chấp nhận hiển thị cảnh báo SmartScreen (Windows) / Gatekeeper (macOS) khi cài đặt. |

---

## 7. Tiêu chí nghiệm thu (Acceptance Criteria)

### 7.1. Quy trình duyệt

* **Người nghiệm thu**: **Cả 4 thành viên** cùng kiểm tra và xác nhận đạt (4/4 Approve).
* *(Ghi chú: Bộ kịch bản kiểm thử chi tiết từng màn hình sẽ đối chiếu theo tài liệu AC/QA riêng của nhóm).*

### 7.2. Tiêu chí nghiệm thu cốt lõi cho MVP (Given / When / Then)

1. **AC-01 — Hiệu năng Realtime & LAN**:
   * **Given** 2 máy trở lên đang kết nối vào cùng một trang Team Space.
   * **When** Máy A di chuyển con trỏ hoặc thêm/sửa một trong 7 khối component v1.
   * **Then** Máy B nhìn thấy con trỏ của Máy A cập nhật trong **< 100ms** và dữ liệu phần tử đồng bộ trong **< 1s** (hoặc **< 50ms** nếu cùng mạng LAN).
2. **AC-02 — Độ bền vững P2P Room/Mesh (No SPOF)**:
   * **Given** Máy A (người tạo/chia sẻ phòng ban đầu) và Máy B, Máy C đang cùng vẽ trong một trang.
   * **When** Máy A tắt ứng dụng hoặc mất kết nối đột ngột giữa chừng.
   * **Then** Máy B và Máy C vẫn tiếp tục vẽ và đồng bộ với nhau bình thường; không mất dữ liệu đã có; khi Máy A mở lại và kết nối lại, dữ liệu hai bên tự động merge nhất quán.
3. **AC-03 — Lưu trữ Local-first & Chống hỏng dữ liệu (Crash Safety)**:
   * **Given** Người dùng đang vẽ trên một trang ở chế độ offline hoặc online.
   * **When** Người dùng tắt app bình thường hoặc app bị crash đột ngột giữa lúc thao tác.
   * **Then** Khi mở lại app, trang wireframe vẫn mở được nguyên vẹn, không bị lỗi tệp dữ liệu và bảo toàn các thao tác đã lưu.
4. **AC-04 — Xuất & Mở tệp định dạng** `.fsd` **(JSON + ZIP)**:
   * **Given** Người dùng đã thiết kế xong một trang wireframe có chứa các khối v1 và hình ảnh (`image`).
   * **When** Người dùng xuất file `.fsd`, kiểm tra cấu trúc hoặc mở lại file `.fsd` đó trên máy khác.
   * **Then** File `.fsd` giải nén theo chuẩn ZIP gồm `manifest.json` (có `schemaVersion`), `document.json` và thư mục `assets/` (chứa đúng ảnh của khối `image`); khi mở lại trong FSD, toàn bộ component, ảnh, vị trí và nội dung được khôi phục nguyên vẹn.
5. **AC-05 — Undo/Redo & Snapshot Version History**:
   * **Given** Người dùng thực hiện nhiều thao tác chỉnh sửa trên canvas trong phiên và tạo/lưu các mốc Snapshot.
   * **When** Người dùng nhấn Undo/Redo trong phiên hoặc chọn khôi phục về một Snapshot trước đó.
   * **Then** Trạng thái canvas hoàn tác/khôi phục chính xác về bước hoặc mốc Snapshot đã chọn mà không làm hỏng dữ liệu hiện tại.
6. **AC-06 — Hiệu năng Canvas (≥ 200 elements) & Tiếng Việt**:
   * **Given** Một trang wireframe có tối thiểu **200 elements** thuộc 7 khối v1.
   * **When** Người dùng thực hiện kéo thả, pan/zoom và gõ tiếng Việt (Telex/VNI).
   * **Then** Thao tác phản hồi mượt mà, không bị đứng khung hình hoặc mất ký tự tiếng Việt.
7. **AC-07 — Bảo mật** `joinCode` **& Phân quyền**:
   * **Given** Một trang Team Space đã được thiết lập `joinCode` và gán quyền `Can view` cho Máy B.
   * **When** Máy lạ nhập sai `joinCode` thì bị từ chối vào phòng; Máy B vào đúng `joinCode` và thử chỉnh sửa/xóa element.
   * **Then** Hệ thống chỉ cho phép Máy B xem/di chuyển góc nhìn cá nhân, chặn mọi thay đổi lên dữ liệu chung của trang.

---

## 8. Ràng buộc nền tảng & Phân phối (Platform & Distribution Constraints)

| Ràng buộc | Quyết định đã chốt |
| -- | -- |
| **Hệ điều hành hỗ trợ** | **Windows** và **macOS Apple Silicon** |
| **Định dạng tệp riêng** | `.fsd` — Đóng gói **ZIP** (`manifest.json` với `schemaVersion` + `document.json` + `assets/`) |
| **Kiến trúc lưu trữ** | **Offline / Local-first** (không phụ thuộc server trung tâm) |
| **Giấy phép (License)** | **Apache 2.0** (Open-source) |
| **Cơ chế cập nhật** | **Tauri Updater** sử dụng `minisign` key (miễn phí) |
| **Code Signing** | **Không làm** trong MVP (chấp nhận cảnh báo Gatekeeper / SmartScreen) |

---

## 9. Rủi ro, Phụ thuộc & Câu hỏi mở (Risks, Dependencies & Open Questions)

### 9.1. Rủi ro chính & Hướng giảm thiểu

| Mức độ | Rủi ro | Tác động | Hướng giảm thiểu đề xuất |
| -- | -- | -- | -- |
| **Cao** | **CRDT conflict khó debug** (đặc biệt khi chỉnh sửa offline rồi merge hoặc khi 2 người sửa cùng 1 element) | Lệch trạng thái giữa các máy, hỏng cấu trúc element hoặc mất thay đổi | Ghi log sự kiện CRDT (operation log) ở chế độ dev; viết unit test deterministic cho các kịch bản conflict phổ biến (sửa cùng thuộc tính, xóa vs sửa). |
| **Trung bình** | **Rủi ro trễ hạn do In-Scope khá dày** (7 khối + `.fsd` ZIP/JSON + P2P Mesh + CRDT + Hybrid History + Export PDF + Dark Mode + Auto-update trước 04/01/2027) | Dễ dồn việc vào cuối kỳ hoặc giảm chất lượng test | Chia mốc rõ ràng: hoàn thiện **Walking Skeleton** (7 khối + Local-first + `.fsd` + P2P Mesh) trước, sau đó mới ghép Hybrid History, Export PDF và Dark Mode. |
| **Trung bình** | **Cảnh báo Gatekeeper / SmartScreen** khi không có Code Signing | Có thể làm người dùng mới (trong 10 người test) ngại mở app, ảnh hưởng KPI ≥ 90% hoàn thành | Đính kèm hướng dẫn ngắn 2 bước mở app lần đầu trong file README / hướng dẫn gửi nhóm test. |

### 9.2. Phụ thuộc (Dependencies)

* **Tài liệu kỹ thuật bổ sung** *(được nhắc ở tài liệu khác)*: Cần liên kết trực tiếp vào PRD này các quyết định về:
  * Thư viện CRDT cụ thể sử dụng trong Rust (`yrs`, `automerge`, v.v.).
  * Cơ chế signaling / discovery ban đầu cho `joinCode`.
  * Lịch phân bổ thời gian và module phụ trách của 4 thành viên.

### 9.3. Câu hỏi mở còn lại (Open Questions Backlog)

<!-- linear:table-colwidths:83,349,162,349 -->
| Mã | Câu hỏi mở | Phụ trách | Tại sao cần chốt sớm |
| -- | -- | -- | -- |
| **OQ-01** | **Phạm vi Export PDF** ở v1 xuất 1 trang đang mở hay xuất nhiều trang cùng lúc? | Dev Vue | xuất cả 2 ( chọn thì xuất theo select, hoặc tất cả, được chọn wireframe nào sẽ xuất) |
| **.OQ-02** | **Liên kết tài liệu Luồng cốt lõi (6 bước) & Tài liệu AC chi tiết** vào cùng một nơi lưu trữ. | Cả team (4 người) | Đảm bảo 4 thành viên dùng chung một nguồn sự thật (Single Source of Truth) khi bắt đầu code và nghiệm thu. |

---

### 4.2. FSD - High-Level Design (HLD) & Tech Stack
Source: https://linear.app/drawteam/document/fsd-high-level-design-hld-and-tech-stack-e002312a4c9b

- **Architecture**: 2 main user-side processes (**DrawTeam Desktop App**: Vue 3 + Konva Frontend & Rust Backend Core) + `drawteam-mcp` (out of scope for MVP v1).
- **Two-Lane Data Flow**:
  - **Lane 1 (Local Mutation)**: Optimistic UI 60fps on `dragmove` -> `Committed Command` on `dragend` via `BackendAdapter` -> `Command Dispatcher` -> `CRDT Engine (loro)` -> `Storage Engine (atomic file write)` + `P2P Engine (iroh)` delta broadcast.
  - **Lane 2 (Ephemeral Awareness)**: Cursor, selection, `draggingGhost` throttled 30-60ms via `iroh` ephemeral channel (not persisted to `loro` or disk).
- **Hybrid Sync**: Full `BoardSnapshot` on initial board open; `BoardDelta` patches during runtime.
- **Parallel Dev Strategy**: `BackendAdapter` (`TauriAdapter` vs `MockAdapter`) allows Vue development without waiting for Rust Core.

---

### 4.3. FSD - Figma UI/UX (Thiết kế giao diện & Trải nghiệm)
Source: https://linear.app/drawteam/document/fsd-figma-uiux-thiet-ke-giao-dien-and-trai-nghiem-ec0ee5c1895e

* **Link Figma chính thức**: [https://www.figma.com/design/VeoTds4novaOabrPB2pRvK/Untitled](<https://www.figma.com/design/VeoTds4novaOabrPB2pRvK/Untitled>) *(Ghi chú: nên đổi tên file Figma từ* `Untitled` *sang* `FSD - MVP v1 UI/UX` *để đồng bộ với team)*
* **Nguồn đối chiếu**: `FSD - MVP PRD`, [FSD - User Flows, User Stories & Acceptance Criteria, Ma trận phân quyền](<https://linear.app/drawteam/document/fsd-user-flows-user-stories-and-acceptance-criteria-ma-tran-phan-quyen-d5870fe73841>), `AGENTS.md`, `GLOSSARY.md`, `schemas/document.schema.json`
* **Phạm vi nền tảng**: Desktop App **Windows** & **macOS Apple Silicon** (Tauri 2)

---

## 1. Design Foundation (Style Guide)

### 1.1. Tổng quan & UI Kit sử dụng

* **Tên dự án**: **DrawTeam (FSD)** — Collaborative Wireframe Desktop App (Local-first & P2P).
* **Frontend**: **Vue 3** (Composition API + TypeScript) + **Konva** (Canvas rendering, mượt ở mức **≥ 200** `ShapeNode`).
* **UI Kit**: **shadcn-vue** (phiên bản Vue chính thức của shadcn/ui, xây trên Reka UI / Radix Vue).
* **Styling**: **Tailwind CSS** (khóa Semantic Tokens qua CSS variables, hỗ trợ đầy đủ **Light Mode** & **Dark Mode** theo **FR-10**).
* **Icons & Toast**: `lucide-vue-next` (`stroke-width: 1.8`) · `vue-sonner`.

### 1.2. Bảng màu (Semantic Color Palette — Light & Dark Mode)

#### Semantic Tokens (UI Shell & Canvas)

| Token | Light Mode (Notion Light) | Dark Mode | Mục đích sử dụng |
| -- | -- | -- | -- |
| `--bg-app` | `#FFFFFF` | `#141416` | Nền chính ứng dụng, Header, Tab Bar |
| `--bg-surface` | `#F8F9FA` | `#1C1C1F` | Nền Left Sidebar, Right Inspector |
| `--bg-canvas` | `#F1F3F5` | `#111113` | Vùng nền Canvas làm việc |
| `--bg-elevated` | `#FFFFFF` | `#242428` | Dialog, ContextMenu, Popover, Toast |
| `--text-primary` | `#111827` | `#F3F4F6` | Tiêu đề, nội dung chính, giá trị input |
| `--text-secondary` | `#4B5563` | `#9CA3AF` | Nhãn thuộc tính, mô tả phụ |
| `--text-muted` | `#9CA3AF` | `#6B7280` | Placeholder, trạng thái disabled |
| `--border-default` | `#E5E7EB` | `#2E2E34` | Đường viền panel, card, input |
| `--accent-primary` | `#2563EB` | `#3B82F6` | Focus ring, Selection box, Primary CTA |
| `--status-success` | `#16A34A` | `#22C55E` | Đã lưu local, kết nối P2P ổn định |
| `--status-warning` | `#D97706` | `#F59E0B` | Đang đồng bộ lại, chế độ `Can view` |
| `--status-danger` | `#DC2626` | `#EF4444` | Lỗi validation, lỗi file `.fsd`, xóa |

#### Bảng màu Con trỏ chuột & Selection P2P (`EphemeralPayload`)

* `#10B981` (Emerald) · `#7C3AED` (Violet) · `#F59E0B` (Amber) · `#EC4899` (Pink)

### 1.3. Typography (Inter)

* **Font chính**: **Inter** (hỗ trợ đầy đủ dấu tiếng Việt **Telex / VNI**, fallback `system-ui, -apple-system, sans-serif`).
* **Tabular Numbers**: Bật `font-variant-numeric: tabular-nums` cho toàn bộ ô tọa độ & thông số (`X`, `Y`, `W`, `H`, `Rotation`, `Opacity`, `Zoom %`).

| Cấp độ | Kích thước / Trọng lượng | Line-height | Áp dụng |
| -- | -- | -- | -- |
| **Page Title** | `18px / 600` | `24px` | Tiêu đề Trang chủ, tiêu đề Dialog |
| **Section Heading** | `14px / 600` | `20px` | Nhóm thuộc tính Inspector, Sidebar |
| **Body / UI Label** | `13px / 400–500` | `18px` | Nhãn nút, menu, danh sách Layer |
| **Inspector Input** | `12px / 500` (`tabular-nums`) | `16px` | Ô nhập `X`, `Y`, `W`, `H`, `Opacity` |
| **Caption / Badge** | `11px / 500` | `14px` | Badge `Can view`, `Offline`, phím tắt |

> [!IMPORTANT]
> **Hỗ trợ IME Tiếng Việt (FR-06)**: Khi người dùng double-click chỉnh sửa trực tiếp văn bản trên các `ShapeNode` có chữ (`text`, `button`, `input`, `navbar`), overlay `<input>` / `<textarea>` phải giữ nguyên sự kiện `compositionstart` / `compositionend` để không mất dấu Telex/VNI.

### 1.4. Spacing, Layout & Border Radius (4pt / 8pt)

* **Spacing**: Bội số `4px` (`4, 8, 12, 16, 24px`).
* **Khung Desktop chuẩn** `1440×900` (tối thiểu `1280×720`):
  * **Header**: `56px` *(Lưu ý Tauri Desktop: nếu dùng custom titlebar, chừa vùng trống bên trái \~*`76px` *cho traffic lights trên macOS và vùng nút điều khiển cửa sổ bên phải trên Windows; mặc định ưu tiên native titlebar hoặc drag-region rõ ràng)*.
  * **File Tab Bar**: `38px`.
  * **Left Sidebar (Components & Layers)**: `280px` (thu gọn được).
  * **Right Property Inspector**: `300px` (thu gọn được).
* **Border Radius**: `6px` (Button, Input, Tab) · `8px` (Category Card, ContextMenu, Banner) · `12px` (Dialog/Modal, Tool Dock) · `9999px` (Avatar P2P, Badge, Status dot).

### 1.5. Bộ UI Components ứng dụng (`shadcn-vue`) & Phạm vi 7 `ShapeNode` (MVP v1)

#### UI Shell (`shadcn-vue`)

* **Button**: `default`, `outline`, `ghost`, `destructive`, `icon` (đủ trạng thái Default, Hover, Focus, Disabled, Loading).
* **Input**: `default`, `search`, `key-value` (`X/Y/W/H`, `Rotation`, `Opacity`), `read-only` (hiển thị & sao chép `joinCode`) + trạng thái Focus (`--accent-primary`) & Error (`--status-danger`).
* **Dialog (Modal)**: Dùng cho Tạo board/file mới (Local hoặc trong Team Space), Mở file `.fsd`, Tạo Team Space (Folder) & `joinCode` chung, Tham gia Team Space bằng `joinCode`, Quản lý Team Space & phân quyền (`Can view` / `Can edit`), Lịch sử phiên bản (Snapshots), Xuất file (`.fsd` / `PDF` / `PNG`), Diff View xử lý xung đột CRDT (kiểu GitHub + nút "Tự động cập nhật hết"), Thông báo cập nhật (Tauri Updater).
* **Toast (**`vue-sonner`**)**: 3 trạng thái `Success` / `Warning` / `Error` hiển thị góc dưới phải (kèm nút hành động khi cần, ví dụ: "Cài bản cập nhật", "Thử lại").
* **ContextMenu**: Menu chuột phải trên Canvas bám sát `BoardCommand` (`Copy`, `Paste`, `Duplicate`, `Group / Ungroup`, `Lock / Unlock`, `Hide / Show`, `Bring Forward / Send Backward`, `Export Selected`, `Delete`). Khi người dùng ở quyền `Can view`, chỉ giữ `Copy` (clipboard cá nhân) / `Export Selected` và ẩn hoặc disable toàn bộ hành động ghi.

#### Bộ 7 `ShapeNode` Wireframe trên Canvas (Chốt cứng MVP v1 theo `document.schema.json`)

| Kind | Tên hiển thị | Thuộc tính chỉnh sửa cơ bản |
| -- | -- | -- |
| `frame` | Frame / Khung màn hình | `x`, `y`, `width`, `height`, `fill`, `stroke`, `borderRadius`, `name` |
| `rect` | Rectangle / Khối chữ nhật | `x`, `y`, `width`, `height`, `rotation`, `fill`, `stroke`, `strokeWidth`, `borderRadius`, `opacity` |
| `text` | Text / Văn bản | `x`, `y`, `width`, `height`, `text`, `fontSize`, `color`, `opacity` |
| `button` | Button / Nút bấm | `x`, `y`, `width`, `height`, `text`, `fill`, `color`, `borderRadius`, `fontSize` |
| `input` | Input / Ô nhập liệu | `x`, `y`, `width`, `height`, `text` (placeholder), `fill`, `stroke`, `borderRadius`, `fontSize` |
| `image` | Image / Hình ảnh | `x`, `y`, `width`, `height`, `assetRef` (trong `assets/`), `borderRadius`, `opacity` |
| `navbar` | Navbar / Thanh điều hướng | `x`, `y`, `width`, `height`, `text`, `fill`, `stroke`, `color`, `fontSize` |

> [!WARNING]
> **Ngoài phạm vi MVP v1 (Out of Scope)**: Các khối `select`, `checkbox`, `sidebar`, `table`, `line` và luồng `CDM` **KHÔNG** đưa vào Canvas Palette v1 để giữ đúng `document.schema.json` và tiến độ bàn giao.

---

## 2. Sơ đồ màn hình (Screen Flow / Page Map)

```mermaid
flowchart LR
    Home["01. Trang chủ\n(Chưa mở file)"] --> NewFile["02. Popup Tạo file mới"]
    Home --> OpenFile["08. Popup Mở file .fsd"]
    Home --> JoinP2P["10. Popup Tham gia P2P\n(joinCode)"]

    NewFile --> EditorEmpty["03. Editor\n(Canvas trống)"]
    OpenFile --> EditorEdit["05. Editor\n(Đang chỉnh sửa)"]
    JoinP2P --> EditorEdit

    EditorEmpty --> Palette["04. Sidebar\n(7 ShapeNode v1)"]
    Palette --> EditorEdit

    EditorEdit --> Layers["06. Sidebar\n(Tab Layers)"]
    EditorEdit --> Inspector["07. Property Inspector\n(Text / Arrange / Dark Mode)"]
    EditorEdit --> ShareP2P["09. Popup Tạo / Chia sẻ Team Space\n(Folder + joinCode chung)"]
    ShareP2P --> ManageP2P["11. Popup Quản lý Team Space\n(Danh sách file + Can view / Can edit)"]
    ManageP2P --> DiffView["14. Modal Diff View\n(Xử lý xung đột CRDT)"]
    EditorEdit --> Snapshots["13. Panel Lịch sử phiên bản\n(Snapshots)"]
    EditorEdit --> Export["12. Popup Xuất file\n(.fsd / PDF / PNG)"]
```

### Danh sách màn hình chuẩn hóa

**Luồng chính (**`01 → 05`**)**:

1. `01_Trang-chu_Chua-mo-file.png` — Trang chủ mặc định: hiển thị 2 khu vực **Solo (Local)** (đọc từ `BoardMeta` / `manifest.json`) và **Team Space (Folder cộng tác chứa nhiều file)**, kèm nút tạo file mới, mở `.fsd`, tạo hoặc tham gia Team Space.
2. `02_Popup_Tao-file-moi.png` — Đặt tên board, chọn khung khởi tạo (dùng cho cả tạo file Local hoặc tạo file `.fsd` mới bên trong một Team Space).
3. `03_Editor_Vua-tao-file_Canvas-trong.png` — Vừa tạo file: Canvas trống, cột phải hiện cài đặt Page/Theme (Light/Dark).
4. `04_Editor_Chon-thanh-phan-v1.png` — Left Sidebar hiển thị đúng **7 thành phần Wireframe v1** (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`) để kéo thả vào Canvas.
5. `05_Editor_Dang-chinh-sua-component.png` — Đang chỉnh sửa `ShapeNode` trên Canvas (Property Inspector, ContextMenu, Con trỏ P2P).

**Luồng phụ (**`06 → 14`**)**:

* `06_Sidebar_Tab-Layers.png` — Quản lý thứ tự lớp (`zIndex`), `groupId`, khóa (`locked`), ẩn/hiện (`visible`).
* `07_Property_Tab-Text-va-Arrange.png` — Chỉnh sửa thuộc tính chữ (hỗ trợ Telex/VNI), tọa độ `tabular-nums`, chuyển đổi Light/Dark Mode.
* `08_Popup_Mo-file-fsd.png` — Chọn & giải nén tệp `.fsd` (kiểm tra `manifest.json`, `schemaVersion`, `document.json`, `assets/`).
* `09_Popup_Chia-se-file_Tao-joinCode-P2P.png` — Tạo **Team Space (Folder)** và sao chép `joinCode` chung cho cả folder để mời đồng đội.


* `10_Popup_Tham-gia-phong-P2P.png` — Nhập `joinCode` để kết nối Full Mesh vào **Team Space (Folder)** đang hoạt động và xem danh sách file bên trong.
* `11_Popup_Quan-ly-phong-P2P_Truc-tuyen.png` — Quản lý **Team Space (Folder)**: danh sách file trong folder (tạo/mở file), danh sách peer online/offline, phân quyền `Can view` / `Can edit` ở cấp Team Space, sao chép hoặc tạo mới (thu hồi) `joinCode`, mời thành viên ra khỏi Team Space (`Kick`), và tắt chia sẻ Team Space.
* `12_Popup_Xuat-file_FSD-PDF-PNG.png` — Xuất tệp `.fsd` (ZIP), xuất `PDF` (hỗ trợ cả 1 trang hoặc nhiều trang theo `OQ-01`: xuất theo đối tượng đang chọn / chọn danh sách wireframe cụ thể sẽ xuất / xuất tất cả), hoặc xuất `PNG` (Selected / Canvas).


* `13_Panel_Lich-su-phien-ban_Snapshots.png` — Xem danh sách `DocumentSnapshot`, tạo mốc mới và khôi phục trạng thái trước đó.
* `14_Modal_Diff-View_Xu-ly-xung-dot-CRDT.png` — Giao diện Diff View (kiểu GitHub) khi gộp CRDT có xung đột: so sánh bản Local vs Remote, chọn giữ từng mục hoặc nhấn "Tự động cập nhật hết".

---

## 3. Ma trận 4 Trạng thái & Tình huống biên cho màn hình quan trọng

| Màn hình / Luồng | Empty (Trống) | Loading / Connecting | Populated / Active | Error / Edge Case |
| -- | -- | -- | -- | -- |
| **1. Trang chủ (Local & Team Space)** | Chưa có board hoặc Team Space nào: hiện minh họa + CTA "Tạo board mới", "Mở file `.fsd`" & "Tạo/Tham gia Team Space". | Đang quét & đọc `manifest.json` (`BoardMeta`) từ thư mục local và danh sách Team Space. | Danh sách board local & các Team Space (Folder) kèm tên, ngày sửa, nút mở nhanh / xóa. | File `manifest.json` bị hỏng hoặc không đọc được: hiện cảnh báo + bỏ qua board lỗi, không crash app. |
| **2. Canvas Editor** | Canvas trống, hiện hướng dẫn kéo 1 trong 7 `ShapeNode` từ Sidebar trái. | Đang nạp `BoardSnapshot` & ảnh trong `assets/` vào Konva stage. | **Solo Offline**: chỉnh sửa tự do, tự lưu local; **P2P** `Can edit`: hiện con trỏ & selection đồng đội; **P2P** `Can view`: hiện banner/badge "Chỉ xem", khóa kéo thả, Inspector chuyển sang `read-only` (vẫn chọn đối tượng để xem thuộc tính), ContextMenu chỉ giữ `Copy` / `Export Selected` và disable lệnh ghi. | Đang gõ tiếng Việt (Telex/VNI) khi mất focus đột ngột: commit đúng chuỗi đã composition; trang ≥ 200 elements vẫn giữ pan/zoom mượt. |
| **3. Cộng tác Team Space (**`joinCode`**)** | Chưa tạo/vào Team Space: hiện nút "Tạo Team Space (`joinCode`)" hoặc "Tham gia Team Space". | Đang xác thực `joinCode` & bắt tay peer (Full Mesh / Dynamic Introducer). | Hiển thị danh sách file trong Team Space (Folder), avatar peer, con trỏ realtime (`< 100ms`), trạng thái kết nối ổn định. | Sai `joinCode` → báo lỗi rõ ràng; Mất kết nối peer / offline giữa chừng → chuyển cảnh báo "Đang offline — thay đổi sẽ tự merge khi có mạng lại"; Khi online lại phát hiện đụng độ dữ liệu → mở Diff View (giống GitHub) để chọn giữ từng mục hoặc nhấn "Tự động cập nhật hết". |
| **4. Mở & Xuất** `.fsd` **/** `PDF` | Chưa chọn file, chưa chọn đối tượng hoặc chưa tick wireframe nào để xuất. | Đang nén/giải nén ZIP `.fsd` hoặc render trang sang `PDF` / `PNG`. | Xuất thành công: hiện Toast `Success` kèm nút mở thư mục chứa file. | File `.fsd` hỏng, thiếu `manifest.json`, hoặc sai `schemaVersion` → chặn mở & hiện Toast `Error`. Nếu chỉ thiếu ảnh trong `assets/` → vẫn mở file thành công, khối `image` hiển thị placeholder và hiện Toast `Warning` `"Một số ảnh trong file bị thiếu."` |
| **5. Snapshot History & Updater** | Chưa có `DocumentSnapshot` nào được lưu: gợi ý "Tạo mốc đầu tiên". | Đang khôi phục `DocumentSnapshot` hoặc tải bản cập nhật qua Tauri Updater (`minisign`). | Danh sách mốc thời gian (`createdAt`, `label`), nút "Khôi phục"; banner/toast khi có bản cập nhật mới. | Lỗi kiểm tra chữ ký `minisign` hoặc mất mạng khi tải update → giữ nguyên bản hiện tại, báo lỗi để thử lại sau. |

---

### 4.4. FSD - User Flows, User Stories & Acceptance Criteria, Ma trận phân quyền
Source: https://linear.app/drawteam/document/fsd-user-flows-user-stories-and-acceptance-criteria-ma-tran-phan-quyen-d5870fe73841

* **Dự án**: **DrawTeam (FSD)** — Collaborative Wireframe Desktop App (Local-first & P2P)
* **Phiên bản tài liệu**: **Draft 2 (Đã chuẩn hóa MVP v1)**
* **Căn cứ đối chiếu**: `FSD - MVP PRD`, [FSD - Figma UI/UX (Thiết kế giao diện & Trải nghiệm)](<https://linear.app/drawteam/document/fsd-figma-uiux-thiet-ke-giao-dien-and-trai-nghiem-ec0ee5c1895e>), `AGENTS.md`, `GLOSSARY.md`, `schemas/document.schema.json`, `docs/adr/0001-flat-shape-nodes-with-group-id.md`
* **Quy ước**: Các giá trị chưa cố định trong PRD được đánh dấu **(đề xuất)** và được tổng hợp đầy đủ tại **Phần IV** ở cuối tài liệu để nhóm chốt trước khi nghiệm thu.

---

## Phần I. User Flows (Luồng người dùng)

Các luồng người dùng được chuẩn hóa thành **10 luồng chính**, mô tả trọn vẹn quá trình sử dụng ứng dụng FSD từ quản lý file local, tạo/mở thiết kế, chỉnh sửa Canvas, quản lý Layers, xuất file (`.fsd` / `PDF` / `PNG`), cộng tác P2P (`joinCode`), đến lịch sử phiên bản (`DocumentSnapshot`).

### Luồng 1. Quản lý file và trang chủ

* **Điểm bắt đầu**: Người dùng mở ứng dụng FSD.
* **Các bước**:
  1. Hệ thống hiển thị 2 không gian làm việc: **Không gian cá nhân (Solo / Local)** (đọc danh sách board từ `BoardMeta` / `manifest.json`) và **Team Space (Folder cộng tác chứa nhiều file** `.fsd`**)**.
  2. Người dùng xem danh sách gần đây hoặc tìm kiếm theo tên file / tên Team Space.
  3. Người dùng chọn một thao tác: mở board local, Tạo file mới (Luồng 2), Mở file `.fsd` từ máy (Luồng 3), **Tạo Team Space mới (Luồng 7)**, mở Team Space đã tham gia, hoặc **Tham gia Team Space bằng** `joinCode` **(Luồng 8)**.
* **Điều kiện rẽ nhánh**:
  * Chưa có board hoặc Team Space nào: hiển thị trạng thái trống kèm CTA Tạo mới / Mở `.fsd` / Tạo hoặc Tham gia Team Space.
  * File `manifest.json` của một board bị hỏng: hiển thị cảnh báo, bỏ qua board lỗi và không làm crash ứng dụng.
* **Điểm kết thúc**: Người dùng chuyển sang màn hình chức năng hoặc không gian làm việc tương ứng.

### Luồng 2. Tạo file mới (trong Không gian cá nhân hoặc trong Team Space)

* **Điểm bắt đầu**: Người dùng chọn **Tạo mới** tại Trang chủ (Không gian cá nhân) hoặc **bên trong một Team Space (Folder)**.
* **Các bước**:
  1. Hệ thống hiển thị hộp thoại Tạo board Wireframe mới.
  2. Người dùng nhập tên board.
  3. Hệ thống kiểm tra tính hợp lệ của tên.
  4. Người dùng chọn khung vẽ ban đầu: `Trống`, `Desktop 1440` hoặc `Mobile 390` (đề xuất).
  5. Người dùng nhấn **Tạo** → hệ thống khởi tạo `BoardMeta` + `BoardDocument` và mở giao diện Editor.
* **Điều kiện rẽ nhánh**:
  * Tên không hợp lệ (trống, vượt 100 ký tự, chứa ký tự cấm): hiển thị thông báo lỗi và yêu cầu nhập lại.
  * Nếu đang tạo **bên trong một Team Space (Folder)**: file `.fsd` mới tự động thuộc Team Space đó, dùng chung `joinCode` của folder và đồng bộ vào danh sách file của toàn bộ thành viên trong Team Space.
* **Điểm kết thúc**: Board Wireframe mới được tạo và mở trong Editor.

### Luồng 3. Mở file `.fsd` từ máy

* **Điểm bắt đầu**: Người dùng chọn **Mở file** `.fsd` tại Trang chủ hoặc menu.
* **Các bước**:
  1. Người dùng chọn hoặc kéo thả tệp `.fsd` từ máy tính.
  2. Hệ thống kiểm tra dung lượng (tối đa `20 MB` đề xuất) và cấu trúc ZIP (`manifest.json` có `schemaVersion`, `document.json`, thư mục `assets/`).
  3. Nếu hợp lệ, hệ thống nạp `BoardSnapshot` và hiển thị thiết kế trong Editor.
* **Điều kiện rẽ nhánh**:
  * File không đúng định dạng ZIP, thiếu `manifest.json` hoặc bị hỏng: hiển thị thông báo lỗi và cho phép chọn file khác.
  * `schemaVersion` mới hơn phiên bản ứng dụng hỗ trợ: hiển thị thông báo yêu cầu cập nhật ứng dụng.
* **Điểm kết thúc**: File `.fsd` được mở thành công trong Editor.

### Luồng 4. Thiết kế và chỉnh sửa trên Canvas

* **Điểm bắt đầu**: Người dùng đang mở một board trong giao diện Editor.
* **Các bước**:
  1. Người dùng chọn hoặc tìm kiếm trong danh sách **7** `ShapeNode` **v1** (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).
  2. Người dùng kéo thả khối vào Canvas (hệ thống phát `BoardCommand`: `CreateShape`).
  3. Người dùng chọn đối tượng trên Canvas để di chuyển, đổi kích thước, xoay (`CommitTransform`), hoặc chỉnh sửa thuộc tính ở Property Panel (`UpdateProps`: Style, Text hỗ trợ IME tiếng Việt Telex/VNI, Arrange `tabular-nums`).
  4. Người dùng có thể mở ContextMenu chuột phải (`Copy`, `Paste`, `Duplicate`, `Group / Ungroup`, `Lock / Unlock`, `Hide / Show`, `Bring Forward / Send Backward`, `Export Selected`, `Delete`) hoặc chuyển đổi **Light / Dark Mode**.
* **Điều kiện rẽ nhánh**:
  * Nếu người dùng đang ở quyền `Can view` trong phòng P2P: khóa mọi thao tác kéo thả, chỉnh sửa Property Panel và ẩn/disable các lệnh ghi trong ContextMenu.
* **Điểm kết thúc**: Các thay đổi được cập nhật trên Canvas và tự động lưu local.

### Luồng 5. Quản lý Layers

* **Điểm bắt đầu**: Người dùng đang mở board trong giao diện Editor.
* **Các bước**:
  1. Người dùng mở tab **Layers** ở Sidebar trái.
  2. Hệ thống hiển thị danh sách phẳng các `ShapeNode` theo thứ tự `zIndex` và nhóm `groupId` (theo ADR-0001).
  3. Người dùng chọn đối tượng/nhóm, đổi thứ tự lớp (`ReorderLayer`), khóa/mở khóa (`locked`), hoặc ẩn/hiện (`visible`).
  4. Hệ thống cập nhật ngay trạng thái tương ứng trên Canvas.
* **Điểm kết thúc**: Trạng thái lớp được cập nhật đồng bộ giữa Layers và Canvas.

### Luồng 6. Xuất thiết kế (`.fsd` / `PDF` / `PNG`)

* **Điểm bắt đầu**: Người dùng nhấn nút **Xuất file** trong giao diện Editor.
* **Các bước**:
  1. Hệ thống hiển thị hộp thoại Xuất thiết kế.
  2. Người dùng chọn định dạng xuất: `.fsd` **(ZIP)**, `PDF`, hoặc `PNG`.
  3. Người dùng chọn phạm vi xuất: **Đối tượng đang chọn (**`Selected`**)**, **Chọn từng wireframe cụ thể (1 hoặc nhiều trang)**, hoặc **Tất cả wireframe** (đáp ứng `OQ-01` đã chốt cho PDF, `.fsd` và `PNG`).
  4. Nếu chọn `PNG`: thiết lập độ phân giải (`1x`, `2x`, `3x`) và tùy chọn nền trong suốt.
  5. Người dùng nhấn **Xuất** → hệ thống hiển thị trạng thái loading, ghi file và thông báo thành công.
* **Điều kiện rẽ nhánh**:
  * Chọn xuất theo đối tượng đang chọn nhưng chưa chọn khối nào: hiển thị cảnh báo yêu cầu chọn ít nhất một khối.
  * Trang rỗng hoặc lỗi ghi file (hết dung lượng, thiếu quyền ghi): hiển thị thông báo lỗi cụ thể.
* **Điểm kết thúc**: File `.fsd`, `PDF` hoặc `PNG` được xuất và lưu thành công.

### Luồng 7. Chủ phòng tạo Team Space (Folder) & mã chia sẻ `joinCode`

* **Điểm bắt đầu**: Chủ phòng (`Owner`) muốn tạo một không gian cộng tác nhóm (**Team Space = 1 Folder chứa nhiều file** `.fsd`) từ Trang chủ hoặc từ một folder dự án.
* **Các bước**:
  1. Chủ phòng nhấn **Tạo Team Space** (hoặc nút **Share Team Space**).
  2. Hệ thống hiển thị hộp thoại Tạo / Chia sẻ Team Space.
  3. Chủ phòng nhập tên Team Space (folder) và tên hiển thị của mình.
  4. Hệ thống khởi tạo Team Space và sinh **1 mã** `joinCode` **duy nhất dùng chung cho cả Team Space (Folder)** (không tạo `joinCode` riêng cho từng file lẻ; thành viên mới vào Team Space mặc định nhận quyền `Can view`, chủ phòng nâng/hạ quyền `Can edit` ↔ `Can view` ở cấp Team Space tại Luồng 9).
  5. Chủ phòng sao chép `joinCode` và gửi cho đồng đội.
* **Điểm kết thúc**: Team Space (Folder) hoạt động và `joinCode` sẵn sàng để đồng đội tham gia.

### Luồng 8. Tham gia Team Space (Folder)

* **Điểm bắt đầu**: Người dùng muốn tham gia một Team Space (P2P).
* **Các bước**:
  1. Người dùng chọn **Tham gia Team Space** tại Trang chủ (hoặc menu).
  2. Người dùng nhập `joinCode` của Team Space, tên hiển thị và chọn màu con trỏ (`EphemeralPayload`).
  3. Hệ thống xác thực `joinCode`, tìm peer qua cơ chế Dynamic Introducer và thiết lập kết nối Full Mesh.
  4. Nếu hợp lệ, hệ thống đồng bộ danh sách các file `.fsd` trong **Team Space (Folder)** với quyền mặc định `Can view`; người dùng chọn bất kỳ file nào trong folder để mở Editor và xem/cộng tác realtime.
* **Điều kiện rẽ nhánh**:
  * `joinCode` sai, không đúng định dạng hoặc Team Space không tồn tại: hiển thị thông báo từ chối truy cập Team Space và cho phép nhập lại.
* **Điểm kết thúc**: Người dùng vào Team Space thành công, thấy danh sách file trong folder, con trỏ và dữ liệu realtime của đồng đội.

### Luồng 9. Quản lý Team Space, file trong Team Space, phân quyền, kết nối lại và rời Team Space

* **Điểm bắt đầu**: Người dùng đang ở trong một **Team Space (Folder)** (P2P).
* **Các bước**:
  1. Người dùng xem danh sách **nhiều file** `.fsd` **thuộc Team Space** và mở/chuyển đổi giữa các file; nếu có quyền `Owner` hoặc `Can edit`, có thể **Tạo file** `.fsd` **mới** (Luồng 2) ngay bên trong Team Space.
  2. Người dùng mở danh sách thành viên để xem trạng thái (`Online`, `Đang chỉnh sửa`, `Đang xem`, `Offline`).
  3. Chủ phòng (`Owner`) thực hiện các thao tác quản trị ở **cấp Team Space**:
     * Chuyển đổi quyền của từng thành viên giữa `Can view` và `Can edit` (có hiệu lực tức thì cho toàn bộ file trong Team Space, không cần vào lại).
     * Sao chép lại `joinCode` hoặc **tạo mới (thu hồi)** `joinCode` của Team Space để vô hiệu hóa mã cũ khi cần.
     * **Mời thành viên ra khỏi Team Space (**`Kick`**)** hoặc **chủ động tắt chia sẻ / đóng Team Space**.
  4. Thành viên có thể tiếp tục cộng tác hoặc nhấn **Rời Team Space**.
* **Điều kiện rẽ nhánh**:
  * **Mất kết nối giữa chừng**: **Mất kết nối giữa chừng**: chuyển sang trạng thái `Offline` (cho phép tiếp tục lưu cục bộ nếu đang có quyền sửa); khi có mạng lại tự động kết nối lại Full Mesh. Các thay đổi không đụng độ tự động merge qua CRDT; nếu phát hiện xung đột trên cùng khối/thuộc tính, hệ thống mở **Diff View (giống GitHub)** để người dùng (`Owner` / `Can edit`) so sánh bản Local vs Remote và chọn giữ bản nào cho từng xung đột, kèm nút **"Tự động cập nhật hết"**.
  * **Owner tắt app / mất mạng đột ngột**: phòng vẫn tiếp tục hoạt động bình thường nhờ Dynamic Introducer (No SPOF).
  * **Owner chủ động tắt chia sẻ Team Space**: sau khi xác nhận, phiên P2P đóng lại; các thành viên khác giữ bản sao cục bộ cuối cùng và chuyển về chế độ Solo Local-first.
  * **Thành viên tự rời phòng hoặc bị mời ra khỏi phòng**: không làm mất dữ liệu thiết kế đã đồng bộ trước đó trên máy.
* **Điểm kết thúc**: Quyền/trạng thái Team Space được cập nhật tức thì hoặc phiên tham gia kết thúc an toàn.

### Luồng 10. Lịch sử phiên bản & Hoàn tác (Hybrid Undo/Redo + Snapshot History)

* **Điểm bắt đầu**: Người dùng muốn hoàn tác thao tác hoặc khôi phục một mốc thiết kế cũ.
* **Các bước**:
  1. Trong phiên làm việc, người dùng nhấn `Ctrl+Z` / `Ctrl+Y` (`Cmd+Z` / `Cmd+Shift+Z` trên macOS) để Undo/Redo các thao tác cá nhân.
  2. Để xem lịch sử dài hạn, người dùng mở panel **Lịch sử phiên bản (Snapshots)**.
  3. Người dùng có thể tạo mốc `DocumentSnapshot` mới (đặt nhãn tối đa `60` ký tự đề xuất) hoặc chọn một mốc cũ và nhấn **Khôi phục**.
* **Điều kiện rẽ nhánh**:
  * Khi đang trong phòng P2P có người khác chỉnh sửa: hệ thống hiển thị hộp thoại xác nhận ghi đè trước khi khôi phục Snapshot.
* **Điểm kết thúc**: Trạng thái Canvas được hoàn tác hoặc khôi phục chính xác về mốc đã chọn.

---

## Phần II. User Stories & Acceptance Criteria

Mỗi tính năng gồm: **User Story**, **Business Rules** và **Acceptance Criteria** chia làm 3 nhóm (`Happy case`, `Validation`, `Edge / Error case`).

### FR-01. Bộ Component Wireframe v1 (7 khối) — Must Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn kéo thả và chỉnh sửa 7 khối cơ bản (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`), để dựng khung giao diện nhanh mà không cần vẽ từng nét.
* **Business Rules**:
  * Chỉ có đúng **7 loại** `ShapeKind`: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`. Không có `select`, `checkbox`, `sidebar`, `table`, `line` trong v1.
  * Dữ liệu trong `document.json` lưu dạng **danh sách phẳng (**`nodes`**)** theo `schemas/document.schema.json` và `ADR-0001`, gồm các trường chuẩn: `id`, `kind`, `x`, `y`, `width`, `height`, `rotation`, `zIndex`, `style`, `locked`, `visible`, `name`, `groupId`, `text`, `assetRef` *(không dùng cấu trúc cây lồng nhau hay* `parentId`*)*.
  * Nhóm nhiều khối để di chuyển đồng thời bằng trường `groupId` (`Group` / `Ungroup`).
  * Thứ tự lớp (`zIndex`) theo thứ tự thêm vào và thay đổi được qua `ReorderLayer`.
  * Kích thước tối thiểu của mỗi khối là `8 × 8 px` (đề xuất).
  * Khối `image` chấp nhận PNG, JPG, WEBP, dung lượng tối đa `10 MB` (đề xuất); ảnh được lưu trong thư mục `assets/` của tệp `.fsd` và tham chiếu qua `assetRef`.
* **Acceptance Criteria**:
  * *Happy case*:
    * Kéo một `button` từ panel vào Canvas: khối hiển thị ngay tại vị trí thả và được lưu trong `document.json` với đúng `kind: "button"`, `x`, `y`, `width`, `height`, `zIndex`.
    * Kéo một `image` vào Canvas: ảnh hiển thị đúng tỷ lệ, được lưu vào `assets/` và gán `assetRef`.
  * *Validation*:
    * Ảnh sai định dạng: `"Định dạng ảnh không được hỗ trợ. Chọn PNG, JPG hoặc WEBP."`
    * Ảnh vượt quá dung lượng: `"Ảnh vượt quá 10 MB."`
    * Kích thước nhập nhỏ hơn `8 px`: `"Kích thước tối thiểu là 8 px."`
  * *Edge / Error case*:
    * Ảnh trong `assets/` bị thiếu khi mở file: khối `image` hiển thị placeholder và báo `"Một số ảnh trong file bị thiếu."`
    * Thao tác sửa hoặc di chuyển khối đang khóa (`locked: true`): thao tác bị chặn và báo `"Đối tượng đang bị khóa, không thể chỉnh sửa."`

### FR-02. Quản lý trang & Lưu trữ Local-first — Must Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn tạo, lưu và mở lại trang wireframe trên máy của mình, để làm việc mọi lúc kể cả khi không có Internet.
* **Business Rules**:
  * Trạng thái lưu: `Mới (chưa lưu)` → `Đã thay đổi (chưa lưu)` → `Đã lưu`.
  * Tự động lưu sau mỗi thay đổi với độ trễ tối đa `2 giây` (đề xuất).
  * Mỗi lần lưu ghi ra file tạm trước, sau đó thay thế file chính bằng thao tác nguyên tử (atomic write) để tránh hỏng dữ liệu khi crash.
  * Tên board/file dài `1–100` ký tự (đề xuất), không chứa ký tự `/ : * ? " < > |`.
  * Hoạt động hoàn toàn offline; danh sách Trang chủ phân biệt các board bằng `BoardMeta.id`.
* **Acceptance Criteria**:
  * *Happy case*:
    * Tạo board mới, vẽ vài khối, đóng app rồi mở lại: trang hiển thị nguyên vẹn các khối và vị trí.
    * Trạng thái `"Đã thay đổi"` chuyển sang `"Đã lưu"` sau khi lưu tự động.
  * *Validation*:
    * Tên để trống: `"Tên file không được để trống."`
    * Tên chứa ký tự không được phép: `"Tên file chứa ký tự không được phép."`
    * Tên dài hơn 100 ký tự: `"Tên file không được vượt quá 100 ký tự."`
  * *Edge / Error case*:
    * Tắt app đột ngột khi đang lưu (AC-03): khi mở lại, trang vẫn mở được và giữ bản lưu gần nhất hợp lệ, không có file hỏng.
    * File `.fsd` bị hỏng khi mở: `"Không thể mở file. File có thể bị hỏng hoặc không đúng định dạng .fsd."`
    * Khi Export / Save As trùng tên file trong thư mục đích: `"Đã có file cùng tên trong thư mục này."`

### FR-03. Xuất & Mở tệp `.fsd` (ZIP) — Must Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn xuất trang ra tệp `.fsd` và mở lại trên máy khác, để chia sẻ thiết kế mà không mất thành phần nào.
* **Business Rules**:
  * `.fsd` là gói ZIP gồm: `manifest.json` (chứa `schemaVersion`), `document.json` (dữ liệu `nodes` & `snapshots`), và thư mục `assets/` (ảnh của khối `image`).
  * Ứng dụng chỉ mở file có `schemaVersion` mà phiên bản hiện tại hỗ trợ.
  * Phạm vi xuất: toàn bộ trang hoặc các đối tượng đang chọn.
* **Acceptance Criteria**:
  * *Happy case*:
    * Xuất file có khối và ảnh, mở bằng trình giải nén: thấy đúng `manifest.json`, `document.json` và `assets/` (AC-04).
    * Mở file `.fsd` trên máy khác: toàn bộ component, ảnh, vị trí và nội dung được khôi phục nguyên vẹn.
  * *Validation*:
    * File thiếu `manifest.json`: `"File .fsd thiếu manifest.json."`
    * File có `schemaVersion` mới hơn ứng dụng hỗ trợ: `"File được tạo bằng phiên bản FSD mới hơn. Vui lòng cập nhật ứng dụng."`
  * *Edge / Error case*:
    * Ghi file thất bại do hết dung lượng hoặc thiếu quyền ghi: `"Không thể xuất file. Kiểm tra dung lượng hoặc quyền ghi."`
    * Một ảnh trong `assets/` bị thiếu: mở file vẫn thành công, khối ảnh hiển thị placeholder và báo `"Một số ảnh trong file bị thiếu."`

### FR-04. Cộng tác Team Space (Room / Mesh) — Must Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn tạo hoặc tham gia **Team Space (Folder chứa nhiều file** `.fsd`**)** bằng `joinCode` chung để cùng tạo file, kéo thả và thấy thay đổi của đồng đội ngay lập tức, để chốt màn hình cùng nhau khi họp từ xa.
* **Business Rules**:
  * **1 Team Space = 1 Folder cộng tác** chứa nhiều file `.fsd` và dùng chung **1** `joinCode` cho cả folder (không tạo `joinCode` riêng cho từng file lẻ). Thành viên vào Team Space thấy toàn bộ danh sách file trong folder và có thể tạo mới (nếu có quyền `Owner` / `Can edit`) hoặc mở từng file để cộng tác.
  * Không giới hạn cứng số phiên cộng tác ở 10 (chỉ tiêu `≥ 10 phiên` trong PRD mục 3.3 là KPI đánh giá sau 1 tháng phát hành).
  * `joinCode` dùng để xác thực và tìm peer khi vào phòng; sau đó các máy kết nối Full Mesh trực tiếp, không qua server trung tâm.
  * Bất kỳ máy nào đang online đều có thể làm máy giới thiệu động (Dynamic Introducer), tự chuyển giao nếu máy đó tắt (No SPOF).
  * Dữ liệu CRDT được nhân bản trên mọi máy; các thay đổi không đụng độ tự động merge khi kết nối lại. Nếu phát hiện xung đột trên cùng khối/thuộc tính, hệ thống mở **Diff View (giống GitHub)** cho phép chọn giữ bản Local hoặc bản Remote theo từng xung đột, kèm nút **"Tự động cập nhật hết"**.
  * Người mới vào phòng mặc định nhận quyền `Can view`.
  * Độ trễ mục tiêu (NFR-01): con trỏ `< 100 ms`, dữ liệu `< 1 s`, trong mạng LAN `< 50 ms`.
  * Độ dài `joinCode` (đề xuất): `8` ký tự chữ và số.
* **Acceptance Criteria**:
  * *Happy case*:
    * Owner tạo phòng, Member nhập đúng `joinCode`: Member vào phòng với quyền `Can view`, Owner thấy Member trong danh sách thành viên.
    * Member di chuyển con trỏ: Owner thấy con trỏ cập nhật dưới `100 ms` (AC-01).
    * Member mất mạng, chỉnh sửa, rồi kết nối lại: thay đổi được merge tự động vào trang chung.
  * *Validation*:
    * `joinCode` để trống: `"Vui lòng nhập mã phòng."`
    * `joinCode` sai định dạng: `"Mã phòng không đúng định dạng."`
  * *Edge / Error case*:
    * `joinCode` sai hoặc phòng không tồn tại: `"Phòng không tồn tại hoặc mã phòng không hợp lệ."`
    * Owner tắt máy giữa chừng: Member và thành viên khác vẫn vẽ và đồng bộ bình thường, không mất dữ liệu; khi Owner mở lại, dữ liệu merge nhất quán (AC-02).
    * Hai người sửa cùng một thuộc tính của một khối (hoặc đụng độ sau khi chỉnh sửa offline): hệ thống mở **Diff View** hiển thị rõ 2 phiên bản để người dùng chọn giữ bản mong muốn cho từng mục, hoặc nhấn **"Tự động cập nhật hết"** để gộp nhanh toàn bộ mà không làm hỏng cấu trúc khối.

### FR-05. Kiểm soát truy cập & Phân quyền — Must Have

* **User Story**: Là Chủ phòng, tôi muốn cấp quyền `Can view` hoặc `Can edit` cho từng thành viên, để kiểm soát ai được phép thay đổi thiết kế chung.
* **Business Rules**:
  * Mặc định người mới vào phòng là `Can view`.
  * Chỉ `Owner` được cấp hoặc thu hồi quyền.
  * `Can view`: chỉ được xem và pan/zoom góc nhìn cá nhân; mọi thay đổi lên dữ liệu chung đều bị chặn.
  * Khi quyền bị hạ từ `Can edit` xuống `Can view`, các thao tác chưa đồng bộ của thành viên đó bị hủy; quyền mới có hiệu lực ngay, không cần vào lại phòng.
  * `Owner` có thể tạo mới (thu hồi) `joinCode` (mã cũ lập tức hết hiệu lực, không ảnh hưởng thành viên đang ở trong phòng).
  * `Owner` có thể mời thành viên ra khỏi phòng (`Kick`) và chủ động tắt chia sẻ Team Space.
* **Acceptance Criteria**:
  * *Happy case*:
    * Owner đổi Member từ `Can view` sang `Can edit`: Member chỉnh sửa được ngay mà không cần vào lại phòng.
    * Owner đổi ngược lại `Can view`: Member không còn chỉnh sửa được và thấy trạng thái `"Đang xem (Chỉ xem)"`.
    * Owner tạo mã `joinCode` mới: mã cũ bị từ chối khi máy lạ nhập, mã mới hoạt động bình thường.
    * Owner mời 1 thành viên ra khỏi phòng: thành viên đó bị ngắt phiên P2P, nhận thông báo `"Bạn đã bị chủ phòng mời ra khỏi Team Space."` và vẫn giữ bản local tại thời điểm rời.
  * *Validation*:
    * Owner cố hạ quyền của chính mình khi là chủ phòng duy nhất: `"Không thể hạ quyền của chủ phòng."`
  * *Edge / Error case*:
    * Thành viên `Can view` thử sửa hoặc xóa element (AC-07): thao tác bị chặn, báo `"Bạn chỉ có quyền xem trong phòng này."` Dữ liệu chung không thay đổi.
    * Owner chọn tắt chia sẻ Team Space: hiển thị hộp thoại xác nhận `"Tắt chia sẻ sẽ ngắt kết nối tất cả thành viên khỏi Team Space. Tiếp tục?"`; sau khi xác nhận, các thành viên khác nhận thông báo và giữ bản sao cục bộ cuối cùng.
    * Máy lạ nhập sai `joinCode`: bị từ chối vào phòng (NFR-05).

### FR-06. Hỗ trợ gõ tiếng Việt (`Telex` / `VNI`) — Must Have

* **User Story**: Là Sinh viên IT hoặc Designer Việt Nam, tôi muốn gõ tiếng Việt có dấu mượt mà trong các khối có chữ, để ghi nhãn màn hình đúng ngôn ngữ dự án.
* **Business Rules**:
  * Tương thích chuẩn **IME hệ điều hành** (UniKey, EVKey trên Windows; bộ gõ tiếng Việt trên macOS — hỗ trợ cả kiểu gõ `Telex` và `VNI`) thông qua xử lý đúng sự kiện `compositionstart` / `compositionupdate` / `compositionend`.
  * Áp dụng cho các khối có chữ: `text`, `button`, `input`, `navbar`.
  * Độ dài nội dung tối đa `2.000` ký tự cho mỗi khối (đề xuất).
  * Khi người dùng rời ô nhập, nội dung đang gõ dở được commit hoàn tất, không mất ký tự.
* **Acceptance Criteria**:
  * *Happy case*:
    * Gõ `"Tieesng Vieejt"` bằng Telex hoặc `"Tie62ng Vie65t"` bằng VNI trong khối `text`: hiển thị đúng `"Tiếng Việt"`.
    * Nội dung có dấu được lưu và hiển thị đúng khi mở lại file (AC-06).
  * *Validation*:
    * Nội dung vượt `2.000` ký tự: `"Nội dung không được vượt quá 2.000 ký tự."`
  * *Edge / Error case*:
    * Đổi kiểu gõ giữa chừng hoặc click ra ngoài khi đang composition: ký tự đang gõ dở được hoàn tất, không mất dấu hay lặp ký tự.
    * Canvas có `≥ 200` elements và đang gõ tiếng Việt: không đứng khung hình (AC-06).

### FR-07. Auto-update (`Tauri Updater`, `minisign`) — Must Have

* **User Story**: Là người dùng, tôi muốn ứng dụng tự kiểm tra và cập nhật bản mới, để luôn dùng bản ổn định mà không phải tải lại thủ công.
* **Business Rules**:
  * Sử dụng Tauri Updater; gói cập nhật bắt buộc được ký bằng `minisign` key và chỉ cài đặt gói có chữ ký hợp lệ.
  * Trước khi khởi động lại để cài, ứng dụng lưu toàn bộ board đang mở.
  * Chu kỳ kiểm tra (đề xuất): khi khởi động app và mỗi `24 giờ`.
* **Acceptance Criteria**:
  * *Happy case*:
    * Có bản mới: hiển thị thông báo, người dùng xác nhận → ứng dụng lưu file và khởi động lại với phiên bản mới.
  * *Validation*:
    * Chữ ký không hợp lệ: `"Gói cập nhật không hợp lệ, đã hủy cài đặt."`
  * *Edge / Error case*:
    * Mất mạng khi đang tải: `"Không thể tải bản cập nhật. Sẽ thử lại sau."` Ứng dụng vẫn chạy bình thường.
    * Người dùng chọn cập nhật sau: không tự khởi động lại, giữ nguyên công việc hiện tại.

### FR-08. Lịch sử phiên bản & Hoàn tác (Hybrid) — Should Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn hoàn tác thao tác trong phiên và khôi phục một mốc snapshot trước đó, để thử nhiều phương án mà không sợ mất thiết kế cũ.
* **Business Rules**:
  * Undo/Redo trong phiên làm việc giới hạn `100` bước (đề xuất); Redo bị xóa khi có thao tác mới.
  * Snapshot (`DocumentSnapshot`) được tạo thủ công hoặc tự động theo mốc lưu; nhãn tối đa `60` ký tự (đề xuất).
  * Khôi phục snapshot là một thao tác có thể hoàn tác.
  * Trong phòng P2P, Undo chỉ áp dụng cho thao tác của chính người dùng (đề xuất, cần chốt).
* **Acceptance Criteria**:
  * *Happy case*:
    * Thực hiện nhiều thao tác, nhấn `Ctrl+Z` / `Ctrl+Y`: Canvas quay lại / làm lại đúng từng bước.
    * Tạo snapshot, chỉnh sửa tiếp, rồi khôi phục snapshot: Canvas khớp với mốc đã chọn (AC-05).
  * *Validation*:
    * Tên snapshot vượt `60` ký tự: `"Tên bản snapshot không được vượt quá 60 ký tự."`
  * *Edge / Error case*:
    * Không còn bước để hoàn tác: nút Undo bị vô hiệu hóa.
    * Khôi phục snapshot khi người khác đang sửa trong phòng P2P: hiển thị cảnh báo `"Khôi phục sẽ ghi đè thay đổi hiện tại của phòng. Tiếp tục?"`, chỉ thực hiện khi xác nhận.

### FR-09. Export PDF — Should Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn xuất trang wireframe ra PDF, để gửi cho người không có FSD xem bản tĩnh.
* **Business Rules**:
  * Phạm vi xuất (`OQ-01` đã chốt): hỗ trợ xuất **1 trang hoặc nhiều trang PDF cùng lúc** với 3 lựa chọn: (1) xuất theo đối tượng/vùng đang chọn (`Selected`), (2) chọn cụ thể từng wireframe muốn xuất (checkbox chọn 1 hoặc nhiều frame), hoặc (3) xuất tất cả wireframe.
  * Kích thước trang PDF khớp với khung vẽ đang dùng; font tiếng Việt được nhúng đầy đủ vào PDF.
* **Acceptance Criteria**:
  * *Happy case*:
    * Xuất PDF theo đối tượng đang chọn, theo danh sách wireframe đã tick, hoặc toàn bộ: file PDF chứa đúng số trang tương ứng, vị trí, màu, kích thước và chữ tiếng Việt hiển thị đúng như trên Canvas.
  * *Validation*:
    * Trang hoặc vùng chọn không có nội dung: `"Trang không có nội dung để xuất."`
    * Chưa chọn đối tượng hoặc chưa tick wireframe nào khi xuất theo lựa chọn: `"Vui lòng chọn ít nhất một wireframe hoặc đối tượng để xuất."`
  * *Edge / Error case*:
    * Trang vượt giới hạn kích thước: `"Trang quá lớn để xuất PDF. Hãy thu nhỏ phạm vi xuất."`
    * Ghi file PDF thất bại: `"Không thể xuất file PDF. Kiểm tra dung lượng hoặc quyền ghi."`

### FR-10. Giao diện tối (Dark Mode) — Should Have

* **User Story**: Là Sinh viên IT hoặc Designer, tôi muốn chuyển sang giao diện tối, để làm việc thoải mái hơn khi thiếu sáng.
* **Business Rules**:
  * Có hai chế độ: Sáng (Light) và Tối (Dark), mặc định theo hệ điều hành (đề xuất).
  * Chế độ tối chỉ thay đổi giao diện ứng dụng (UI Shell & nền Canvas), **không** làm thay đổi màu `fill` / `color` của các `ShapeNode` trong tài liệu.
  * Lựa chọn được lưu cục bộ và giữ nguyên khi mở lại app.
* **Acceptance Criteria**:
  * *Happy case*:
    * Bật Dark Mode: toàn bộ giao diện chuyển tối; đóng và mở lại app vẫn giữ nguyên; màu các khối thiết kế không bị biến đổi.
  * *Edge / Error case*:
    * Không đọc được cấu hình đã lưu: dùng chế độ mặc định, không báo lỗi.
    * Xuất PNG khi đang ở Dark Mode: nền xuất tuân theo thiết lập `"Nền trong suốt"` hoặc nền trắng, không bị ám màu nền UI tối (đề xuất).

---

## Phần III. Ma trận phân quyền (RBAC Matrix)

* **Ký hiệu**:
  * ✅ **Được phép**
  * ❌ **Không được phép**
  * ⚠️ **Chỉ thao tác trên dữ liệu / không gian local của chính người dùng** (không tác động dữ liệu chung của phòng P2P)
* **Ánh xạ vai trò**:
  * **Owner**: Chủ file khi làm việc độc lập (Solo / Local-first) hoặc Chủ phòng P2P.
  * **Member**: Thành viên trong phòng P2P với quyền `Can edit`.
  * **Viewer**: Thành viên trong phòng P2P với quyền `Can view`.

### Nhóm 1. Quản lý file và trang chủ (Local-first)

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Truy cập ứng dụng & Trang chủ | ✅ | ✅ | ✅ |
| Xem & tìm kiếm danh sách board local | ✅ | ⚠️ | ⚠️ |
| Mở board có sẵn từ danh sách local | ✅ | ⚠️ | ⚠️ |
| Tạo / mở file `.fsd` bên trong Team Space | ✅ | ✅ | ❌ *(chỉ mở xem)* |
| Tạo board Wireframe mới (Local) | ✅ | ⚠️ | ⚠️ |
| Tạo file `.fsd` mới bên trong Team Space (Folder) | ✅ | ✅ | ❌ |
| Mở file `.fsd` từ máy | ✅ | ⚠️ | ⚠️ |

### Nhóm 2. Thiết kế và chỉnh sửa trên Canvas

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Xem nội dung, pan/zoom trên Canvas | ✅ | ✅ | ✅ |
| Xem & tìm kiếm 7 `ShapeNode` v1 | ✅ | ✅ | ✅ |
| Chọn đối tượng để xem thuộc tính (read-only) | ✅ | ✅ | ✅ |
| Copy đối tượng (vào clipboard cá nhân) | ✅ | ✅ | ✅ |
| Kéo thả, chỉnh sửa, Paste, Duplicate | ✅ | ✅ | ❌ |
| Group / Ungroup, Lock / Unlock, Hide / Show | ✅ | ✅ | ❌ |
| Thay đổi thứ tự lớp (`ReorderLayer`), Xóa | ✅ | ✅ | ❌ |

### Nhóm 3. Quản lý Layers

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Mở tab Layers & xem danh sách | ✅ | ✅ | ✅ |
| Chọn Layer / Group để định vị trên Canvas | ✅ | ✅ | ✅ |
| Khóa/Mở khóa, Ẩn/Hiện, đổi `zIndex` Layer | ✅ | ✅ | ❌ |

### Nhóm 4. Xuất dữ liệu (`.fsd` / `PDF` / `PNG`)

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Mở hộp thoại Xuất thiết kế | ✅ | ✅ | ✅ |
| Xuất `PNG` (Toàn bộ hoặc đang chọn) | ✅ | ✅ | ✅ |
| Xuất `PDF` (`Selected` / chọn từng wireframe / tất cả — `OQ-01`) | ✅ | ✅ | ✅ |
| Xuất file chuẩn `.fsd` (ZIP) về máy | ✅ | ⚠️ | ⚠️ |

### Nhóm 5. Chia sẻ, tham gia & phân quyền phòng P2P

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Bật P2P & tạo Team Space (Folder) + `joinCode` chung | ✅ | ❌ | ❌ |
| Sao chép lại / Tạo mới (thu hồi) `joinCode` của Team Space | ✅ | ❌ | ❌ |
| Cấp / thu hồi quyền `Can edit` ↔ `Can view` (cấp Team Space) | ✅ | ❌ | ❌ |
| Mời thành viên ra khỏi Team Space (`Kick`) | ✅ | ❌ | ❌ |
| Tắt chia sẻ / Đóng chế độ Team Space | ✅ | ❌ | ❌ |
| Tham gia Team Space (Folder) bằng `joinCode` | ✅ | ✅ | ✅ |

### Nhóm 6. Cộng tác, quản lý phiên P2P & Lịch sử phiên bản

| Hành động / Tính năng | Owner | Member | Viewer |
| -- | -- | -- | -- |
| Xem danh sách thành viên, con trỏ realtime | ✅ | ✅ | ✅ |
| Chỉnh sửa offline & tự đồng bộ CRDT khi online lại | ✅ | ✅ | ❌ |
| Giải quyết xung đột CRDT (Diff View / Tự động cập nhật hết) | ✅ | ✅ | ❌ |
| Undo / Redo thao tác cá nhân trong phiên | ✅ | ✅ | ❌ |
| Xem danh sách `DocumentSnapshot` | ✅ | ✅ | ✅ |
| Tạo mốc `DocumentSnapshot` | ✅ | ✅ | ❌ |
| Khôi phục `DocumentSnapshot` | ✅ | ⚠️ *(cần chốt)* | ❌ |
| Rời phòng P2P | ✅ | ✅ | ✅ |

---

## Phần IV. Danh sách các điểm đề xuất cần nhóm chốt trước khi nghiệm thu

| Mã | Mục liên quan | Giá trị đề xuất hiện tại | Ghi chú cần nhóm quyết định |
| -- | -- | -- | -- |
| **DC-01** | Luồng 2 (Tạo file) | Khung vẽ mặc định: `Trống`, `Desktop 1440`, `Mobile 390` | Chốt danh sách preset khung khởi tạo. |
| **DC-02** | Luồng 3 (Mở `.fsd`) | Giới hạn dung lượng file `.fsd` tối đa `20 MB` | Chốt ngưỡng dung lượng tối đa để tránh tràn RAM khi giải nén. |
| **DC-03** | FR-01 (Canvas) | Kích thước tối thiểu `8 × 8 px`; ảnh tối đa `10 MB` | Chốt ngưỡng kích thước nhỏ nhất và dung lượng ảnh. |
| **DC-04** | FR-02 (Local-first) | Tự động lưu trễ tối đa `2 giây`; tên `1–100` ký tự | Chốt tần suất auto-save và độ dài tên board. |
| **DC-05** | FR-04 (P2P) | Độ dài `joinCode`: `8` ký tự chữ và số | Chốt định dạng `joinCode` (và có hết hạn theo phiên hay không). |
| **DC-06** | FR-06 (Tiếng Việt) | Giới hạn nội dung mỗi khối chữ: `2.000` ký tự | Chốt giới hạn ký tự tối đa trên mỗi `ShapeNode`. |
| **DC-07** | FR-07 (Updater) | Kiểm tra cập nhật khi mở app & mỗi `24 giờ` | Chốt tần suất kiểm tra bản cập nhật Tauri Updater. |
| **DC-08** | FR-08 (History) | Undo tối đa `100` bước; tên Snapshot tối đa `60` ký tự; Undo P2P chỉ hoàn tác thao tác của chính user; quyền `Member` khi khôi phục Snapshot | Chốt cơ chế Undo trong P2P và ai được phép khôi phục Snapshot trong phòng. |
| **DC-09** | FR-10 (Dark Mode) | Mặc định theo hệ điều hành; xuất PNG không bị ám nền Dark Mode | Chốt hành vi mặc định và màu nền xuất PNG khi đang ở Dark Mode. |

---

### 4.5. FSD - Ràng buộc kỹ thuật, API bên thứ 3 & Milestone bàn giao
Source: https://linear.app/drawteam/document/fsd-rang-buoc-ky-thuat-api-ben-thu-3-and-milestone-ban-giao-00e317a8c20e

- **Tech Stack**: Tauri v2 (Rust), Vue 3 + Konva (`vue-konva`) + TypeScript + Tailwind CSS, `tauri-specta`, `loro` (`LoroDoc`, `LoroMap`, `LoroMovableList`, `Shallow Snapshot`), `iroh` (QUIC + community Relay/Discovery), File-based Storage (`atomic write` + `BLAKE3` `blobs/<asset_hash>`).
- **Distribution**: Windows (`.exe`/`.msi`) & macOS Apple Silicon (`.dmg`), Tauri Updater (`minisign`).
- **3 Sprints (15/12/2026 – 03/01/2027)**: Sprint 1 Walking Skeleton, Sprint 2 Core Stability & Collab, Sprint 3 Polish, Distribution & QA.

---

## 5. Linear Backlog & Current Status

| ID | Title | Status | Priority | Labels |
|---|---|---|---|---|
| DRA-2 | [FSD-01] Khởi tạo nền tảng dự án (Tauri + Vue 3 + Rust + CI cơ bản) _ Văn Đạt | Done | High | Feature |
| DRA-3 | [FSD-02] Thiết kế Data Contract & Schema tệp .fsd (manifest + document) _ Văn Đạt | Done | High | Feature |
| DRA-4 | [FSD-03] Xây dựng Canvas Engine (Pan/Zoom/Grid) & 7 khối Component v1 _ Minh Khoa | Todo | High | Feature |
| DRA-6 | [FSD-04] Xây dựng App Shell, Thanh công cụ 7 khối & Bảng thuộc tính _ Thư Lâm | Todo | High | Feature |
| DRA-7 | [FSD-05] Tích hợp loro CRDT (Shallow Snapshot) & Lưu trữ File-based Local-first _ Chí Trọng | Todo | High | Feature |
| DRA-8 | [FSD-06] Kết nối P2P (iroh + joinCode) & Đồng bộ vẽ + Con trỏ Realtime _ Chí Trọng | Todo | High | Feature |
| DRA-10 | [FSD-07] Xuất & Mở tệp .fsd (ZIP + manifest + document + assets) _ Văn Đạt | Todo | High | Feature |
| DRA-11 | [FSD-08] Chống hỏng dữ liệu khi Crash (Atomic/WAL) & Tự động Merge Offline _ Văn Đạt | Todo | High | Feature |
| DRA-12 | [FSD-09] Mạng P2P Full Mesh & Dynamic Introducer (No SPOF khi Host tắt) _ Chí Trọng | Todo | High | Feature |
| DRA-13 | [FSD-10] Chia sẻ joinCode, Danh sách Online & Phân quyền Can view / Can edit _ Chí Trọng | Todo | High | Feature |
| DRA-15 | [FSD-11] Gõ tiếng Việt (Telex/VNI) qua DOM Overlay & Tối ưu Canvas >= 200 elements _ Minh Khoa | Todo | High | Feature |
| DRA-17 | [FSD-12] Lịch sử phiên bản: Undo/Redo trong phiên & Auto-snapshot (Khôi phục) _ Văn Đạt | Todo | Medium | Feature |
| DRA-19 | [FSD-13] Xuất Wireframe PDF (1 hoặc nhiều trang) & Export Selected (PDF/PNG) _ Thư Lâm | Todo | Medium | Feature |
| DRA-20 | [FSD-14] Giao diện tối (Dark Mode) đồng bộ Vue UI & Canvas _ Thư Lâm | Todo | Medium | Feature |
| DRA-21 | [FSD-15] CI/CD Đóng gói (Win + macOS arm64), Auto-updater & Hướng dẫn cài đặt _ Văn Đạt | Todo | High | Feature |
| DRA-23 | [FSD-16] Kiểm thử E2E (7 AC), Chạy Demo Final & Ký duyệt MVP (4/4) _ Cả team (DRI: Văn Đạt) | Todo | High | Feature |
| DRA-24 | [FSD-17] Layer Panel, Lock/Unlock & Group/Ungroup (+ Shortcuts) _ Minh Khoa | Todo | Medium | Feature |
| DRA-25 | [FSD-18] Lập tài liệu Test Case & Viết Unit Test lõi Sprint 1 _ Văn Đạt | Todo | High | Feature |
| DRA-26 | [FSD-19] Sprint 1 Review & Chạy Demo Walking Skeleton _ Cả team (DRI: Văn Đạt) | Todo | High | Feature |
| DRA-27 | [FSD-20] Kiểm thử tích hợp, Unit Test & Regression Test Sprint 2 _ Văn Đạt | Todo | High | Feature |
| DRA-28 | [FSD-21] Sprint 2 Review & Chạy Demo Core Collaboration _ Cả team (DRI: Văn Đạt) | Todo | High | Feature |

---

## 6. Repository Structure, Config & CI

### Directory Tree

```text
.
./.DS_Store
./.prettierrc.json
./AGENTS.md
./CODING_STANDARDS.md
./GLOSSARY.md
./LICENSE
./README.md
./crates
./crates/fsd-contract
./crates/fsd-contract/Cargo.lock
./crates/fsd-contract/Cargo.toml
./crates/fsd-contract/src
./crates/fsd-contract/src/lib.rs
./crates/fsd-contract/tests
./crates/fsd-contract/tests/contract_tests.rs
./docs
./docs/adr
./docs/adr/0001-flat-shape-nodes-with-group-id.md
./docs/adr/0002-split-manifest-and-document-data-contract.md
./docs/agents
./docs/agents/domain.md
./docs/agents/issue-tracker.md
./docs/agents/triage-labels.md
./docs/test-cases.md
./eslint.config.js
./index.html
./package-lock.json
./package.json
./packages
./packages/contract
./packages/contract/package.json
./packages/contract/src
./packages/contract/src/index.ts
./packages/contract/tests
./packages/contract/tests/contract.test.ts
./packages/contract/tsconfig.json
./plans
./plans/plan.md
./public
./public/brand
./public/brand/logo-dark.png
./public/brand/logo-light-bg.png
./public/brand/logo-transparent.png
./schemas
./schemas/document.schema.json
./schemas/manifest.schema.json
./src
./src-tauri
./src-tauri/Cargo.lock
./src-tauri/Cargo.toml
./src-tauri/build.rs
./src-tauri/capabilities
./src-tauri/capabilities/default.json
./src-tauri/gen
./src-tauri/gen/schemas
./src-tauri/gen/schemas/acl-manifests.json
./src-tauri/gen/schemas/capabilities.json
./src-tauri/gen/schemas/desktop-schema.json
./src-tauri/gen/schemas/macOS-schema.json
./src-tauri/icons
./src-tauri/icons/128x128.png
./src-tauri/icons/128x128@2x.png
./src-tauri/icons/32x32.png
./src-tauri/icons/brand
./src-tauri/icons/icon.png
./src-tauri/rustfmt.toml
./src-tauri/src
./src-tauri/src/lib.rs
./src-tauri/src/main.rs
./src-tauri/tauri.conf.json
./src/App.vue
./src/adapters
./src/adapters/backendAdapter.ts
./src/adapters/mockAdapter.ts
./src/adapters/tauriAdapter.ts
./src/main.ts
./tsconfig.json
./vite.config.ts
```

### `package.json`

```json
{
  "name": "drawteam-fsd",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vue-tsc --noEmit && vite build",
    "lint": "eslint src packages/contract/src packages/contract/tests",
    "format:check": "prettier --check src packages/contract/src packages/contract/tests README.md",
    "test": "npm --prefix packages/contract test",
    "tauri": "tauri"
  },
  "dependencies": {
    "@drawteam/contract": "file:./packages/contract",
    "vue": "^3.5.13"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2.2.0",
    "@vitejs/plugin-vue": "^5.2.1",
    "eslint": "^9.17.0",
    "prettier": "^3.4.2",
    "typescript": "^5.7.2",
    "typescript-eslint": "^8.18.0",
    "vite": "^6.0.5",
    "vue-tsc": "^2.2.0"
  }
}
```

### `crates/fsd-contract/Cargo.toml`

```toml
[package]
name = "fsd-contract"
version = "0.1.0"
edition = "2021"
description = "Shared Data Contract & Schema types for DrawTeam (.fsd manifest, document, commands, deltas, and ephemeral payloads)"

[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
specta = { version = "2.0.0-rc.21", features = ["derive"] }
```

### `src-tauri/Cargo.toml`

```toml
[package]
name = "drawteam-fsd-app"
version = "0.1.0"
description = "DrawTeam (FSD) local-first & P2P collaborative wireframe desktop app"
edition = "2021"

[lib]
name = "drawteam_fsd_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
fsd-contract = { path = "../crates/fsd-contract" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tauri = { version = "2", features = [] }
```

### `src-tauri/tauri.conf.json`

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "DrawTeam",
  "version": "0.1.0",
  "identifier": "com.drawteam.fsd",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "DrawTeam (FSD)",
        "width": 1280,
        "height": 800,
        "resizable": true
      }
    ]
  },
  "bundle": {
    "active": false
  }
}
```

### `.github/workflows/ci.yml`

```yaml
name: CI

on:
  pull_request:
    branches: [main]
  push:
    branches: [main]

jobs:
  web:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
      - run: npm ci
      - run: npm run lint
      - run: npm run format:check
      - run: npm test
      - run: npm run build

  rust:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --manifest-path crates/fsd-contract/Cargo.toml -- --check
      - run: cargo clippy --manifest-path crates/fsd-contract/Cargo.toml --all-targets -- -D warnings
      - run: cargo test --manifest-path crates/fsd-contract/Cargo.toml
```

---

## 7. Data Contract (Single Source of Truth)

### `schemas/manifest.schema.json`

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://drawteam.local/schemas/manifest.schema.json",
  "title": "BoardMeta (manifest.json)",
  "description": "Metadata for a .fsd board archive, stored in manifest.json for fast Home screen listing.",
  "type": "object",
  "additionalProperties": false,
  "required": [
    "id",
    "title",
    "schemaVersion",
    "appVersion",
    "createdAt",
    "updatedAt"
  ],
  "properties": {
    "id": {
      "type": "string",
      "minLength": 1,
      "description": "Unique board identifier."
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "description": "Display title of the board."
    },
    "schemaVersion": {
      "type": "integer",
      "minimum": 1,
      "description": "FSD data contract schema version."
    },
    "appVersion": {
      "type": "string",
      "minLength": 1,
      "description": "Application version that last wrote this manifest."
    },
    "createdAt": {
      "type": "string",
      "format": "date-time",
      "description": "ISO-8601 creation timestamp."
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time",
      "description": "ISO-8601 last-modified timestamp."
    }
  }
}
```

### `schemas/document.schema.json`

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://drawteam.local/schemas/document.schema.json",
  "title": "BoardDocument (document.json)",
  "description": "Persistent canvas document stored in document.json inside a .fsd archive.",
  "type": "object",
  "additionalProperties": false,
  "required": ["nodes", "snapshots"],
  "properties": {
    "nodes": {
      "type": "array",
      "items": { "$ref": "#/$defs/ShapeNode" }
    },
    "snapshots": {
      "type": "array",
      "items": { "$ref": "#/$defs/DocumentSnapshot" }
    }
  },
  "$defs": {
    "ShapeKind": {
      "type": "string",
      "enum": [
        "frame",
        "rect",
        "text",
        "button",
        "input",
        "image",
        "navbar"
      ]
    },
    "ShapeStyle": {
      "type": "object",
      "additionalProperties": false,
      "required": [
        "strokeWidth",
        "borderRadius",
        "fontSize",
        "opacity"
      ],
      "properties": {
        "fill": { "type": ["string", "null"] },
        "stroke": { "type": ["string", "null"] },
        "strokeWidth": { "type": "number", "minimum": 0 },
        "borderRadius": { "type": "number", "minimum": 0 },
        "fontSize": { "type": "number", "minimum": 1 },
        "color": { "type": ["string", "null"] },
        "opacity": { "type": "number", "minimum": 0, "maximum": 1 }
      }
    },
    "ShapeNode": {
      "type": "object",
      "additionalProperties": false,
      "required": [
        "id",
        "kind",
        "x",
        "y",
        "width",
        "height",
        "rotation",
        "zIndex",
        "style",
        "locked",
        "visible",
        "name"
      ],
      "properties": {
        "id": { "type": "string", "minLength": 1 },
        "kind": { "$ref": "#/$defs/ShapeKind" },
        "x": { "type": "number" },
        "y": { "type": "number" },
        "width": { "type": "number", "minimum": 0 },
        "height": { "type": "number", "minimum": 0 },
        "rotation": { "type": "number", "default": 0 },
        "zIndex": { "type": "integer" },
        "style": { "$ref": "#/$defs/ShapeStyle" },
        "locked": { "type": "boolean" },
        "visible": { "type": "boolean" },
        "groupId": { "type": ["string", "null"] },
        "name": { "type": "string" },
        "text": { "type": ["string", "null"] },
        "assetRef": { "type": ["string", "null"] }
      }
    },
    "DocumentSnapshot": {
      "type": "object",
      "additionalProperties": false,
      "required": ["id", "createdAt"],
      "properties": {
        "id": { "type": "string", "minLength": 1 },
        "createdAt": { "type": "string", "format": "date-time" },
        "label": { "type": ["string", "null"] }
      }
    }
  }
}
```

### `packages/contract/src/index.ts`

```ts
export const INVALID_FSD_MESSAGE = "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!" as const;

export const CURRENT_SCHEMA_VERSION = 1 as const;

export const SHAPE_KINDS = ["frame", "rect", "text", "button", "input", "image", "navbar"] as const;

export type ShapeKind = (typeof SHAPE_KINDS)[number];

export interface ShapeStyle {
  fill?: string | null;
  stroke?: string | null;
  strokeWidth: number;
  borderRadius: number;
  fontSize: number;
  color?: string | null;
  opacity: number;
}

export interface ShapeNode {
  id: string;
  kind: ShapeKind;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  zIndex: number;
  style: ShapeStyle;
  locked: boolean;
  visible: boolean;
  groupId?: string | null;
  name: string;
  text?: string | null;
  assetRef?: string | null;
}

export interface BoardMeta {
  id: string;
  title: string;
  schemaVersion: number;
  appVersion: string;
  createdAt: string;
  updatedAt: string;
}

export interface DocumentSnapshot {
  id: string;
  createdAt: string;
  label?: string | null;
}

export interface BoardDocument {
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
}

export interface BoardSnapshot {
  meta: BoardMeta;
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
}

export interface ShapeStylePatch {
  fill?: string | null;
  stroke?: string | null;
  strokeWidth?: number;
  borderRadius?: number;
  fontSize?: number;
  color?: string | null;
  opacity?: number;
}

export interface ShapePropsPatch {
  style?: ShapeStylePatch;
  locked?: boolean;
  visible?: boolean;
  name?: string;
  text?: string | null;
  assetRef?: string | null;
}

export interface ShapeTransform {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
}

export type BoardCommand =
  | { type: "CreateShape"; node: ShapeNode }
  | { type: "CommitTransform"; transforms: ShapeTransform[] }
  | { type: "UpdateProps"; id: string; patch: ShapePropsPatch }
  | { type: "DeleteShapes"; ids: string[] }
  | { type: "ReorderLayer"; id: string; zIndex: number }
  | { type: "Group"; ids: string[]; groupId?: string | null }
  | { type: "Ungroup"; groupId: string };

export interface BoardDelta {
  added: ShapeNode[];
  updated: ShapeNode[];
  removedIds: string[];
}

export interface CursorPoint {
  x: number;
  y: number;
}

export interface DraggingGhost {
  id: string;
  x: number;
  y: number;
  width?: number | null;
  height?: number | null;
  rotation?: number | null;
}

export interface EphemeralPayload {
  peerId: string;
  peerName: string;
  cursor: CursorPoint | null;
  selectedIds: string[];
  draggingGhost?: DraggingGhost[] | null;
}

export interface ContractError {
  code: "INVALID_FSD_MANIFEST" | "INVALID_FSD_DOCUMENT";
  message: string;
  detail: string;
}
```

### `crates/fsd-contract/src/lib.rs`

```rust
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fmt;

/// Error message required by DRA-3 AC2 when a `.fsd` manifest is invalid or corrupted.
pub const INVALID_FSD_MESSAGE: &str = "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!";

/// Minimum supported `schemaVersion` for `.fsd` manifests.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Machine-readable contract validation error returned to Tauri IPC callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractError {
    pub code: &'static str,
    pub message: &'static str,
    pub detail: String,
}

impl ContractError {
    pub fn invalid_manifest(detail: impl Into<String>) -> Self {
        Self {
            code: "INVALID_FSD_MANIFEST",
            message: INVALID_FSD_MESSAGE,
            detail: detail.into(),
        }
    }

    pub fn invalid_document(detail: impl Into<String>) -> Self {
        Self {
            code: "INVALID_FSD_DOCUMENT",
            message: INVALID_FSD_MESSAGE,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.code, self.message, self.detail)
    }
}

impl std::error::Error for ContractError {}

/// Supported v1 wireframe block kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    Frame,
    Rect,
    Text,
    Button,
    Input,
    Image,
    Navbar,
}

/// Visual styling properties shared across all v1 `ShapeNode` variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeStyle {
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    pub stroke_width: f64,
    pub border_radius: f64,
    pub font_size: f64,
    #[serde(default)]
    pub color: Option<String>,
    pub opacity: f64,
}

/// A single flat wireframe node rendered on Konva and stored in `document.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeNode {
    pub id: String,
    pub kind: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub rotation: f64,
    pub z_index: i32,
    pub style: ShapeStyle,
    pub locked: bool,
    pub visible: bool,
    #[serde(default)]
    pub group_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub asset_ref: Option<String>,
}

/// Lightweight board metadata stored in `manifest.json` for fast Home listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardMeta {
    pub id: String,
    pub title: String,
    pub schema_version: u32,
    pub app_version: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Saved point-in-time snapshot entry inside `document.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentSnapshot {
    pub id: String,
    pub created_at: String,
    #[serde(default)]
    pub label: Option<String>,
}

/// Persistent canvas content stored in `document.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardDocument {
    pub nodes: Vec<ShapeNode>,
    pub snapshots: Vec<DocumentSnapshot>,
}

/// Full runtime IPC payload sent from Rust to Vue when opening a board.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
    pub meta: BoardMeta,
    pub nodes: Vec<ShapeNode>,
    pub snapshots: Vec<DocumentSnapshot>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// Partial style patch used by `ShapePropsPatch`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShapeStylePatch {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub fill: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub stroke: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub color: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
}

/// Partial property patch used by `BoardCommand::UpdateProps`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShapePropsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ShapeStylePatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub text: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub asset_ref: Option<Option<String>>,
}

/// Geometry snapshot of a single shape committed on `dragend`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShapeTransform {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
}

/// Durable state mutations dispatched from Vue to the Rust command dispatcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "PascalCase")]
pub enum BoardCommand {
    #[serde(rename_all = "camelCase")]
    CreateShape { node: ShapeNode },
    #[serde(rename_all = "camelCase")]
    CommitTransform { transforms: Vec<ShapeTransform> },
    #[serde(rename_all = "camelCase")]
    UpdateProps { id: String, patch: ShapePropsPatch },
    #[serde(rename_all = "camelCase")]
    DeleteShapes { ids: Vec<String> },
    #[serde(rename_all = "camelCase")]
    ReorderLayer { id: String, z_index: i32 },
    #[serde(rename_all = "camelCase")]
    Group {
        ids: Vec<String>,
        #[serde(default)]
        group_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Ungroup { group_id: String },
}

/// Incremental state delta emitted from Rust to Vue during runtime sync.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardDelta {
    #[serde(default)]
    pub added: Vec<ShapeNode>,
    #[serde(default)]
    pub updated: Vec<ShapeNode>,
    #[serde(default)]
    pub removed_ids: Vec<String>,
}

/// 2D pointer coordinates for ephemeral peer presence.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorPoint {
    pub x: f64,
    pub y: f64,
}

/// Lightweight drag preview broadcast over P2P before `CommitTransform`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraggingGhost {
    pub id: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub rotation: Option<f64>,
}

/// Transient peer presence state emitted to Vue without persistence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralPayload {
    pub peer_id: String,
    pub peer_name: String,
    #[serde(default)]
    pub cursor: Option<CursorPoint>,
    #[serde(default)]
    pub selected_ids: Vec<String>,
    #[serde(default)]
    pub dragging_ghost: Option<Vec<DraggingGhost>>,
}

/// Parses and validates `manifest.json` (`BoardMeta`).
///
/// Rejects missing `schemaVersion`, version `0`, unknown fields, or empty/malformed metadata
/// with `INVALID_FSD_MANIFEST` and the user-facing error message.
pub fn parse_manifest(json: &str) -> Result<BoardMeta, ContractError> {
    let meta: BoardMeta = serde_json::from_str(json)
        .map_err(|err| ContractError::invalid_manifest(err.to_string()))?;

    if meta.schema_version < CURRENT_SCHEMA_VERSION {
        return Err(ContractError::invalid_manifest(format!(
            "schemaVersion must be >= {CURRENT_SCHEMA_VERSION}, got {}",
            meta.schema_version
        )));
    }
    if meta.id.trim().is_empty()
        || meta.title.trim().is_empty()
        || meta.app_version.trim().is_empty()
        || !meta.created_at.contains('T')
        || !meta.updated_at.contains('T')
    {
        return Err(ContractError::invalid_manifest(
            "Required manifest fields must be valid and non-empty",
        ));
    }

    Ok(meta)
}

/// Parses and validates `document.json` (`BoardDocument`).
pub fn parse_document(json: &str) -> Result<BoardDocument, ContractError> {
    let doc: BoardDocument = serde_json::from_str(json)
        .map_err(|err| ContractError::invalid_document(err.to_string()))?;

    for node in &doc.nodes {
        validate_shape_node(node)?;
    }

    Ok(doc)
}

fn validate_shape_node(node: &ShapeNode) -> Result<(), ContractError> {
    if node.id.trim().is_empty() {
        return Err(ContractError::invalid_document(
            "ShapeNode.id must not be empty",
        ));
    }
    if node.width < 0.0 || node.height < 0.0 {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' has negative dimensions",
            node.id
        )));
    }
    if node.style.stroke_width < 0.0 || node.style.border_radius < 0.0 || node.style.font_size < 1.0
    {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' has invalid style metrics",
            node.id
        )));
    }
    if !(0.0..=1.0).contains(&node.style.opacity) {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' opacity must be between 0.0 and 1.0",
            node.id
        )));
    }
    Ok(())
}
```

---

## 8. Current Implementation (Frontend & Rust Backend)

### `src/adapters/backendAdapter.ts`

```ts
import type {
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  EphemeralPayload,
} from "@drawteam/contract";

export type BoardDeltaListener = (delta: BoardDelta) => void;
export type EphemeralListener = (payload: EphemeralPayload) => void;
export type Unsubscribe = () => void;

export interface BackendAdapter {
  readonly mode: "tauri" | "mock";
  listBoards(): Promise<BoardMeta[]>;
  openBoard(boardId: string): Promise<BoardSnapshot>;
  dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot>;
  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe>;
  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe>;
}
```

### `src/adapters/tauriAdapter.ts`

```ts
import type {
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  EphemeralPayload,
} from "@drawteam/contract";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  Unsubscribe,
} from "./backendAdapter";

interface TauriInternals {
  invoke?: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
  transformCallback?: (callback: (data: unknown) => void, once?: boolean) => number;
}

interface TauriEventPayload<T> {
  payload: T;
}

function getTauriInvoke(): NonNullable<TauriInternals["invoke"]> {
  const internals = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (!internals?.invoke) {
    throw new Error("Tauri IPC runtime is unavailable; use MockAdapter in browser/test mode.");
  }
  return internals.invoke;
}

async function listenTauriEvent<T>(
  eventName: string,
  handler: (value: T) => void
): Promise<Unsubscribe> {
  const internals = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (!internals?.invoke || !internals.transformCallback) {
    throw new Error("Tauri event bridge is unavailable.");
  }
  const callbackId = internals.transformCallback((raw: unknown) => {
    const wrapped = raw as TauriEventPayload<T>;
    if (wrapped && "payload" in wrapped) {
      handler(wrapped.payload);
    }
  });
  const unlistenId = await internals.invoke<number>("plugin:event|listen", {
    event: eventName,
    handler: callbackId,
  });
  return () => {
    void internals.invoke?.("plugin:event|unlisten", {
      event: eventName,
      eventId: unlistenId,
    });
  };
}

export class TauriAdapter implements BackendAdapter {
  readonly mode = "tauri" as const;

  async listBoards(): Promise<BoardMeta[]> {
    return getTauriInvoke()<BoardMeta[]>("list_boards");
  }

  async openBoard(boardId: string): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("open_board", { boardId });
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("dispatch_command", { boardId, command });
  }

  async subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return listenTauriEvent<BoardDelta>(`fsd://board/${boardId}/delta`, listener);
  }

  async subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return listenTauriEvent<EphemeralPayload>(`fsd://board/${boardId}/ephemeral`, listener);
  }
}
```

### `src/adapters/mockAdapter.ts`

```ts
import {
  CURRENT_SCHEMA_VERSION,
  type BoardCommand,
  type BoardDelta,
  type BoardMeta,
  type BoardSnapshot,
  type ShapeNode,
  type ShapeTransform,
} from "@drawteam/contract";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  Unsubscribe,
} from "./backendAdapter";

const DEFAULT_BOARD_ID = "board-starter";

function createStarterSnapshot(): BoardSnapshot {
  const now = new Date().toISOString();
  return {
    meta: {
      id: DEFAULT_BOARD_ID,
      title: "Starter Wireframe",
      schemaVersion: CURRENT_SCHEMA_VERSION,
      appVersion: "0.1.0",
      createdAt: now,
      updatedAt: now,
    },
    nodes: [],
    snapshots: [],
  };
}

function applyCommand(nodes: ShapeNode[], command: BoardCommand): ShapeNode[] {
  switch (command.type) {
    case "CreateShape":
      return [...nodes, command.node];
    case "CommitTransform": {
      const byId = new Map<string, ShapeTransform>(
        command.transforms.map((item) => [item.id, item])
      );
      return nodes.map((item) => {
        const next = byId.get(item.id);
        return next
          ? {
              ...item,
              x: next.x,
              y: next.y,
              width: next.width,
              height: next.height,
              rotation: next.rotation,
            }
          : item;
      });
    }
    case "UpdateProps":
      return nodes.map((item) =>
        item.id === command.id
          ? {
              ...item,
              name: command.patch.name ?? item.name,
              locked: command.patch.locked ?? item.locked,
              visible: command.patch.visible ?? item.visible,
              text: command.patch.text !== undefined ? command.patch.text : item.text,
              assetRef:
                command.patch.assetRef !== undefined ? command.patch.assetRef : item.assetRef,
              style: command.patch.style ? { ...item.style, ...command.patch.style } : item.style,
            }
          : item
      );
    case "DeleteShapes": {
      const targets = new Set(command.ids);
      return nodes.filter((item) => !targets.has(item.id));
    }
    case "ReorderLayer":
      return nodes.map((item) =>
        item.id === command.id ? { ...item, zIndex: command.zIndex } : item
      );
    case "Group": {
      const targets = new Set(command.ids);
      const groupId = command.groupId ?? `group-${Date.now()}`;
      return nodes.map((item) => (targets.has(item.id) ? { ...item, groupId } : item));
    }
    case "Ungroup":
      return nodes.map((item) =>
        item.groupId === command.groupId ? { ...item, groupId: null } : item
      );
  }
}

export class MockAdapter implements BackendAdapter {
  readonly mode = "mock" as const;
  private readonly snapshots = new Map<string, BoardSnapshot>();
  private readonly deltaListeners = new Set<BoardDeltaListener>();
  private readonly ephemeralListeners = new Set<EphemeralListener>();

  constructor(initial?: BoardSnapshot) {
    const starter = initial ?? createStarterSnapshot();
    this.snapshots.set(starter.meta.id, starter);
  }

  async listBoards(): Promise<BoardMeta[]> {
    return Array.from(this.snapshots.values()).map((snap) => snap.meta);
  }

  async openBoard(boardId: string): Promise<BoardSnapshot> {
    const existing = this.snapshots.get(boardId);
    if (!existing) {
      throw new Error(`Board not found: ${boardId}`);
    }
    return existing;
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const current = await this.openBoard(boardId);
    const nextNodes = applyCommand(current.nodes, command);
    const updated: BoardSnapshot = {
      ...current,
      meta: {
        ...current.meta,
        updatedAt: new Date().toISOString(),
      },
      nodes: nextNodes,
    };
    this.snapshots.set(boardId, updated);
    const delta: BoardDelta = {
      added: command.type === "CreateShape" ? [command.node] : [],
      updated: command.type === "CreateShape" || command.type === "DeleteShapes" ? [] : nextNodes,
      removedIds: command.type === "DeleteShapes" ? command.ids : [],
    };
    for (const listener of this.deltaListeners) {
      listener(delta);
    }
    return updated;
  }

  async subscribeDelta(_boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    this.deltaListeners.add(listener);
    return () => {
      this.deltaListeners.delete(listener);
    };
  }

  async subscribeEphemeral(_boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    this.ephemeralListeners.add(listener);
    return () => {
      this.ephemeralListeners.delete(listener);
    };
  }
}
```

### `src/App.vue`

```vue
<script setup lang="ts">
import { onMounted, ref } from "vue";
import { SHAPE_KINDS, type BoardMeta } from "@drawteam/contract";
import { MockAdapter } from "./adapters/mockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter } from "./adapters/backendAdapter";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new MockAdapter();

const boards = ref<BoardMeta[]>([]);
const errorMessage = ref<string | null>(null);

onMounted(async () => {
  try {
    boards.value = await adapter.listBoards();
  } catch (err: unknown) {
    errorMessage.value = err instanceof Error ? err.message : "Không thể tải danh sách board.";
  }
});
</script>

<template>
  <main class="fsd-shell">
    <header class="fsd-header">
      <h1>DrawTeam (FSD)</h1>
      <span class="fsd-badge">Adapter: {{ adapter.mode }}</span>
    </header>
    <p v-if="errorMessage" role="alert" class="fsd-error">{{ errorMessage }}</p>
    <section class="fsd-meta">
      <p>Khối v1 hỗ trợ: {{ SHAPE_KINDS.join(", ") }}</p>
      <p>Số board hiện có: {{ boards.length }}</p>
    </section>
  </main>
</template>

<style scoped>
.fsd-shell {
  font-family:
    system-ui,
    -apple-system,
    sans-serif;
  padding: 24px;
}
.fsd-header {
  display: flex;
  align-items: center;
  gap: 12px;
}
.fsd-error {
  color: #b91c1c;
}
</style>
```

### `src-tauri/src/lib.rs`

```rust
pub fn list_boards_impl() -> Result<Vec<fsd_contract::BoardMeta>, String> {
    Ok(Vec::new())
}

pub fn open_board_impl(board_id: String) -> Result<fsd_contract::BoardSnapshot, String> {
    Err(format!("Board not found: {board_id}"))
}

pub fn dispatch_command_impl(
    board_id: String,
    _command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    Err(format!("Board not found: {board_id}"))
}

#[tauri::command]
fn list_boards() -> Result<Vec<fsd_contract::BoardMeta>, String> {
    list_boards_impl()
}

#[tauri::command]
fn open_board(board_id: String) -> Result<fsd_contract::BoardSnapshot, String> {
    open_board_impl(board_id)
}

#[tauri::command]
fn dispatch_command(
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    dispatch_command_impl(board_id, command)
}

pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_boards,
            open_board,
            dispatch_command
        ])
        .run(tauri::generate_context!());
    if let Err(err) = app {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
```

---

## 9. QA & Test Cases

# Bộ Test Case MVP v1 — DrawTeam (FSD)

Tài liệu chuẩn hóa **37 kịch bản kiểm thử (`TC-01` → `TC-37`)** cho toàn bộ MVP v1, chia theo 3 Sprint (`DRA-25`, `DRA-27`, `DRA-23`) và ánh xạ tới `AC-01` → `AC-07`, `FR-01` → `FR-10`, phạm vi 7 khối v1 (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).

> **Ghi chú quy trình (Spec-first):** Bộ Test Case được viết **trước** dựa trên PRD, User Flows/AC, `schemas/` và `ADR-0001` để đội ngũ code bám sát kết quả mong đợi. Hiện tại mới chạy được unit test Schema/Contract (`DRA-3`); các test case tính năng giữ trạng thái `Chưa chạy` cho đến khi code backend/frontend tương ứng được merge.

---

## Ánh xạ Acceptance Criteria (`AC-01` → `AC-07`)

| AC | Nội dung tiêu chí nghiệm thu | Test ID liên quan |
|---|---|---|
| `AC-01` | Hiệu năng Realtime & LAN (`< 100ms` cursor, `< 1s` data, `< 50ms` LAN) | `TC-19`, `TC-23`, `TC-24` |
| `AC-02` | Độ bền vững P2P Room/Mesh (No SPOF & đồng bộ `loro` CRDT + Diff View) | `TC-17`, `TC-18`, `TC-25` |
| `AC-03` | Lưu trữ Local-first & Chống hỏng dữ liệu (Crash Safety) | `TC-01`, `TC-02`, `TC-03`, `TC-04`, `TC-16` |
| `AC-04` | Xuất & Mở tệp định dạng `.fsd` (`manifest.json` với `schemaVersion`, `document.json`, `assets/`) | `TC-11`, `TC-12`, `TC-13`, `TC-14`, `TC-15` |
| `AC-05` | Undo/Redo & Snapshot Version History | `TC-29`, `TC-30`, `TC-31` |
| `AC-06` | Hiệu năng Canvas (`>= 200` phần tử, 7 khối v1) & Tiếng Việt (`Telex` / `VNI`) | `TC-05`, `TC-06`, `TC-07`, `TC-08`, `TC-09`, `TC-10`, `TC-28` |
| `AC-07` | Bảo mật `joinCode` & Phân quyền Team Space (`Can view` chặn ghi / `Can edit`) | `TC-20`, `TC-21`, `TC-22`, `TC-26`, `TC-27` |

---

## Phần A — Sprint 1: Walking Skeleton (`TC-01` → `TC-24`, phục vụ `DRA-25`)

### Nhóm 1. Trang chủ (Home) & Lưu trữ Local-first

#### TC-01 — Mở ứng dụng offline & hiển thị 2 không gian Solo / Team Space (`AC-03`)
- **Tiền điều kiện:** Ứng dụng chạy local, không có kết nối Internet hoặc server trung tâm.
- **Các bước thực hiện:** Mở ứng dụng -> quan sát màn hình Home.
- **Kết quả mong đợi:** Hiển thị không lỗi mạng; tách rõ 2 khu vực **Solo (Local)** và **Team Space (Folder)**; trả về danh sách rỗng `[]` kèm CTA tạo mới khi chưa có dữ liệu.

#### TC-02 — Tạo board mới hợp lệ trong Solo (`AC-03`)
- **Tiền điều kiện:** Đang ở màn hình Home với `schemaVersion = 1`.
- **Các bước thực hiện:** Nhập tiêu đề board hợp lệ (1–100 ký tự) -> chọn khung khởi tạo -> xác nhận tạo.
- **Kết quả mong đợi:** Board xuất hiện trong danh sách với `id`, `title`, `schemaVersion: 1`, `createdAt`, `updatedAt` hợp lệ và mở vào Editor.

#### TC-03 — Validation tên board/file không hợp lệ (`AC-03`)
- **Tiền điều kiện:** Đang mở hộp thoại Tạo file mới.
- **Các bước thực hiện:** Lần lượt thử: (a) để trống tên, (b) nhập > 100 ký tự, (c) nhập ký tự cấm (`/ : * ? " < > |`).
- **Kết quả mong đợi:** Chặn tạo và hiển thị đúng thông báo: (a) `"Tên file không được để trống."`, (b) `"Tên file không được vượt quá 100 ký tự."`, (c) `"Tên file chứa ký tự không được phép."`.

#### TC-04 — Lưu local-first & đọc lại sau khi đóng mở ứng dụng (`AC-03`)
- **Tiền điều kiện:** Board đã chỉnh sửa trên máy local.
- **Các bước thực hiện:** Chờ auto-save (`<= 2s`) -> đóng app -> mở lại app offline -> mở lại board.
- **Kết quả mong đợi:** Mọi thay đổi trên board được khôi phục nguyên vẹn, trạng thái hiển thị `"Đã lưu"`.

---

### Nhóm 2. Canvas, 7 khối v1, Properties Panel & Tiếng Việt

#### TC-05 — Kéo thả đủ 7 khối v1 trên Canvas (`AC-06`)
- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit`.
- **Các bước thực hiện:** Kéo thả lần lượt 7 khối: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`.
- **Kết quả mong đợi:** Cả 7 khối hiển thị trên Canvas và lưu phẳng trong `document.json` (`nodes`) với `kind`, `x`, `y`, `width`, `height`, `zIndex`, `visible: true`, `locked: false` (không có `parentId` hay cây lồng nhau).

#### TC-06 — Di chuyển, resize & cập nhật 2 chiều Properties Panel (`AC-06`)
- **Tiền điều kiện:** Khối `rect` hoặc `frame` tồn tại trên board và `locked: false`.
- **Các bước thực hiện:** Kéo/cập nhật `(x, y)` trên Canvas -> nhập `Width = 240`, `Height = 48` ở Properties Panel -> thử nhập kích thước `< 8 px`.
- **Kết quả mong đợi:** Canvas và Properties Panel đồng bộ 2 chiều tức thì; nhập `< 8 px` bị chặn và báo `"Kích thước tối thiểu là 8 px."`.

#### TC-07 — Xóa khối mở khóa & chặn thao tác trên khối bị khóa (`AC-06`)
- **Tiền điều kiện:** Có 1 khối mở khóa và 1 khối có `locked: true`.
- **Các bước thực hiện:** Xóa khối mở khóa -> thử di chuyển/sửa/xóa khối có `locked: true`.
- **Kết quả mong đợi:** Khối mở khóa bị xóa khỏi `nodes`; khối bị khóa bị chặn thao tác và báo `"Đối tượng đang bị khóa, không thể chỉnh sửa."`.

#### TC-08 — Validation khối `image` (`AC-06`)
- **Tiền điều kiện:** Đang thêm khối `image` vào Canvas.
- **Các bước thực hiện:** Thử chèn: (a) ảnh `PNG`/`JPG`/`WEBP` `<= 10 MB`, (b) tệp sai định dạng (`.gif`/`.svg`), (c) ảnh `> 10 MB`.
- **Kết quả mong đợi:** (a) Hiển thị đúng tỷ lệ và lưu vào `assets/`; (b) báo `"Định dạng ảnh không được hỗ trợ. Chọn PNG, JPG hoặc WEBP."`; (c) báo `"Ảnh vượt quá 10 MB."`.

#### TC-09 — Gõ tiếng Việt Telex & VNI qua IME hệ điều hành (`AC-06`)
- **Tiền điều kiện:** Đang chỉnh sửa văn bản của khối `text`, `button`, `input`, hoặc `navbar` bằng bộ gõ Telex/VNI (UniKey/EVKey/macOS IME).
- **Các bước thực hiện:** Gõ `tieengs Vieetj` (Telex) và `tie62ng Vie65t` (VNI) -> click ra ngoài (blur) khi kết thúc hoặc đang composition.
- **Kết quả mong đợi:** Hiển thị đúng `"tiếng Việt"`, không lặp ký tự gốc, không rớt dấu khi blur; vượt `2.000` ký tự báo `"Nội dung không được vượt quá 2.000 ký tự."`.

#### TC-10 — Render mượt Canvas với `>= 200` phần tử (`AC-06`)
- **Tiền điều kiện:** Board chứa tối thiểu `200` `ShapeNode` thuộc 7 loại v1.
- **Các bước thực hiện:** Pan, zoom, chọn phần tử và gõ tiếng Việt trên Canvas.
- **Kết quả mong đợi:** Tương tác phản hồi mượt, không đứng khung hình hoặc mất ký tự.

---

### Nhóm 3. Định dạng `.fsd` ZIP & Schema Contract

#### TC-11 — Round-trip xuất & nhập gói `.fsd` hợp lệ (`AC-04`)
- **Tiền điều kiện:** Board có đủ 7 khối v1, `BoardMeta` hợp lệ, `snapshots` và ảnh trong `assets/`.
- **Các bước thực hiện:** Xuất ra gói `.fsd` (ZIP gồm `manifest.json`, `document.json`, `assets/`) -> mở lại trên máy khác hoặc phiên mới.
- **Kết quả mong đợi:** Toàn bộ `BoardMeta`, `BoardDocument`, 7 khối và `assetRef` khôi phục nguyên vẹn.

#### TC-12 — Từ chối `.fsd` thiếu `manifest.json` hoặc JSON hỏng (`AC-04`)
- **Tiền điều kiện:** Có tệp `.fsd` thiếu `manifest.json` hoặc bị hỏng cấu trúc ZIP/JSON.
- **Các bước thực hiện:** Thực hiện mở/import tệp `.fsd`.
- **Kết quả mong đợi:** Chặn mở và báo `"File .fsd thiếu manifest.json."` hoặc `"Không thể mở file. File có thể bị hỏng hoặc không đúng định dạng .fsd."`.

#### TC-13 — Từ chối `.fsd` có `schemaVersion` mới hơn app hỗ trợ (`AC-04`)
- **Tiền điều kiện:** `manifest.json` có `schemaVersion` lớn hơn phiên bản hiện tại của ứng dụng.
- **Các bước thực hiện:** Thực hiện mở/import tệp `.fsd`.
- **Kết quả mong đợi:** Chặn mở và báo `"File được tạo bằng phiên bản FSD mới hơn. Vui lòng cập nhật ứng dụng."`.

#### TC-14 — Từ chối `document.json` sai schema hoặc chứa khối ngoài v1 (`AC-04`)
- **Tiền điều kiện:** `document.json` có trường thừa hoặc `kind` ngoài 7 khối v1 (ví dụ `table`, `line`).
- **Các bước thực hiện:** Thực hiện parse/import `document.json`.
- **Kết quả mong đợi:** Parse thất bại rõ ràng, không nạp dữ liệu sai cấu trúc vào state hiện tại.

#### TC-15 — Mở `.fsd` bị thiếu ảnh trong `assets/` (`AC-04`)
- **Tiền điều kiện:** Tệp `.fsd` hợp lệ nhưng thiếu 1 tệp ảnh được tham chiếu bởi `assetRef` trong `assets/`.
- **Các bước thực hiện:** Mở tệp `.fsd` trong ứng dụng.
- **Kết quả mong đợi:** Mở file vẫn thành công; khối `image` bị thiếu ảnh hiển thị placeholder và hiện cảnh báo `"Một số ảnh trong file bị thiếu."`.

---

### Nhóm 4. Crash Safety & CRDT Merge (`loro` + Diff View)

#### TC-16 — Chịu lỗi ghi gián đoạn / crash safety (`AC-03`)
- **Tiền điều kiện:** Quá trình ghi file xuống đĩa bị gián đoạn (force kill / gặp file tạm chưa hoàn tất).
- **Các bước thực hiện:** Mở lại ứng dụng và nạp lại board sau sự cố.
- **Kết quả mong đợi:** Bản lưu hợp lệ trước đó không bị hỏng (nhờ atomic write qua file tạm), khôi phục nguyên vẹn thao tác đã lưu gần nhất.

#### TC-17 — Hợp nhất thay đổi không đụng độ qua `loro::LoroDoc` (`AC-02`)
- **Tiền điều kiện:** Hai bản sao `loro::LoroDoc` khởi tạo từ cùng trạng thái gốc và sửa trên 2 khối khác nhau.
- **Các bước thực hiện:** Đồng bộ cập nhật từ `LoroDoc` A sang `LoroDoc` B và ngược lại.
- **Kết quả mong đợi:** Hai `LoroDoc` tự động hội tụ về cùng trạng thái nhất quán, không mất cập nhật.

#### TC-18 — Xung đột đồng thời → Diff View (kiểu GitHub) & `"Tự động cập nhật hết"` (`AC-02`)
- **Tiền điều kiện:** Máy A và Máy B cùng sửa một thuộc tính của cùng `ShapeNode` (hoặc đụng độ sau khi sửa offline rồi reconnect).
- **Các bước thực hiện:** Kết nối lại để merge -> kiểm tra giao diện Diff View -> thử chọn giữ bản Local/Remote cho từng mục và thử nút `"Tự động cập nhật hết"`.
- **Kết quả mong đợi:** Hệ thống mở **Diff View** hiển thị rõ 2 phiên bản để chọn giữ từng xung đột hoặc gộp nhanh toàn bộ khi bấm `"Tự động cập nhật hết"`, không làm hỏng cấu trúc `ShapeNode`.

---

### Nhóm 5. Team Space (Folder) & P2P Realtime

#### TC-19 — Tạo Team Space (Folder) với `joinCode` chung & nhiều file `.fsd` (`AC-01`)
- **Tiền điều kiện:** Chủ phòng (`Owner`) mở ứng dụng.
- **Các bước thực hiện:** Tạo Team Space mới (sinh `joinCode` chung) -> tạo 2 file `.fsd` bên trong Team Space -> Peer B tham gia bằng `joinCode`.
- **Kết quả mong đợi:** Peer B thấy đủ cả 2 file trong Team Space (Folder) và mở/đồng bộ được nội dung từng file mà không cần mã riêng cho từng file.

#### TC-20 — Tham gia Team Space bằng `joinCode` hợp lệ & mặc định `Can view` (`AC-07`)
- **Tiền điều kiện:** Peer B nhập đúng `joinCode` của Team Space do Owner tạo.
- **Các bước thực hiện:** Nhấn Tham gia -> quan sát giao diện Editor.
- **Kết quả mong đợi:** Peer B vào Team Space với quyền mặc định `Can view`; hiển thị `"Bạn đang ở chế độ Chỉ xem (Can view)"`; Inspector ở chế độ `read-only` (vẫn xem được thuộc tính); ContextMenu chỉ giữ `Copy` / `Export Selected`.

#### TC-21 — Từ chối truy cập khi để trống hoặc sai `joinCode` (`AC-07`, `NFR-05`)
- **Tiền điều kiện:** Đang ở hộp thoại Tham gia Team Space.
- **Các bước thực hiện:** Thử (a) để trống `joinCode`, (b) nhập sai `joinCode` hoặc mã không tồn tại.
- **Kết quả mong đợi:** Bị từ chối vào Team Space và báo: (a) `"Vui lòng nhập mã phòng."`, (b) `"Phòng không tồn tại hoặc mã phòng không hợp lệ."`.

#### TC-22 — Chặn ghi tuyệt đối với `Can view` ở UI và tầng Rust (`AC-07`)
- **Tiền điều kiện:** Peer B đang ở quyền `Can view` trong Team Space.
- **Các bước thực hiện:** Peer B thử kéo thả, sửa/xóa khối trên UI hoặc gửi gói `loro` update xuống tầng Rust.
- **Kết quả mong đợi:** Thao tác bị chặn hoàn toàn, báo `"Bạn chỉ có quyền xem trong phòng này."`; dữ liệu chung trên mọi peer không thay đổi.

#### TC-23 — Quyền `Can edit` đồng bộ thay đổi vẽ & con trỏ giữa các peer (`AC-01`)
- **Tiền điều kiện:** Peer B có quyền `Can edit` trong Team Space.
- **Các bước thực hiện:** Peer B di chuyển con trỏ, thêm/sửa `ShapeNode` trên một file trong Team Space.
- **Kết quả mong đợi:** Con trỏ và thay đổi đồng bộ tức thì lên Peer A và các peer khác.

#### TC-24 — Đo ngưỡng độ trễ realtime: cursor, data & LAN (`AC-01`)
- **Tiền điều kiện:** Hai peer kết nối trong cùng mạng LAN và khác mạng.
- **Các bước thực hiện:** Đo độ trễ cập nhật con trỏ, đồng bộ dữ liệu `ShapeNode` và độ trễ LAN.
- **Kết quả mong đợi:** Cursor `< 100ms`, đồng bộ dữ liệu `< 1s`, trong mạng LAN `< 50ms`.

---

## Phần B — Sprint 2: Core Stability & Collaboration (`TC-25` → `TC-31`, phục vụ `DRA-27`)

#### TC-25 — P2P Full Mesh & Dynamic Introducer (No SPOF) (`AC-02`)
- **Tiền điều kiện:** 3 máy A (`Owner`), B, C đang cùng cộng tác trong Team Space.
- **Các bước thực hiện:** Máy A tắt app hoặc mất mạng đột ngột -> B & C tiếp tục vẽ -> Máy A mở lại và kết nối lại.
- **Kết quả mong đợi:** B & C vẫn đồng bộ bình thường không bị ngắt kết nối; khi A vào lại, dữ liệu hai bên merge nhất quán.

#### TC-26 — Owner đổi quyền `Can view` ↔ `Can edit` tức thì (`AC-07`)
- **Tiền điều kiện:** Peer B đang ở trong Team Space với quyền `Can view`.
- **Các bước thực hiện:** Owner đổi Peer B sang `Can edit`, sau đó đổi ngược lại `Can view`; Owner thử tự hạ quyền của chính mình.
- **Kết quả mong đợi:** Quyền có hiệu lực ngay không cần vào lại Team Space; Owner không thể tự hạ quyền khi là chủ phòng duy nhất (`"Không thể hạ quyền của chủ phòng."`).

#### TC-27 — Quản trị Team Space: thu hồi `joinCode`, `Kick` thành viên & tắt chia sẻ (`AC-07`)
- **Tiền điều kiện:** Owner và Peer B đang ở trong Team Space.
- **Các bước thực hiện:** (a) Owner tạo `joinCode` mới (thu hồi mã cũ), (b) Owner mời Peer B khỏi Team Space (`Kick`), (c) Owner tắt chia sẻ Team Space.
- **Kết quả mong đợi:** (a) Mã cũ bị từ chối với máy mới, mã mới hoạt động; (b) Peer B bị ngắt phiên và nhận thông báo `"Bạn đã bị chủ phòng mời ra khỏi Team Space."` (vẫn giữ bản local); (c) hiện xác nhận `"Tắt chia sẻ sẽ ngắt kết nối tất cả thành viên khỏi Team Space. Tiếp tục?"`, sau xác nhận các máy giữ bản local cuối cùng.

#### TC-28 — Layer Panel: `zIndex`, `Group/Ungroup` & `visible` (`AC-06`)
- **Tiền điều kiện:** Board có nhiều `ShapeNode` chồng lên nhau.
- **Các bước thực hiện:** Mở tab Layers -> đổi thứ tự `zIndex` -> nhóm 2 khối (`groupId`) và di chuyển -> ẩn/hiện một layer.
- **Kết quả mong đợi:** Thứ tự hiển thị, nhóm di chuyển đồng thời và trạng thái ẩn/hiện trên Canvas cập nhật khớp với Layers.

#### TC-29 — Undo/Redo trong phiên (`AC-05`)
- **Tiền điều kiện:** Người dùng thực hiện nhiều thao tác sửa trên Canvas.
- **Các bước thực hiện:** Nhấn `Ctrl/Cmd+Z` nhiều lần -> nhấn `Ctrl/Cmd+Shift+Z` (hoặc `Ctrl+Y`).
- **Kết quả mong đợi:** Canvas hoàn tác và làm lại đúng từng bước thao tác cá nhân; hết bước thì nút Undo bị vô hiệu hóa.

#### TC-30 — Auto-snapshot & tạo Snapshot thủ công (`AC-05`)
- **Tiền điều kiện:** Đang chỉnh sửa board trên Canvas.
- **Các bước thực hiện:** Dừng thao tác `> 5s` để kích hoạt Auto-snapshot -> mở Panel Snapshots tạo mốc thủ công -> thử nhập tên `> 60` ký tự.
- **Kết quả mong đợi:** Mốc snapshot xuất hiện với timestamp; tên `> 60` ký tự bị chặn và báo `"Tên bản snapshot không được vượt quá 60 ký tự."`.

#### TC-31 — Khôi phục Snapshot (`AC-05`)
- **Tiền điều kiện:** Đã có các mốc `DocumentSnapshot` trước đó.
- **Các bước thực hiện:** Chọn một mốc cũ -> nhấn Khôi phục (thử cả chế độ Solo và khi đang có peer khác sửa trong Team Space).
- **Kết quả mong đợi:** Ở Team Space hiện cảnh báo `"Khôi phục sẽ ghi đè thay đổi hiện tại của phòng. Tiếp tục?"`; sau khi xác nhận, Canvas trở về đúng trạng thái mốc đã chọn.

---

## Phần C — Sprint 3: Polish, Distribution & QA (`TC-32` → `TC-37`, phục vụ `DRA-23`)

#### TC-32 — Export PDF 1 trang hoặc nhiều trang (`OQ-01`, `FR-09`)
- **Tiền điều kiện:** Thiết kế có nhiều wireframe chứa đủ 7 khối v1 và chữ tiếng Việt.
- **Các bước thực hiện:** Mở Export PDF -> thử (a) tick chọn 2 wireframe cụ thể, (b) chọn Xuất tất cả -> mở file PDF trên macOS Preview / Windows.
- **Kết quả mong đợi:** File PDF có đúng số trang tương ứng, chữ tiếng Việt không lỗi font, hình ảnh sắc nét.

#### TC-33 — Export Selected (PDF / PNG) & Validation trang trống (`FR-09`)
- **Tiền điều kiện:** Có cụm khối được chọn trên Canvas, và 1 trường hợp trang trống.
- **Các bước thực hiện:** Chuột phải chọn `Export Selected` (PDF/PNG) -> thử Export khi trang trống hoặc chưa chọn khối.
- **Kết quả mong đợi:** `Export Selected` chỉ xuất đúng các khối đã chọn; trang trống báo `"Trang không có nội dung để xuất."`; chưa chọn khối báo `"Vui lòng chọn ít nhất một wireframe hoặc đối tượng để xuất."`.

#### TC-34 — Dark Mode: chuyển giao diện không đổi màu thiết kế (`FR-10`)
- **Tiền điều kiện:** Board có các khối với màu `fill` và `color` riêng.
- **Các bước thực hiện:** Bật Dark Mode -> kiểm tra UI Shell & Canvas -> đóng và mở lại app.
- **Kết quả mong đợi:** Toàn bộ UI Shell và nền Canvas chuyển tối; màu `fill`/`color` của các `ShapeNode` giữ nguyên; lựa chọn Dark Mode được lưu bền vững.

#### TC-35 — Xuất PNG khi đang ở Dark Mode (`FR-10`)
- **Tiền điều kiện:** Ứng dụng đang bật Dark Mode.
- **Các bước thực hiện:** Xuất PNG với tùy chọn nền trong suốt hoặc nền trắng.
- **Kết quả mong đợi:** Ảnh PNG xuất ra tuân theo thiết lập nền trong suốt hoặc nền trắng, không bị ám màu nền tối của UI.

#### TC-36 — Auto-update Tauri Updater (`minisign`) (`FR-07`)
- **Tiền điều kiện:** Có gói cập nhật mới với chữ ký `minisign` hợp lệ và 1 gói test sai chữ ký.
- **Các bước thực hiện:** Kiểm tra cập nhật -> xác nhận cài bản hợp lệ -> thử cài bản sai chữ ký.
- **Kết quả mong đợi:** Bản hợp lệ tự lưu mọi board đang mở rồi restart sang phiên bản mới; bản sai chữ ký bị hủy và báo `"Gói cập nhật không hợp lệ, đã hủy cài đặt."`.

#### TC-37 — Auto-update khi mất mạng hoặc chọn cập nhật sau (`FR-07`)
- **Tiền điều kiện:** Đang tải bản cập nhật hoặc có thông báo bản mới.
- **Các bước thực hiện:** Ngắt mạng giữa lúc tải -> hoặc chọn "Cập nhật sau".
- **Kết quả mong đợi:** Mất mạng báo `"Không thể tải bản cập nhật. Sẽ thử lại sau."` và app vẫn chạy bình thường; chọn cập nhật sau không tự restart.
