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
