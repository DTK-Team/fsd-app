# Bộ Test Case MVP v1 — DrawTeam (FSD)

Tài liệu chuẩn hóa **40 kịch bản kiểm thử (`TC-01` → `TC-37`, kèm `TC-05b`, `TC-06b`, `TC-07b`)** cho MVP v1, chia theo 3 Sprint (`DRA-25`, `DRA-27`, `DRA-23`) và ánh xạ tới `AC-01` → `AC-07`, `FR-01` → `FR-10`, phạm vi 7 khối v1 (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).

> **Ghi chú đối chiếu mã nguồn (`DRA-25`, cập nhật 2026-12-27):** Toàn bộ kịch bản, đường dẫn thao tác và thông báo lỗi dưới đây đã được rà soát trực tiếp trên mã nguồn hiện tại (`src/`, `packages/contract/`, `crates/fsd-contract/`, `crates/fsd-core/`, `src-tauri/src/`). Mỗi test case đều gắn nhãn trạng thái thực tế để QA/dev biết rõ hạng mục nào kiểm thử được ngay và hạng mục nào đang chờ triển khai ở ticket sau:
>
> - **`Đã triển khai`**: tính năng đã có trong code hiện tại, kiểm thử thủ công & tự động được ngay.
> - **`Triển khai một phần`**: luồng chính đã có, một số chức năng phụ chưa làm (nêu rõ trong từng TC).
> - **`Chưa triển khai`**: nằm trong mục tiêu MVP nhưng chưa có trong code hiện tại (ghi rõ ticket phụ trách).

---

## Ánh xạ Acceptance Criteria (`AC-01` → `AC-07`)

| AC      | Nội dung tiêu chí nghiệm thu                                                                     | Test ID liên quan                                                                           |
| ------- | ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| `AC-01` | Hiệu năng Realtime & LAN (`< 100ms` cursor, `< 1s` data, `< 50ms` LAN)                           | `TC-19`, `TC-23`, `TC-24`                                                                   |
| `AC-02` | Độ bền vững P2P Room/Mesh (No SPOF & đồng bộ `loro` CRDT + Diff View)                            | `TC-17`, `TC-18`, `TC-25`                                                                   |
| `AC-03` | Lưu trữ Local-first & Chống hỏng dữ liệu (Crash Safety)                                          | `TC-01`, `TC-02`, `TC-03`, `TC-04`, `TC-16`                                                 |
| `AC-04` | Xuất & Mở tệp định dạng `.fsd` (`manifest.json` với `schemaVersion`, `document.json`, `assets/`) | `TC-11`, `TC-12`, `TC-13`, `TC-14`, `TC-15`                                                 |
| `AC-05` | Undo/Redo & Snapshot Version History                                                             | `TC-29`, `TC-30`, `TC-31`                                                                   |
| `AC-06` | Hiệu năng Canvas (`>= 200` phần tử, 7 khối v1) & Tiếng Việt (`Telex` / `VNI`)                    | `TC-05`, `TC-05b`, `TC-06`, `TC-06b`, `TC-07`, `TC-07b`, `TC-08`, `TC-09`, `TC-10`, `TC-28` |
| `AC-07` | Bảo mật mã mời P2P & Phân quyền (`Can view` chặn ghi / `Can edit`)                               | `TC-20`, `TC-21`, `TC-22`, `TC-26`, `TC-27`                                                 |

---

## Phần A — Sprint 1: Walking Skeleton (`TC-01` → `TC-24`, phục vụ `DRA-25`)

### Nhóm 1. Trang chủ (Home) & Lưu trữ Local-first

#### TC-01 — Mở ứng dụng offline & hiển thị Home (`Personal`, `Team Space`, `All files`) (`AC-03`) · `Đã triển khai`

- **Tiền điều kiện:** Ứng dụng chạy local, không có kết nối Internet hoặc server trung tâm.
- **Các bước thực hiện:** Mở ứng dụng -> quan sát màn hình Home -> thử nhấn vào thư mục **Personal**, **Team Space**, ô tìm kiếm (`Ctrl+K`, placeholder `"Tìm file .fsd..."`), nút **"Tham gia phòng P2P"** và nút chuyển chế độ hiển thị List / Grid.
- **Kết quả mong đợi:**
  - Ứng dụng mở mượt không báo lỗi mạng.
  - Ở màn hình mặc định (`Folders`) hiển thị 3 thẻ: **Personal**, **Team Space**, **Tạo board mới** cùng danh sách **All files** bên dưới; nhấn vào **Personal** hoặc **Team Space** lọc đúng các tệp thuộc không gian tương ứng.
  - Khi không có dữ liệu (hoặc lọc không ra kết quả) hiển thị trạng thái rỗng `"Chưa có tệp .fsd nào"` kèm nút tạo mới.

#### TC-02 — Tạo board mới tự động đặt tên (`Untitled.fsd`) (`AC-03`) · `Đã triển khai`

- **Tiền điều kiện:** Đang ở màn hình Home (hoặc đang mở Editor).
- **Các bước thực hiện:**
  1. Ở Home, nhấn thẻ **"Tạo board mới"** (hoặc nút tạo mới trong banner **Personal** / **Team Space**).
  2. Quay lại Home và nhấn **"Tạo board mới"** thêm lần thứ 2.
  3. (Tùy chọn) Từ trong Editor nhấn `Ctrl+N` hoặc menu `File > New`.
- **Kết quả mong đợi:**
  - Hệ thống **không mở hộp thoại nhập tên**, mà tự động tạo board mới với tên tăng dần (`Untitled.fsd`, `Untitled-2.fsd`, `Untitled-3.fsd`...) và mở thẳng vào màn hình Editor.
  - Dữ liệu board được khởi tạo hợp lệ với `id`, `title`, `schemaVersion: 1`, `createdAt`, `updatedAt`.

#### TC-03 — Đổi tên inline, Validation tên tệp & Xóa board (`AC-03`) · `Đã triển khai`

