# Bộ Test Case Kiểm Thử Thủ Công — DRA-6 (App Shell, Palette 7 Khối & Properties Panel)

Tài liệu kiểm thử cho nhánh `DRA-6`, đối chiếu trực tiếp với giao diện và logic hiện có trong repo.

**Cách chạy thử:** `npm run dev` → mở ứng dụng trên trình duyệt, thực hiện lần lượt từng kịch bản và đánh dấu kết quả.

---

## 1. Trang chủ (`HomeView`)

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-H01** | Tách rõ 2 khu vực Solo & Team Space | Mở app ở màn hình Home | Thấy rõ 2 khu vực **Solo (Local)** và **Team Space** ngăn cách nhau; Solo hiển thị danh sách board (mặc định có `board-starter`), Team Space có 2 nút **Tham gia Team Space** và **Tạo Team Space** (bấm không lỗi, chưa gắn logic). | [ ] |
| **TC-H02** | Mở Board vào Editor | Bấm vào thẻ board ở mục Solo | Chuyển sang màn hình Editor của board đó. | [ ] |
| **TC-H03** | Validate hộp thoại **Tạo trang mới** | Bấm **Tạo trang mới** → thử nhập rỗng / chỉ dấu cách / ký tự cấm (`\ / : * ? " < > \|`) / > 100 ký tự → bấm **Tạo trang** | Hiện thông báo lỗi màu đỏ ngay trong hộp thoại, không đóng hộp thoại. | [ ] |
| **TC-H04** | Submit hộp thoại **Tạo trang mới** hợp lệ | Nhập tên hợp lệ (vd: `Trang chủ v1`) → bấm **Tạo trang** (hoặc `Enter`) | Hộp thoại đóng và hiện toast thông báo đang tích hợp `DRA-10`. | [ ] |
| **TC-H05** | Nút **Mở file .fsd** | Bấm nút **Mở file .fsd** trên header Home | Hiện toast thông báo đang tích hợp `DRA-10`. | [ ] |

---

## 2. App Shell, Topbar & 2 Sidebar (`EditorView`, `AppTopbar`, `LeftSidebar`, `RightSidebar`)

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-S01** | Bố cục chuẩn trên `1280×800` | Mở Editor ở kích thước `>= 1280×800` | Topbar, Left Sidebar (`260px`), Canvas ở giữa, Right Sidebar (`300px`) hiển thị gọn, không che khuất Canvas, không vỡ layout. | [ ] |
| **TC-S02** | Thu gọn / mở rộng 2 Sidebar | Bấm icon `PanelLeft` (trái) và `PanelRight` (phải) trên Topbar | Left Sidebar và Right Sidebar ẩn/hiện mượt, vùng Canvas tự giãn rộng tương ứng. | [ ] |
| **TC-S03** | Cụm Zoom trên Topbar | Bấm `−`, `+`, và nút đặt lại `100%` | Tỷ lệ `%` cập nhật đúng và Canvas thu phóng/đặt lại tương ứng. | [ ] |
| **TC-S04** | Quay về Trang chủ | Bấm nút **Trang chủ** góc trên trái | Trở về `HomeView`. | [ ] |
| **TC-S05** | Các nút hành động Topbar | Lần lượt bấm **Tạo mới**, **Mở**, **Lưu** (hoặc `Ctrl+S`), **Chia sẻ**, **Export** | **Tạo mới** mở dialog (submit hiện toast `DRA-10`); **Mở / Lưu / Chia sẻ / Export** hiện toast thông báo tương ứng (`DRA-10` / `DRA-8, DRA-13` / `DRA-19`). | [ ] |
| **TC-S06** | Right Sidebar khi chưa chọn khối nào | Click ra vùng trống Canvas để bỏ chọn tất cả | Right Sidebar hiện **Thông tin Board** (tên, ngày cập nhật) và công tắc **Lưới nền (Grid)**; gạt công tắc thì lưới trên Canvas bật/tắt ngay. | [ ] |

---

