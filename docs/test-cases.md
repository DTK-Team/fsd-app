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