- **Tiền điều kiện:** Có ít nhất 1 board (ví dụ `Untitled.fsd`) ở Home hoặc đang mở trong Editor.
- **Các bước thực hiện:**
  1. Kích hoạt đổi tên inline bằng cách **nháy đúp vào tên tệp** trên danh sách Home, hoặc **nhấn trực tiếp vào tên tệp trên Topbar** trong Editor.
  2. Lần lượt nhập và nhấn `Enter`: (a) để trống hoặc chỉ gồm khoảng trắng, (b) chuỗi dài `> 100` ký tự, (c) chứa ký tự cấm (`/ \ : * ? " < > |`), (d) tên trùng với tệp `.fsd` khác trong cùng thư mục (bản Desktop), (e) tên tiếng Việt hợp lệ (ví dụ `Trang đăng nhập v1`).
  3. Ở Home, chọn xóa một board -> kiểm tra hộp thoại xác nhận -> xác nhận xóa.
- **Kết quả mong đợi:**
  - (a) Chặn lưu và báo `"Tên file không được để trống."`.
  - (b) Chặn lưu và báo `"Tên file không được vượt quá 100 ký tự."`.
  - (c) Chặn lưu và báo `"Tên file chứa ký tự không được phép."`.
  - (d) Chặn lưu trên bản Desktop và báo `"Tệp \"{filename}\" đã tồn tại trong cùng thư mục."`.
  - (e) Đổi tên thành công và cập nhật đồng bộ cả trên Topbar lẫn danh sách Home.
  - Khi xóa: hiện hộp thoại `"Xóa tệp vĩnh viễn?"` (mô tả khác nhau giữa Solo và Team Space); sau khi xác nhận, board biến mất khỏi danh sách và hiện toast `"Đã xóa {name}"`.

#### TC-04 — Tự động lưu local-first (WAL + Auto-save 300ms) & lưu ra tệp `.fsd` (`AC-03`) · `Đã triển khai`

- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit` trên máy local.
- **Các bước thực hiện:**
  1. Chỉnh sửa nội dung trên Canvas -> quan sát biểu tượng/popover trạng thái lưu trên Topbar (`#autosave-status-popover`).
  2. Chờ tự động lưu hoàn tất (~300 ms) -> đóng ứng dụng -> mở lại ứng dụng khi offline -> mở lại board.
  3. (Bản Desktop) Chọn `File > Save` (`Ctrl+S`) hoặc `Save As` (`Ctrl+Shift+S`). (Bản Web/Mock) Thử nhấn `Ctrl+S`.
- **Kết quả mong đợi:**
  - Trạng thái trên Topbar chuyển từ `"Đang tự động lưu…"` sang `"Đã tự động lưu"` (chi tiết `"Tự động lưu · 300 ms"`; khi ở phòng P2P hiển thị `"Đã lưu & đồng bộ"` hoặc `"Đã lưu cục bộ"`).
  - Sau khi đóng và mở lại app offline, mọi thay đổi trên board được khôi phục nguyên vẹn.
  - Trên bản Desktop, `Save` / `Save As` xuất tệp `.fsd` ra đĩa và báo `"Đã lưu {savedName}"`; trên bản Web/Mock hiện thông báo `"Lưu tệp .fsd chỉ có trên bản máy tính"`.

---

### Nhóm 2. Canvas, 7 khối v1, Đa trang (Sheets), Properties Panel & Tiếng Việt

#### TC-05 — Kéo thả/vẽ đủ 7 khối v1, Thư viện mẫu & Thanh công cụ đáy (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit`.
- **Các bước thực hiện:**
  1. Từ bảng linh kiện bên trái (3 tab thư viện: `Wireframe`, `Usecase`, `CDM`, hỗ trợ tìm kiếm không dấu), kéo thả đủ 7 khối v1: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`.
  2. Thử thanh công cụ phía dưới (`V` Select, `H` Hand, `F` Frame, `R` Rect, `O` Ellipse, `L` Line/Connector, `K` Arrow, `T` Text) và menu Zoom (`10%`–`800%`, `50%`, `100%`, `200%`, `"Vừa toàn bộ nội dung"`).
- **Kết quả mong đợi:**
  - Cả 7 loại khối (và các mẫu ghép dựng từ 7 khối cơ sở + icon) hiển thị đúng trên Canvas.
  - Dữ liệu lưu phẳng trong mảng `nodes` của `document.json` với `kind`, `x`, `y`, `width`, `height`, `zIndex`, `visible: true`, `locked: false` (kèm các trường tùy chọn `parentId` / `groupId` / `partOf` khi lồng hoặc nhóm).
  - Các công cụ vẽ và mức Zoom phản hồi chính xác.

#### TC-05b — Quản lý nhiều trang (`SheetTabs`), thanh `QuickBar` & đường nối `Connector` (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit`.
- **Các bước thực hiện:**
  1. Ở thanh trang dưới cùng (`Sheet 1`), thêm trang mới (`Sheet 2`), vẽ khối riêng trên từng trang -> chuyển qua lại giữa 2 trang.
  2. Thử đổi tên trang thành: (a) rỗng, (b) `> 31` ký tự, (c) trùng tên trang đã có.
  3. Ghim một số khối vào thanh nổi `QuickBar` (tối đa 10 ô) -> nhấn phím số `1..9, 0` để chèn nhanh.
  4. Dùng công cụ `L` / `K` vẽ đường nối (`Connector`) nối giữa 2 khối -> di chuyển một trong 2 khối.
- **Kết quả mong đợi:**
  - Mỗi trang hiển thị và lưu tập hợp khối độc lập, không ảnh hưởng sang trang khác.
  - Validation tên sheet báo đúng: (a) `"Tên sheet không được để trống."`, (b) `"Tên sheet không được vượt quá 31 ký tự."`, (c) `"Đã có sheet cùng tên."`.
  - Phím số `1..9, 0` kích hoạt đúng mẫu đã ghim trong `QuickBar`.
  - Đường nối tự bám theo khối khi kéo di chuyển.

#### TC-06 — Di chuyển, resize trên Canvas & đồng bộ 2 chiều Tab `Arrange` (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Khối `rect` hoặc `frame` tồn tại trên Canvas và `locked: false`.
- **Các bước thực hiện:**
  1. Kéo di chuyển khối và kéo các chấm vuông góc/cạnh (Transformer handles) trên Canvas để thay đổi kích thước.
  2. Mở `RightSidebar > Properties > Tab Arrange`: nhập `W = 240`, `H = 48`, đổi `X`, `Y`, nhập góc xoay `∠`, thử các nút `+90°`, lật `Horizontal` / `Vertical`.
  3. Thử nhập giá trị sai: `W` hoặc `H` `< 8` (ví dụ `4`), tọa độ `"abc"`, góc xoay `"abc"`.