## 3. Thanh công cụ 7 khối (`ComponentPalette`)

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-P01** | Thêm đủ 7 khối bằng Click | Click lần lượt 7 khối: `Khung (Frame)`, `Hình chữ nhật`, `Văn bản`, `Nút bấm`, `Ô nhập liệu`, `Hình ảnh`, `Thanh điều hướng` | Cả 7 khối xuất hiện trên Canvas đúng loại, không thiếu/thừa khối ngoài v1. | [ ] |
| **TC-P02** | Thêm khối bằng Kéo – Thả | Kéo từng khối từ Left Sidebar thả vào vị trí bất kỳ trên Canvas | Khối được tạo tại đúng vị trí thả chuột. | [ ] |

---

## 4. Properties Panel — Tab `Style`

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-ST01** | 6 Mẫu nhanh (Presets) | Chọn 1 khối `rect` → bấm lần lượt 6 ô màu preset | Màu nền (`Fill`) trên Canvas đổi tức thì theo màu preset. | [ ] |
| **TC-ST02** | Fill (Nền) + Mã Hex | Bật/tắt checkbox Fill; đổi màu bằng color picker; nhập mã hex hợp lệ (`#2563EB`) và sai (`#ZZZ`) | Đổi màu mượt; bỏ tích Fill thì nền trong suốt; nhập hex sai hiện lỗi / không làm hỏng màu cũ. | [ ] |
| **TC-ST03** | Gradient | Bật checkbox **Gradient** → đổi màu thứ 2 và hướng (`South`, `North`, `East`, `West`) | Khối trên Canvas hiển thị chuyển sắc đúng hướng đã chọn. | [ ] |
| **TC-ST04** | Line (Viền) | Bật/tắt viền; đổi màu viền; đổi kiểu nét (`Solid` / `Dashed` / `Dotted`); đổi độ dày (`pt`) | Viền trên Canvas cập nhật đúng màu, nét đứt/chấm và độ dày; nhập số âm bị chặn báo lỗi. | [ ] |
| **TC-ST05** | Opacity (Độ mờ) | Kéo thanh trượt và nhập trực tiếp số `0`–`100` (thử nhập `-5` hoặc `150`) | Độ mờ khối cập nhật theo `%`; giá trị ngoài `0–100` báo lỗi validation. | [ ] |
| **TC-ST06** | Lưới 2×2: Rounded, Shadow, Sketch | Bật/tắt từng tùy chọn **Rounded (Bo góc)**, **Shadow**, **Sketch (Nét vẽ)** | Khối trên Canvas bo góc / đổ bóng / đổi nét phác thảo tương ứng ngay lập tức. | [ ] |
| **TC-ST07** | Lock (Khóa khối) | Tích chọn **Lock** | Hiện banner *"Đang khóa — bỏ chọn Lock ở tab Style để sửa"*; toàn, `Text`, `Arrange` bị khóa (trừ nút bỏ Lock). Bỏ tích Lock thì sửa lại bình thường. | [ ] |
| **TC-ST08** | Mục thu gọn `PROPERTIES` theo loại khối | Chọn `input` / `button` / `text` → mở mục `PROPERTIES` → gõ chữ (gồm tiếng Việt Telex/VNI) | Nội dung khối cập nhật đúng, không mất dấu tiếng Việt. | [ ] |

--- bộ ô chỉnh sửa ở 3 tab `Style`

## 5. Properties Panel — Tab `Text`

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-T01** | Khối không có chữ | Chọn khối `rect` hoặc `image` → mở tab `Text` | Hiện trạng thái thông báo khối này không hỗ trợ chữ (không crash, không hiện form lỗi). | [ ] |
| **TC-T02** | Font, cỡ chữ & định dạng B/I/U/S | Chọn khối `text` hoặc `button` → đổi Font (`Inter`, `Georgia`...), đổi cỡ chữ (`24`), bật/tắt **B / I / U / S** | Chữ trên Canvas đổi font, cỡ, đậm/nghiêng/gạch chân/gạch ngang tức thì; nhập cỡ chữ `<= 0` báo lỗi. | [ ] |
| **TC-T03** | Căn lề & Word Wrap | Đổi căn Trái / Giữa / Phải; bật/tắt **Word Wrap** với đoạn chữ dài | Chữ căn đúng lề và tự xuống dòng khi bật Word Wrap. | [ ] |
| **TC-T04** | Màu chữ, Nền chữ, Viền chữ | Đổi **Font Color**, bật **Background Color**, bật **Border Color** | Màu chữ, khung nền và viền chữ trên Canvas cập nhật đúng. | [ ] |
| **TC-T05** | Gõ tiếng Việt Telex / VNI | Gõ `tiếng Việt có dấu` bằng Telex/VNI vào ô nội dung tab `Text` rồi click ra ngoài | Chữ hiển thị chuẩn Unicode, không lặp ký tự gốc hay rớt dấu khi blur. | [ ] |

