# Bộ Test Case Sprint 1 — DrawTeam (FSD)

Tài liệu chuẩn hóa kịch bản kiểm thử cho Sprint 1 (Walking Skeleton), ánh xạ tới `AC-01` → `AC-07` và phạm vi 7 khối v1 (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).

## Ánh xạ Acceptance Criteria (`AC-01` → `AC-07`)

| AC | Nội dung tiêu chí nghiệm thu | Test ID liên quan |
|---|---|---|
| `AC-01` | Khởi tạo & liệt kê board local-first không cần mạng/server trung tâm | `TC-01`, `TC-02` |
| `AC-02` | Tạo, chọn, di chuyển, đổi kích thước & xóa đủ 7 khối v1 trên canvas | `TC-03`, `TC-04`, `TC-05` |
| `AC-03` | Nhập & hiển thị tiếng Việt có dấu (Telex / VNI) không mất dấu trên canvas & inspector | `TC-06`, `TC-07` |
| `AC-04` | Export/Import gói `.fsd` (`manifest.json` với `schemaVersion`, `document.json`, `assets/`) & báo lỗi tệp hỏng | `TC-08`, `TC-09`, `TC-10` |
| `AC-05` | Lưu bền vững local-first & phục hồi an toàn khi gián đoạn/crash | `TC-11`, `TC-12` |
| `AC-06` | Đồng bộ CRDT/P2P (`joinCode`) & phân quyền `Can view` (chặn ghi) / `Can edit` | `TC-13`, `TC-14`, `TC-15` |
| `AC-07` | Hiệu năng mượt (`>= 200` phần tử) & độ trễ tương tác/đồng bộ đạt ngưỡng MVP | `TC-16`, `TC-17` |

## Danh sách Test Case (17 kịch bản)

### TC-01 — Mở ứng dụng offline & tải danh sách board (`AC-01`)
- **Tiền điều kiện:** Ứng dụng chạy local, không có kết nối mạng hoặc server trung tâm.
- **Các bước thực hiện:** Mở màn hình Home -> gọi luồng liệt kê board local.
- **Kết quả mong đợi:** Danh sách board hiển thị không lỗi mạng; trả về danh sách rỗng `[]` khi chưa có board.

### TC-02 — Tạo board mới từ màn hình Home (`AC-01`)
- **Tiền điều kiện:** Đang ở màn hình Home với `schemaVersion = 1`.
- **Các bước thực hiện:** Nhập tiêu đề board hợp lệ -> xác nhận tạo board mới.
- **Kết quả mong đợi:** Board xuất hiện trong danh sách với `id`, `title`, `schemaVersion: 1`, `createdAt`, `updatedAt` hợp lệ.

### TC-03 — Tạo đủ 7 khối v1 trên canvas (`AC-02`)
- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit`.
- **Các bước thực hiện:** Tạo lần lượt 7 khối: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`.
- **Kết quả mong đợi:** Cả 7 khối xuất hiện trên canvas với `kind` đúng, `visible: true`, `locked: false`.

### TC-04 — Di chuyển & đổi kích thước khối qua command/patch (`AC-02`)
- **Tiền điều kiện:** Khối `rect` hoặc `frame` tồn tại trên board và `locked: false`.
- **Các bước thực hiện:** Kéo/cập nhật tọa độ `(x, y)` và kích thước `(width, height)`.
- **Kết quả mong đợi:** `BoardDocument` cập nhật chính xác `x`, `y`, `width`, `height` và giữ nguyên `id`, `kind`.

### TC-05 — Xóa khối & chặn thao tác trên khối bị khóa (`AC-02`)
- **Tiền điều kiện:** Có 1 khối mở khóa và 1 khối có `locked: true`.
- **Các bước thực hiện:** Xóa khối mở khóa -> thử sửa/xóa khối có `locked: true`.
- **Kết quả mong đợi:** Khối mở khóa bị xóa khỏi `nodes`; khối bị khóa không bị biến đổi trái phép.

### TC-06 — Gõ tiếng Việt kiểu Telex trên khối văn bản/input (`AC-03`)
- **Tiền điều kiện:** Đang chỉnh sửa nội dung text của khối `text`, `button`, `input`, hoặc `navbar` bằng bộ gõ Telex.
- **Các bước thực hiện:** Gõ chuỗi tiếng Việt dấu thanh/mũ/móc (ví dụ `tieengs Vieetj` -> `tiếng Việt`) và kết thúc composition.
- **Kết quả mong đợi:** Chuỗi hiển thị đúng `"tiếng Việt"`, không lặp ký tự gốc hoặc rớt dấu.

### TC-07 — Gõ tiếng Việt kiểu VNI & chuyển đổi focus (`AC-03`)
- **Tiền điều kiện:** Đang nhập tiếng Việt kiểu VNI trong ô text/inspector.
- **Các bước thực hiện:** Nhập chữ có dấu VNI -> blur/chuyển focus sang khối khác.
- **Kết quả mong đợi:** Giá trị `text` được commit đầy đủ và giữ nguyên ký tự Unicode dựng sẵn.