- **Kết quả mong đợi:**
  - Canvas và Tab `Arrange` đồng bộ 2 chiều tức thì (hiện UI **không có** tùy chọn `Constrain Proportions`, người dùng nhập độc lập `W` và `H`).
  - Lật ngang/dọc và xoay góc hiển thị đúng trên Canvas.
  - Validation chặn giá trị sai và báo: `"Kích thước tối thiểu là 8 px."`, `"Giá trị tọa độ không hợp lệ."`, `"Góc xoay không hợp lệ."`.

#### TC-06b — Properties Panel 3 tab (`Style`, `Text`, `Arrange`), trạng thái chưa chọn & Multi-select `"Mixed"` (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Trên Canvas có ít nhất 2 khối khác màu/kích thước (gồm ít nhất 1 khối có chữ như `text`/`button` và 1 khối không chữ như `rect`) ở chế độ `Can edit`.
- **Các bước thực hiện:**
  1. Click ra vùng trống (0 khối được chọn) -> quan sát tab `Properties` ở thanh phải.
  2. Chọn 1 khối -> vào Tab `Style`: thử 6 Fill preset, bật/tắt Fill (picker & hex), Shadow (8 hướng), Line (`Solid`/`Dashed`/`Dotted` & Line width `< 0`), Gradient (4 hướng), Opacity (`120%`, `-5%`, `60%`), Corner radius (`< 0`), và nhập mã màu hex sai `"abc"`.
  3. Chọn khối có chữ (`text`/`button`) -> vào Tab `Text`: đổi nội dung, Font family (`Inter`, `Arial`, `Georgia`, `Times New Roman`, `Courier New`, `Verdana`), Cỡ chữ (`<= 0` rồi `18`), `B / I / U / S`, căn ngang (`left`/`center`/`right`), căn dọc (`top`/`middle`/`bottom`), màu chữ / nền / viền. Sau đó chọn khối `rect` và mở Tab `Text`.
  4. Giữ `Shift` chọn 2 khối khác màu/kích thước -> kiểm tra ô hiển thị `"Mixed"` -> đổi màu Fill và kéo Opacity.
- **Kết quả mong đợi:**
  - Khi chưa chọn khối nào: `Properties` hiển thị thông tin Board, công tắc `"Grid"` và danh sách Snapshots rút gọn (không có tab `Page`).
  - Tab `Style`: Canvas cập nhật tức thì (hiện UI không có toggle `Sketch`, `Copy/Paste Style` hay checkbox `Lock` trong Inspector); nhập sai báo: Opacity → `"Chỉ nhận giá trị 0% – 100%."`, Line width → `"Line width phải lớn hơn hoặc bằng 0."`, Corner radius → `"Corner radius phải lớn hơn hoặc bằng 0."`, mã hex sai bị chặn và báo lỗi hex (hiện hiển thị tiếng Anh dạng `"Invalid fill color hex (e.g. #FFFFFF)."`).
  - Tab `Text`: cỡ chữ `<= 0` báo `"Cỡ chữ phải lớn hơn 0."`; định dạng chữ hiển thị đúng trên Canvas (hiện chưa có toggle `Word Wrap`); khi chọn `rect`/`frame`/`image`, Tab `Text` hiển thị `"The selected element has no text properties."`.
  - Multi-select: thuộc tính khác nhau hiện `"Mixed"`; khi áp dụng giá trị mới, toàn bộ khối không bị khóa cập nhật đồng loạt, không mất thay đổi.

#### TC-07 — Khóa/Mở khóa khối trong bảng `Layers` & Chặn thao tác trên khối bị khóa (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Trên Canvas có 2 khối đang mở khóa (`locked: false`).
- **Các bước thực hiện:**
  1. Mở `RightSidebar > Tab Layers` -> nhấn biểu tượng ổ khóa (`Lock`) trên 1 khối để khóa lại.
  2. Chọn khối đã khóa -> quan sát Properties Panel -> thử kéo di chuyển hoặc nháy đúp vào khối đó trên Canvas (thử thêm với 1 component ghép bị khóa).
  3. Chọn khối còn lại đang mở khóa -> nhấn `Delete` / `Backspace` để xóa.
- **Kết quả mong đợi:**
  - Thao tác khóa/mở khóa được thực hiện tại bảng `Layers`.
  - Khi chọn khối đã khóa: Properties Panel hiện banner `"Khối đang bị khóa"` và vô hiệu hóa toàn bộ ô chỉnh sửa; kéo hoặc nháy đúp trên Canvas bị chặn kèm toast `"Khối đang bị khóa"` (với component ghép bị khóa: `"Component đang bị khóa"` — `"Mở khóa component trong bảng Layers trước khi thao tác."`).
  - Khối mở khóa bị xóa khỏi Canvas và mảng `nodes`.

#### TC-07b — Menu chuột phải (Context Menu) & Phím tắt thao tác nhanh (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Board đang mở ở chế độ `Can edit` và có ít nhất 2 khối chồng lên nhau.
- **Các bước thực hiện:**
  1. Chọn 1 hoặc nhiều khối -> mở Context Menu (chuột phải) hoặc dùng phím tắt: **Sao chép** (`Ctrl/Cmd+C`), **Dán** (`Ctrl/Cmd+V`), **Nhân bản** (`Ctrl/Cmd+D`).
  2. Chọn khối nằm dưới -> thử các lệnh thứ tự lớp trong Context Menu / phím tắt (`Ctrl/Cmd+]`, `Ctrl/Cmd+[`) và 4 nút ở Tab `Arrange`: **Đưa lên một lớp**, **Đẩy xuống một lớp**, **Đưa lên trên cùng**, **Đẩy xuống dưới cùng**.
  3. Chọn khối -> chọn **Xóa** trong Context Menu hoặc nhấn `Delete` / `Backspace`.