---

## 6. Properties Panel — Tab `Arrange`

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-A01** | Đồng bộ 2 chiều Size & Position | Chọn 1 khối → nhập `Width = 240`, `Height = 48`, `Left (X) = 100`, `Top (Y) = 80`, `Angle = 15` → nhấn `Enter` (hoặc blur). Sau đó kéo/resize khối đó trực tiếp trên Canvas | Nhập số thì khối trên Canvas đổi tức thì; kéo/resize trên Canvas thì các ô `X, Y, W, H` ở tab `Arrange` cập nhật ngược lại tức thì. | [ ] |
| **TC-A02** | Constrain Proportions (Khóa tỷ lệ) | Chọn khối `200×100` → tích **Constrain Proportions** → sửa `Width = 400` | `Height` tự động tính lại thành `200` (giữ đúng tỷ lệ `2:1`). | [ ] |
| **TC-A03** | Nudge bằng phím mũi tên | Focus vào ô `X` hoặc `Width` → bấm `↑`/`↓` và `Shift + ↑`/`Shift + ↓` | Giá trị tăng/giảm `±1` (thường) và `±10` (giữ `Shift`) và cập nhật lên Canvas. | [ ] |
| **TC-A04** | Validation giá trị sai | Nhập `Width = 0` hoặc `-10`, hoặc chữ `abc` rồi nhấn `Enter` | Hiện thông báo lỗi và khôi phục lại giá trị hợp lệ cũ của khối. | [ ] |
| **TC-A05** | Flip H / Flip V | Chọn khối → bấm **Flip H** và **Flip V** | Khối lật ngang / lật dọc trên Canvas; bấm lần nữa thì trở về bình thường. | [ ] |
| **TC-A06** | Nút Z-Order (To Front / To Back / Bring Forward / Send Backward) | Tạo 3 khối chồng lên nhau, chọn khối giữa → bấm lần lượt **To Front**, **To Back**, **Bring Forward**, **Send Backward** | Thứ tự chồng lớp (`zIndex`) trên Canvas thay đổi đúng ngay lập tức. | [ ] |

---

## 7. Chọn nhiều khối (Multi-select) & Chế độ `Can view`

| ID | Kịch bản | Các bước thực hiện | Kết quả mong đợi | Kết quả |
|---|---|---|---|---|
| **TC-M01** | Chọn nhiều khối khác thuộc tính (`Mixed`) | Giữ `Shift` chọn 2 khối khác màu & khác `Width` | Right Sidebar báo *"Đang chọn 2 khối"*; các ô khác giá trị hiện placeholder `Mixed` (không ghi đè nhầm khi chỉ focus rồi blur mà không sửa). | [ ] |
| **TC-M02** | Sửa hàng loạt nhiều khối | Khi đang chọn 2 khối → chọn 1 màu preset hoặc nhập `Width = 200` | Cả 2 khối cùng cập nhật màu / chiều rộng. | [ ] |
| **TC-M03** | Chuyển sang chế độ `Can view` | Bấm công tắc `Can edit` trên Topbar để chuyển sang `Can view` | Topbar hiện nhãn **Chỉ xem**; banner vàng hiện trong Properties Panel; không thể thêm khối từ Palette (hiện toast cảnh báo), không thể sửa bất kỳ ô nào ở 3 tab, bấm **Lưu** (`Ctrl+S`) hiện toast cảnh báo chỉ có quyền xem. | [ ] |

---

## Ghi chú phạm vi

- Các mục của **Tab `Page` đầy đủ** (Background image, Paper size, Orientation, Alt text, Edit metadata...) chưa triển khai trong `RightSidebar.vue` (hiện có Thông tin Board và công tắc Lưới nền), nên chưa đưa vào bộ kiểm thử này.