### TC-08 — Round-trip xuất & nhập gói `.fsd` hợp lệ (`AC-04`)
- **Tiền điều kiện:** Board có đủ 7 khối v1, metadata hợp lệ, `snapshots` và tài nguyên trong `assets/`.
- **Các bước thực hiện:** Xuất ra gói `.fsd` (`manifest.json`, `document.json`, `assets/`) -> nhập lại vào ứng dụng.
- **Kết quả mong đợi:** Dữ liệu `BoardMeta`, `BoardDocument`, 7 khối và `assetRef` khớp toàn vẹn sau khi import.

### TC-09 — Từ chối `manifest.json` hỏng hoặc thiếu `schemaVersion` (`AC-04`)
- **Tiền điều kiện:** Có tệp `.fsd` với JSON hỏng hoặc thiếu/sai `schemaVersion`.
- **Các bước thực hiện:** Thực hiện parse/import `manifest.json`.
- **Kết quả mong đợi:** Trả lỗi validation và hiển thị thông báo: `"Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!"`.

### TC-10 — Từ chối `document.json` sai schema hoặc chứa khối ngoài v1 (`AC-04`)
- **Tiền điều kiện:** `document.json` có trường không hợp lệ hoặc `kind` nằm ngoài 7 khối v1 (ví dụ `table` hay `line`).
- **Các bước thực hiện:** Thực hiện parse/import `document.json`.
- **Kết quả mong đợi:** Parse thất bại rõ ràng, không nạp dữ liệu sai cấu trúc vào state hiện tại.

### TC-11 — Lưu local-first & đọc lại sau khi đóng mở ứng dụng (`AC-05`)
- **Tiền điều kiện:** Board đã chỉnh sửa trên máy local.
- **Các bước thực hiện:** Lưu trạng thái -> khởi động lại phiên làm việc -> mở lại board.
- **Kết quả mong đợi:** Mọi thay đổi trên board được khôi phục đầy đủ khi offline.

### TC-12 — Chịu lỗi ghi gián đoạn / crash safety (`AC-05`)
- **Tiền điều kiện:** Quá trình ghi file xuống đĩa bị gián đoạn hoặc gặp bản ghi tạm chưa hoàn tất.
- **Các bước thực hiện:** Kiểm tra phục hồi trạng thái board sau sự cố ghi.
- **Kết quả mong đợi:** Không làm hỏng board đã lưu trước đó và trả lỗi rõ ràng nếu bản ghi tạm lỗi.

### TC-13 — Hợp nhất thay đổi đồng thời qua `yrs` CRDT (`AC-06`)
- **Tiền điều kiện:** Hai bản sao `yrs::Doc` khởi tạo từ cùng trạng thái gốc và chỉnh sửa độc lập.
- **Các bước thực hiện:** Áp dụng cập nhật từ Doc A sang Doc B và ngược lại.
- **Kết quả mong đợi:** Hai `Doc` hội tụ về cùng một trạng thái nhất quán không mất cập nhật hợp lệ.

### TC-14 — Tham gia phòng P2P bằng `joinCode` & quyền `Can view` (`AC-06`)
- **Tiền điều kiện:** Peer B tham gia room qua `joinCode` với vai trò `Can view`.
- **Các bước thực hiện:** Peer B cố gửi lệnh chỉnh sửa/ghi lên document.
- **Kết quả mong đợi:** Lệnh ghi từ phía `Can view` bị từ chối; trạng thái document của Peer A/B không bị sửa.

### TC-15 — Quyền `Can edit` đồng bộ thay đổi giữa các peer (`AC-06`)
- **Tiền điều kiện:** Peer B có vai trò `Can edit` trong room hợp lệ.
- **Các bước thực hiện:** Peer B thực hiện thay đổi node/text và đồng bộ delta.
- **Kết quả mong đợi:** Thay đổi được áp dụng và phản ánh trên các peer khác.

### TC-16 — Render mượt canvas với `>= 200` phần tử (`AC-07`)
- **Tiền điều kiện:** Board chứa tối thiểu `200` `ShapeNode` thuộc các loại v1.
- **Các bước thực hiện:** Pan, zoom và chọn phần tử trên canvas.
- **Kết quả mong đợi:** Tương tác phản hồi mượt, không giật đứng hoặc lỗi state.

### TC-17 — Kiểm tra ngưỡng độ trễ cursor, data & LAN (`AC-07`)
- **Tiền điều kiện:** Hai peer kết nối trong mạng LAN cục bộ.
- **Các bước thực hiện:** Đo độ trễ cập nhật cursor, sync dữ liệu và kết nối LAN.
- **Kết quả mong đợi:** Cursor `< 100ms`, đồng bộ dữ liệu `< 1s`, độ trễ LAN `< 50ms`.