- **Kết quả mong đợi:**
  - Bản sao/dán giữ nguyên thuộc tính và dán lệch tọa độ (`+16 px`) để dễ phân biệt.
  - Thứ tự hiển thị (`zIndex`) cập nhật liền mạch ngay trên Canvas và đồng bộ với bảng `Layers`.
  - Khối bị xóa sạch khỏi Canvas; không phát sinh lỗi console trên cả Windows (`Ctrl`) và macOS (`Cmd`).

#### TC-08 — Khối `image` & Upload/Validation tệp ảnh (`AC-06`) · `Chưa triển khai (Placeholder hiện tại)`

- **Hiện trạng mã nguồn:** Kéo thả khối `image` hiện tạo khung hình chữ nhật placeholder có 2 đường chéo trên Canvas (`NodeView.vue`). **Chưa triển khai** trình chọn tệp ảnh từ máy, kiểm tra định dạng (`PNG`/`JPG`/`WEBP`) và kiểm tra dung lượng `10 MB` ở Frontend/Backend.
- **Kiểm thử hiện tại có thể chạy:** Kéo thả khối `image` lên Canvas -> di chuyển, resize, đổi viền/bo góc/opacity, khóa và xóa bình thường như các khối v1 khác.
- **Kịch bản mục tiêu khi triển khai xong upload ảnh:**
  - (a) Chèn ảnh `PNG`/`JPG`/`WEBP` `<= 10 MB` → hiển thị đúng tỷ lệ và lưu vào `assets/`.
  - (b) Chèn sai định dạng (`.gif`/`.svg`) → chặn và báo lỗi định dạng.
  - (c) Chèn ảnh `> 10 MB` → chặn và báo lỗi vượt quá dung lượng.

#### TC-09 — Gõ tiếng Việt Telex & VNI qua IME hệ điều hành (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Đang bật bộ gõ tiếng Việt Telex/VNI (UniKey/EVKey trên Windows hoặc bộ gõ macOS), board đang ở chế độ `Can edit`.
- **Các bước thực hiện:**
  1. Nháy đúp vào khối `text`, `button`, `input`, `navbar` (hoặc dùng công cụ `T`) để mở khung nhập trực tiếp trên Canvas (`TextEditorOverlay`), gõ `tieengs Vieetj` (Telex) và `tie62ng Vie65t` (VNI), nhấn `Backspace` trong lúc đang gõ dấu, rồi click ra ngoài (blur) khi kết thúc hoặc đang composition.
  2. Lặp lại thao tác gõ tiếng Việt trong ô `Content` của Tab `Text` (Properties Panel) và thử nhập chuỗi dài `> 200` ký tự.
- **Kết quả mong đợi:**
  - Hiển thị chính xác `"tiếng Việt"` (chuẩn hóa NFC), không lặp ký tự gốc, không rớt dấu khi blur; nhấn `Backspace` khi đang gõ IME không vô tình xóa mất khối trên Canvas.
  - Nhập vượt quá `200` ký tự bị chặn và báo `"Nội dung không được vượt quá 200 ký tự."`.

#### TC-10 — Render mượt Canvas với `>= 200` phần tử (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Board chứa tối thiểu `200` `ShapeNode` thuộc 7 loại v1.
- **Các bước thực hiện:** Pan (kéo bằng công cụ `H`, cuộn chuột hoặc phím mũi tên), zoom (`10%–800%`), chọn/di chuyển phần tử và gõ tiếng Việt trên Canvas.
- **Kết quả mong đợi:** Tương tác phản hồi mượt, không đứng khung hình hoặc mất ký tự.

---

### Nhóm 3. Định dạng `.fsd` ZIP & Schema Contract

#### TC-11 — Round-trip xuất & nhập gói `.fsd` hợp lệ (`AC-04`) · `Đã triển khai`

- **Tiền điều kiện:** Board có đủ 7 khối v1, nhiều sheet, `BoardMeta` hợp lệ, `snapshots` (và tệp trong `assets/` nếu có).
- **Các bước thực hiện:**
  1. Lưu/xuất ra tệp `.fsd` (ZIP chứa `manifest.json`, `document.json`, `assets/`, `snapshots/`).
  2. Mở lại tệp `.fsd` bằng menu `File > Open` hoặc kéo thả trực tiếp tệp `.fsd` vào cửa sổ ứng dụng (overlay `"Thả tệp .fsd để mở"`).
- **Kết quả mong đợi:** Toàn bộ `BoardMeta`, `BoardDocument`, các sheet, 7 khối, `snapshots` và `assetRef` khôi phục nguyên vẹn.

#### TC-12 — Từ chối `.fsd` hỏng cấu trúc, thiếu tệp bắt buộc hoặc vi phạm bảo mật ZIP (`AC-04`) · `Đã triển khai`

- **Tiền điều kiện:** Chuẩn bị các tệp `.fsd` lỗi: (a) thiếu `manifest.json` hoặc `document.json`, (b) JSON/ZIP bị hỏng, (c) vi phạm bảo mật ZIP (chứa symlink, đường dẫn `../` path traversal, entry `> 64 MiB` hoặc tổng giải nén `> 256 MiB`).
- **Các bước thực hiện:** Thực hiện mở/import từng tệp `.fsd` trên.
- **Kết quả mong đợi:**
  - (a), (b): Chặn mở và báo `"Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!"` (kèm chi tiết lỗi như `Thieu manifest.json`).
  - (c): Chặn mở và báo `"Tệp .fsd bị từ chối vì lý do bảo mật: {chi tiết}"`.

#### TC-13 — Từ chối `.fsd` có `schemaVersion` mới hơn app hỗ trợ (`AC-04`) · `Đã triển khai`

- **Tiền điều kiện:** `manifest.json` trong tệp `.fsd` có `schemaVersion > 1` (ví dụ `schemaVersion: 2`).
- **Các bước thực hiện:** Thực hiện mở/import tệp `.fsd`.
- **Kết quả mong đợi:** Chặn mở (mã `UNSUPPORTED_SCHEMA_VERSION`) và báo `"Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc! Phiên bản schemaVersion không được hỗ trợ (hỗ trợ v1)."`.

#### TC-14 — Từ chối `document.json` sai schema hoặc chứa khối ngoài 7 loại v1 (`AC-04`) · `Đã triển khai`

- **Tiền điều kiện:** `document.json` có trường lạ không nằm trong contract (`deny_unknown_fields`) hoặc `kind` ngoài 7 khối v1 (ví dụ `table`, `line`, `checkbox`).
- **Các bước thực hiện:** Thực hiện parse/import `document.json`.
- **Kết quả mong đợi:** Parse thất bại rõ ràng, không nạp dữ liệu sai cấu trúc vào state hiện tại.

#### TC-15 — Mở `.fsd` bị thiếu tài nguyên trong `assets/` (`AC-04`) · `Đã triển khai`

- **Tiền điều kiện:** Tệp `.fsd` hợp lệ nhưng thiếu 1 hoặc nhiều tệp được tham chiếu bởi `assetRef` trong `assets/`.
- **Các bước thực hiện:** Mở tệp `.fsd` trong ứng dụng.
- **Kết quả mong đợi:** Board vẫn mở thành công; khối bị thiếu ảnh hiển thị placeholder và hiện toast cảnh báo `"Một số tài nguyên bị thiếu"` kèm chi tiết `"Thiếu {N} asset trong gói .fsd: ..."`.

---

### Nhóm 4. Crash Safety & CRDT Merge (`loro` + Diff View)

#### TC-16 — Chịu lỗi ghi gián đoạn, khôi phục `.bak` & nhật ký WAL (`AC-03`) · `Đã triển khai`

- **Tiền điều kiện:** Quá trình ghi file xuống đĩa bị gián đoạn (force kill, tệp chính bị hỏng, hoặc phần cuối nhật ký WAL `FWAL` bị cắt ngang/sai CRC32).
- **Các bước thực hiện:** Mở lại ứng dụng và nạp lại board sau sự cố.
- **Kết quả mong đợi:**
  - Nhờ atomic write (`.tmp` + `sync_all()` + rename), bản dự phòng `.bak` và WAL có CRC32, dữ liệu hợp lệ trước sự cố được khôi phục nguyên vẹn; tệp hỏng được cách ly sang `.corrupt-*`.
  - Ứng dụng hiện cảnh báo `StorageWarning` tương ứng (ví dụ `"Tệp chính bị lỗi, bảng đã được khôi phục từ bản dự phòng (.bak)."` hoặc `"Phần cuối nhật ký WAL bị cắt do tắt đột ngột; đã giữ lại toàn bộ dữ liệu hợp lệ trước đó."`).

#### TC-17 — Hợp nhất thay đổi không đụng độ qua `loro::LoroDoc` (`AC-02`) · `Đã triển khai`

- **Tiền điều kiện:** Hai bản sao `loro::LoroDoc` khởi tạo từ cùng trạng thái gốc và sửa trên 2 khối (hoặc 2 thuộc tính) khác nhau.
- **Các bước thực hiện:** Đồng bộ cập nhật từ `LoroDoc` A sang `LoroDoc` B và ngược lại.
- **Kết quả mong đợi:** Hai `LoroDoc` tự động hội tụ về cùng trạng thái nhất quán, không mất cập nhật.

#### TC-18 — Xung đột đồng thời → Modal `"Xung đột khi hợp nhất"` (Diff View) (`AC-02`) · `Đã triển khai`

- **Tiền điều kiện:** Máy A và Máy B (đều có quyền `Can edit`) cùng sửa một thuộc tính của cùng `ShapeNode` hoặc một bên sửa / một bên xóa (`field_modified`, `edit_vs_delete`, `delete_vs_edit`) khi offline rồi kết nối lại.
- **Các bước thực hiện:**
  1. Kết nối lại để kích hoạt merge -> quan sát modal `"Xung đột khi hợp nhất"` (kiểm tra thêm rằng peer `Can view` không bị hiện modal này).
  2. So sánh xem trước 2 bên `"Bản của bạn"` và `"Bản từ nhóm"` (nhấn `Space` để mở Quick Look phóng to; thử chọn trộn từng thuộc tính để xem `"Kết quả hợp nhất"`).
  3. Thử các nút chọn nhanh `"Giữ hết của bạn"`, `"Lấy hết từ nhóm"`, sau đó thử `"Tự động hợp nhất"` hoặc `"Áp dụng lựa chọn"`.
- **Kết quả mong đợi:**
  - Modal hiển thị trực quan đầy đủ các xung đột trên cả trang chính lẫn các tab, lưu tạm vào `.conflicts.json` đến khi giải quyết xong.
  - Khi bấm `"Áp dụng lựa chọn"` hoặc `"Tự động hợp nhất"`, dữ liệu hợp nhất sạch sẽ, không hỏng cấu trúc `ShapeNode` và hiện toast `"Đã áp dụng bản hợp nhất"`.

---

### Nhóm 5. Phòng chia sẻ P2P (Team Space) & Phân quyền

> **Lưu ý kiến trúc hiện tại:** Chia sẻ P2P trong code hiện hoạt động theo **từng tệp `.fsd` (mỗi board mở một phòng P2P riêng kèm mã mời `fsd-invite:<base64url>` và đồng bộ toàn bộ các Sheet bên trong board đó)**; chưa chia sẻ một thư mục chứa nhiều tệp `.fsd` độc lập bằng chung 1 mã.

#### TC-19 — Chia sẻ board thành phòng P2P & đồng bộ nhiều Sheet (`AC-01`) · `Đã triển khai`

- **Tiền điều kiện:** Chủ phòng (`Owner`) đang mở một board (có thể có nhiều Sheet) trên bản Desktop.
- **Các bước thực hiện:** Nhấn nút chia sẻ trên Topbar (`"Chia sẻ file"`) -> bấm `"Tạo link phòng"` -> sao chép mã `fsd-invite:...` -> Peer B tham gia phòng bằng mã này.
- **Kết quả mong đợi:** Phòng P2P được tạo thành công, hiển thị bảng `"Quản lý quyền truy cập"`; Peer B thấy đầy đủ nội dung và các Sheet trong board được đồng bộ sang máy.

#### TC-20 — Tham gia phòng P2P bằng mã mời hợp lệ & mặc định `Can view` (`AC-07`) · `Đã triển khai`

- **Tiền điều kiện:** Owner đã tạo phòng P2P và gửi mã `fsd-invite:...` cho Peer B.
- **Các bước thực hiện:** Ở Home, Peer B nhấn `"Tham gia phòng P2P"` -> dán mã mời vào ô `"Link hoặc mã phòng *"` và nhập `"Tên hiển thị của bạn *"` -> xác nhận tham gia -> quan sát Editor.
- **Kết quả mong đợi:**
  - Peer B vào phòng thành công với quyền mặc định `"Chỉ xem (View)"` (`Can view`).
  - Topbar hiện nhãn `"Chế độ chỉ xem"`; Inspector hiển thị `"Chế độ Chỉ xem (Can view)"` ở dạng chỉ đọc (vẫn xem được thông số); Tab `History` báo `"Quyền Chỉ xem — không thể lưu hoặc khôi phục mốc."`; Context Menu chuột phải chỉ còn duy nhất mục `"Sao chép"`.

#### TC-21 — Từ chối tham gia khi thiếu thông tin hoặc sai mã mời P2P (`AC-07`, `NFR-05`) · `Đã triển khai`

- **Tiền điều kiện:** Đang mở hộp thoại `"Tham gia phòng P2P"` (`JoinRoomModal`).
- **Các bước thực hiện:** Lần lượt thử bấm tham gia khi: (a) để trống mã mời, (b) có mã mời nhưng để trống tên hiển thị, (c) nhập mã mời sai định dạng (bản Desktop/Tauri).
- **Kết quả mong đợi:**
  - (a) Chặn và báo `"Vui lòng dán mã mời P2P."`.
  - (b) Chặn và báo `"Vui lòng nhập tên hiển thị của bạn."`.
  - (c) Chặn và báo `"Mã mời P2P không hợp lệ. Hãy dán đúng mã fsd-invite:... do chủ phòng tạo."`.

#### TC-22 — Chặn ghi tuyệt đối với `Can view` ở UI và tầng Rust (`AC-07`) · `Đã triển khai`

- **Tiền điều kiện:** Peer B đang ở trong phòng P2P với quyền `Can view`.
- **Các bước thực hiện:** Peer B thử kéo thả, sửa thuộc tính, xóa khối, tạo snapshot trên UI; hoặc gửi trực tiếp lệnh/gói `loro` update xuống tầng Rust/Gossip.
- **Kết quả mong đợi:** Mọi thao tác ghi đều bị chặn ở cả UI lẫn tầng Rust (`"Bạn chỉ có quyền xem trong phòng này."`), gói cập nhật trái phép từ peer `Can view` bị loại bỏ; dữ liệu trên mọi peer không đổi.

#### TC-23 — Quyền `Can edit` đồng bộ thay đổi vẽ & con trỏ giữa các peer (`AC-01`) · `Đã triển khai`

- **Tiền điều kiện:** Peer B đã được Owner cấp quyền `Can edit` trong phòng P2P.
- **Các bước thực hiện:** Peer B di chuyển con trỏ, thêm/sửa/xóa `ShapeNode` trên board.
- **Kết quả mong đợi:** Con trỏ kèm tên hiển thị và mọi thay đổi `ShapeNode` đồng bộ tức thì lên Owner và các peer khác.

#### TC-24 — Đo ngưỡng độ trễ realtime: cursor, data & LAN (`AC-01`) · `Đã triển khai (Cần đo thủ công trên 2 máy)`

- **Tiền điều kiện:** Hai máy chạy bản Desktop kết nối cùng phòng P2P trong mạng LAN và qua Internet/relay.
- **Các bước thực hiện:** Đo độ trễ hiển thị con trỏ, độ trễ đồng bộ thay đổi `ShapeNode` và độ trễ trong mạng LAN.
- **Kết quả mong đợi:** Cursor `< 100ms`, đồng bộ dữ liệu `< 1s`, trong mạng LAN `< 50ms`.

### Bảng ma trận bao phủ Unit Test & Kiểm thử Sprint 1 (`DRA-25`)

| Test ID           | Trạng thái        | AC               | Unit Test tự động bao phủ                                                                                                                                                                                                           | Kiểm thử thủ công (Manual Smoke Test)                                                          |
| ----------------- | ----------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `TC-01` → `TC-04` | `Đã triển khai`   | `AC-03`          | `tests/boardValidation.test.ts`, `tests/persistedMockAdapter.test.ts`, `crates/fsd-core/src/utils/save.rs`                                                                                                                          | Home offline (`Personal`/`Team Space`), tự tạo `Untitled.fsd`, đổi tên inline, auto-save 300ms |
| `TC-05`, `TC-05b` | `Đã triển khai`   | `AC-06`          | `packages/contract/tests/contract.test.ts`, `tests/mockAdapterCommands.test.ts`, `tests/library.test.ts`, `tests/parts.test.ts`, `tests/sheets.test.ts`, `tests/quickBar.test.ts`, `tests/connector.test.ts`, `tests/tools.test.ts` | Kéo thả đủ 7 khối v1, chuyển Sheet, dùng `QuickBar` (`1..9, 0`) & `Connector`                  |
| `TC-06`, `TC-06b` | `Đã triển khai`   | `AC-06`          | `tests/propertyUtils.test.ts`, `tests/mockAdapterCommands.test.ts`, `tests/grid.test.ts`                                                                                                                                            | Kiểm tra 3 tab `Style`/`Text`/`Arrange`, trạng thái 0 chọn & Multi-select `"Mixed"`            |
| `TC-07`, `TC-07b` | `Đã triển khai`   | `AC-06`          | `tests/zorder.test.ts`, `tests/mockAdapterCommands.test.ts`, `tests/layers.test.ts`, `tests/layerMove.test.ts`                                                                                                                      | Khóa trong bảng `Layers`, Context Menu 8 mục & phím tắt `Ctrl/Cmd+C/V/D/[/]`                   |
| `TC-08`           | `Chưa triển khai` | `AC-06`          | _(Chỉ có kiểm tra asset archive ở `crates/fsd-core/src/utils/fsd_archive.rs`; chưa có UI upload ảnh)_                                                                                                                               | Kiểm tra khối `image` placeholder hiện tại; test upload ảnh sau khi triển khai                 |
| `TC-09`           | `Đã triển khai`   | `AC-06`          | `tests/textEdit.test.ts`, `tests/propertyUtils.test.ts`                                                                                                                                                                             | Gõ Telex/VNI trên Canvas (`TextEditorOverlay`) & Tab `Text`, giới hạn 200 ký tự                |
| `TC-10`           | `Đã triển khai`   | `AC-06`          | `tests/scroll.test.ts`, `tests/keyPan.test.ts`, `tests/hierarchy.test.ts`                                                                                                                                                           | Pan/zoom/chọn/gõ tiếng Việt với `>= 200` phần tử                                               |
| `TC-11` → `TC-15` | `Đã triển khai`   | `AC-04`          | `crates/fsd-contract/tests/contract_tests.rs`, `crates/fsd-core/src/utils/fsd_archive.rs`, `src-tauri/src/commands/fsd.rs`                                                                                                          | Export/Import `.fsd` ZIP, kéo thả file, file hỏng/quá version/bảo mật/thiếu asset              |
| `TC-16` → `TC-18` | `Đã triển khai`   | `AC-02`, `AC-03` | `crates/fsd-core/src/utils/wal.rs`, `crates/fsd-core/src/utils/save.rs`, `crates/fsd-core/src/core/merge_conflict.rs`, `crates/fsd-core/src/core/core.rs`                                                                           | Crash recovery (`.bak` + WAL), merge `LoroDoc` & modal `"Xung đột khi hợp nhất"`               |
| `TC-19` → `TC-24` | `Đã triển khai`   | `AC-01`, `AC-07` | `crates/fsd-core/src/core/core.rs`, `src-tauri/src/commands/p2p.rs`                                                                                                                                                                 | Chia sẻ phòng `fsd-invite:...`, tham gia, chặn ghi `Can view`, đo độ trễ LAN                   |

---

## Phần B — Sprint 2: Core Stability & Collaboration (`TC-25` → `TC-31`, phục vụ `DRA-27`)

#### TC-25 — P2P Mesh & tái đồng bộ sau mất kết nối (`AC-02`) · `Đã triển khai`

- **Tiền điều kiện:** 3 máy A (`Owner`), B, C đang cùng cộng tác trong phòng P2P.
- **Các bước thực hiện:** Máy A tắt app hoặc mất mạng đột ngột -> B & C tiếp tục vẽ -> Máy A mở lại và kết nối lại phòng.
- **Kết quả mong đợi:** B & C vẫn đồng bộ bình thường; khi A kết nối lại, dữ liệu hai bên merge nhất quán qua CRDT (nếu có đụng độ sẽ mở modal `"Xung đột khi hợp nhất"`).

#### TC-26 — Owner đổi quyền `Can view` ↔ `Can edit` tức thì (`AC-07`) · `Đã triển khai`

- **Tiền điều kiện:** Peer B đang ở trong phòng P2P với quyền `Can view`.
- **Các bước thực hiện:**
  1. Owner mở `"Quản lý quyền truy cập"` -> chọn menu quyền của Peer B (`PeerRoleMenu`) -> đổi sang `"Cấp quyền sửa (Edit)"`, rồi đổi ngược lại `"Chỉ xem (View)"`.
  2. Kiểm tra guard ở tầng Rust khi Owner thử tự thay đổi quyền của chính mình.
- **Kết quả mong đợi:**
  - Quyền có hiệu lực tức thì không cần Peer B rời phòng; Owner nhận toast `"Đã cấp quyền chỉnh sửa"` / `"Đã chuyển sang chỉ xem"`.
  - Tầng Rust chặn Owner tự đổi quyền với thông báo `"Chủ phòng không thể tự thay đổi quyền của chính mình."`.

#### TC-27 — Quản trị phòng P2P: Đóng phòng / Thu hồi mã / Kick thành viên (`AC-07`) · `Triển khai một phần`

- **Tiền điều kiện:** Owner và Peer B đang ở trong phòng P2P.
- **Đã triển khai — Đóng phòng (`close_p2p_room`):**
  - **Các bước thực hiện:** Owner mở hộp thoại chia sẻ -> bấm `"Đóng phòng"`.
  - **Kết quả mong đợi:** Phòng P2P dừng chia sẻ cục bộ, board trở về trạng thái chưa chia sẻ, giữ nguyên dữ liệu local và hiện toast `"Đã dừng chia sẻ phòng"`.
- **Chưa triển khai:**
  - Tạo lại mã mời mới để thu hồi mã cũ.
  - Mời (`Kick`) một thành viên cụ thể ra khỏi phòng P2P.

#### TC-28 — Bảng Layers (`RightSidebar > Layers`): `zIndex`, lồng cấp, `visible` & `locked` (`AC-06`) · `Đã triển khai`

- **Tiền điều kiện:** Board có nhiều `ShapeNode` chồng lên nhau (và có thể có `frame`).
- **Các bước thực hiện:** Mở tab `Layers` -> kéo thả thay đổi thứ tự `zIndex` hoặc lồng khối vào/ra `frame` -> bấm icon Mắt (`Eye`/`EyeOff`) để ẩn/hiện -> bấm icon Ổ khóa (`Lock`/`LockOpen`) để khóa/mở khóa -> nhóm các khối (`groupId`) và di chuyển.
- **Kết quả mong đợi:** Thứ tự hiển thị, trạng thái ẩn/hiện, khóa và di chuyển nhóm trên Canvas cập nhật khớp tức thì với bảng `Layers`.

#### TC-29 — Undo/Redo cục bộ trong phiên (`AC-05`) · `Đã triển khai`

- **Tiền điều kiện:** Người dùng thực hiện nhiều thao tác sửa trên Canvas (có thể đang ở phòng P2P cùng peer khác).
- **Các bước thực hiện:** Nhấn `Ctrl/Cmd+Z` nhiều lần (hoặc nút Undo) -> nhấn `Ctrl/Cmd+Shift+Z` / `Ctrl+Y` (hoặc nút Redo).
- **Kết quả mong đợi:** `LoroDoc UndoManager` (tối đa 100 bước) chỉ hoàn tác/làm lại đúng thao tác cá nhân (không hoàn tác nhầm thao tác của peer khác); khi hết lịch sử, nút Undo/Redo bị vô hiệu hóa.

#### TC-30 — Auto-snapshot & tạo Snapshot thủ công trong Tab `History` (`AC-05`) · `Đã triển khai`

- **Tiền điều kiện:** Đang chỉnh sửa board ở chế độ `Can edit`.
- **Các bước thực hiện:**
  1. Chỉnh sửa board rồi chờ kích hoạt Auto-snapshot (lưu tối đa `20` mốc tự động, có chống trùng lặp).
  2. Mở `RightSidebar > Tab History` -> thử lọc `Tất cả` / `Thủ công` / `Tự động` -> tạo mốc thủ công -> thử nhập tên `> 60` ký tự.
- **Kết quả mong đợi:**
  - Các mốc snapshot hiển thị kèm mốc thời gian và lọc đúng theo loại.
  - Nhập tên `> 60` ký tự bị chặn và báo `"Tên bản snapshot không được vượt quá 60 ký tự."`.

#### TC-31 — Khôi phục Snapshot & mốc dự phòng tự động (`AC-05`) · `Đã triển khai`

- **Tiền điều kiện:** Đã có các mốc `DocumentSnapshot` trước đó ở Tab `History`.
- **Các bước thực hiện:** Chọn một mốc cũ -> bấm Khôi phục (thử cả chế độ Solo và phòng P2P Shared).
- **Kết quả mong đợi:**
  - Hộp thoại xác nhận hiển thị: ở Solo `"Tự động lưu mốc dự phòng trước khi khôi phục."`, ở Shared `"Khôi phục sẽ ghi đè thay đổi hiện tại của phòng. Tiếp tục?"`.
  - Sau khi xác nhận, hệ thống tự tạo mốc an toàn `"Trước khi khôi phục"`, khôi phục Canvas về đúng trạng thái mốc đã chọn và hiện toast `"Đã khôi phục phiên bản thành công!"`.

---

## Phần C — Sprint 3: Polish, Distribution & QA (`TC-32` → `TC-37`, phục vụ `DRA-23`)

#### TC-32 — Export PNG (toàn bộ sheet / chọn Frame cụ thể) & Export PDF (`OQ-01`, `FR-09`) · `Triển khai một phần (PNG xong, chờ PDF)`

- **Đã triển khai (PNG):** Nút `Export` trên Topbar / menu `File → Export` mở hộp thoại `ExportModal` hỗ trợ xuất PNG (`1x / 2x / 3x`, nền trắng / trong suốt, kèm lưới tùy chọn) cho **Toàn bộ sheet hiện tại** hoặc **Chọn Frame cụ thể** (tích chọn từng Frame hoặc tất cả, xuất riêng từng tệp `.png`, tự chống trùng tên).
- **Chưa triển khai (PDF):** Xuất PDF 1 trang hoặc nhiều trang.

#### TC-33 — Export Selected (PNG) & Validation trang trống (`FR-09`) · `Đã triển khai (PNG)`

- **Tiền điều kiện:** Đang mở board có các khối hiển thị trên Canvas.
- **Các bước thực hiện:** Chọn 1 hoặc nhiều khối (hoặc 1 Frame) -> bấm `Export` -> kiểm tra mục **Khối đang chọn** được chọn sẵn -> xuất PNG; thử mở `Export` trên sheet trống hoặc khi chưa chọn khối.
- **Kết quả mong đợi:** Chỉ xuất đúng các khối đã chọn (không dính khối ngoài vùng chọn); sheet trống hiển thị cảnh báo `"Sheet hiện tại chưa có khối nào"` và vô hiệu hóa nút xuất; chưa chọn khối thì mục **Khối đang chọn** bị vô hiệu hóa.

#### TC-34 — Dark Mode: chuyển giao diện không đổi màu thiết kế (`FR-10`) · `Đã triển khai`

- **Tiền điều kiện:** Board có các khối với màu `fill` và `color` riêng.
- **Các bước thực hiện:** Chuyển chế độ Sáng/Tối từ thanh menu (`WebMenuBar` / `useTheme`) -> kiểm tra UI Shell & nền Canvas -> tải lại / đóng mở lại ứng dụng.
- **Kết quả mong đợi:** Toàn bộ UI Shell và nền Canvas chuyển tối (gắn class `.dark`); màu `fill`/`color` của các `ShapeNode` giữ nguyên; tùy chọn Dark Mode được lưu bền vững trong `localStorage["fsd.theme"]`.

#### TC-35 — Xuất PNG khi đang ở Dark Mode (`FR-10`) · `Đã triển khai`

- **Tiền điều kiện:** Đang bật Dark Mode và mở board có nội dung.
- **Các bước thực hiện:** Mở hộp thoại `Export` -> thử xuất PNG với cả 2 tùy chọn **Nền trắng** và **Trong suốt**.
- **Kết quả mong đợi:** Ảnh PNG xuất ra tuân theo đúng tùy chọn nền trắng (`#FFFFFF`) hoặc trong suốt, không bị ám màu nền tối của UI.

#### TC-36 — Auto-update Tauri Updater (`minisign`) (`FR-07`) · `Chưa triển khai (Chờ DRA-21)`

- **Hiện trạng mã nguồn:** Chưa tích hợp Tauri Updater (`minisign`) trong `src-tauri/`.
- **Kịch bản mục tiêu sau khi hoàn tất `DRA-21`:** Gói cập nhật có chữ ký `minisign` hợp lệ tự lưu board rồi restart lên bản mới; gói sai chữ ký bị hủy cài đặt và báo lỗi rõ ràng.

#### TC-37 — Auto-update khi mất mạng hoặc chọn cập nhật sau (`FR-07`) · `Chưa triển khai (Chờ DRA-21)`

- **Hiện trạng mã nguồn:** Phụ thuộc `DRA-21`.
- **Kịch bản mục tiêu sau khi hoàn tất `DRA-21`:** Ngắt mạng giữa lúc tải báo lỗi và giữ app chạy ổn định; chọn `"Cập nhật sau"` không tự khởi động lại ứng dụng.
