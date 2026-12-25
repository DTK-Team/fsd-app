# Tài liệu API — `FSDCore`

`FSDCore` là lõi đồng bộ P2P (dùng `iroh`, `iroh-gossip`, `iroh-blobs` và `loro` CRDT).  
Dữ liệu lưu trữ trên ổ cứng được tổ chức dưới thư mục gốc `core_path`:

```text
<core_path>/
├── assets/          # Kho lưu trữ ảnh/file của iroh-blobs (FsStore)
└── rooms/           # Snapshot LoroDoc của từng phòng (<topic_id>.fsd)
```

![alt text](image.png)

Cấu trúc dữ liệu bên trong `LoroDoc`:

```text
doc
├── permissions (LoroMap)       # { "<peer_id>": "owner" | "editor" | "readonly" }
└── sheets (LoroMap)
      └── "<sheet_id>" (LoroMap)
            ├── "components" (LoroMap)          # { "<comp_id>": { ...props } }
            └── "layer_order" (LoroMovableList) # ["comp_id_1", "comp_id_2", ...]
```

---

## 1. Khởi tạo & Quản lý phòng

### `FSDCore::init(secret_key_bytes, core_path) -> anyhow::Result<FSDCore>`
Khởi tạo node P2P (`Endpoint`, `Gossip`, `BlobsProtocol`, `Router`) và tạo sẵn hai thư mục `assets/` và `rooms/`.
* `secret_key_bytes: Option<[u8; 32]>` — Khóa bí mật cố định (truyền `Some(...)` để giữ nguyên Peer ID giữa các lần mở app, hoặc `None` để sinh ngẫu nhiên).
* `core_path: PathBuf` — Đường dẫn thư mục gốc chứa dữ liệu của app.

### `create_room(my_presence, event_tx) -> anyhow::Result<TopicId>`
Tạo phòng mới với `TopicId` ngẫu nhiên, tự động gán người tạo làm `RoomRole::Owner` và lên lịch auto-save.
* `my_presence: PeerPresence` — Thông tin hiển thị của bản thân (`peer_id`, `display_name`, `color`).
* `event_tx: mpsc::UnboundedSender<CoreEvent>` — Kênh nhận sự kiện từ mạng đẩy lên tầng UI.

### `open_room(topic_id, snapshot_bytes, bootstrap_peers, my_presence, event_tx) -> anyhow::Result<()>`
Mở một phòng cũ hoặc kết nối vào phòng bạn bè. Tự động nạp snapshot cũ từ `<core_path>/rooms/<topic_id>.fsd` nếu `snapshot_bytes` là `None`.
* `topic_id: TopicId` — ID của phòng cần mở.
* `snapshot_bytes: Option<Vec<u8>>` — Dữ liệu snapshot nạp từ ngoài (thường truyền `None` để core tự đọc file `.fsd`).
* `bootstrap_peers: Vec<EndpointId>` — Danh sách peer ban đầu để dò đường nối vào mesh (truyền `vec![]` nếu tự mở phòng một mình).
* `my_presence: PeerPresence` — Thông tin hiển thị của bản thân.
* `event_tx: mpsc::UnboundedSender<CoreEvent>` — Kênh nhận sự kiện `CoreEvent`.

### `create_invite_code(topic_id) -> anyhow::Result<String>`
Sinh chuỗi mã mời gọn `fsd-invite:<base64url>` chứa `topic_id` và `bootstrap_peers` để gửi cho bạn bè. Chỉ **Owner** mới được phép gọi.
* `topic_id: &TopicId` — ID của phòng đang mở.

### `join_room_by_invite(invite_code, snapshot_bytes, my_presence, event_tx) -> anyhow::Result<TopicId>`
Giải mã chuỗi `fsd-invite:<base64url>` (hoặc JSON `RoomInvite` cũ) rồi tự động gọi `open_room`. Trả về `TopicId` của phòng vừa vào.
* `invite_code: &str` — Mã mời nhận được từ `create_invite_code` (hoặc JSON cũ).
* `snapshot_bytes: Option<Vec<u8>>` — Dữ liệu snapshot cũ (thường truyền `None`).
* `my_presence: PeerPresence` — Thông tin hiển thị của bản thân.
* `event_tx: mpsc::UnboundedSender<CoreEvent>` — Kênh nhận sự kiện `CoreEvent`.

### `close_room(topic_id)`
Đóng phòng: gỡ khỏi `active_rooms`, dừng task nhận tin mạng, hủy cờ auto-save đang chờ và ép lưu ngay toàn bộ `LoroDoc` xuống `<core_path>/rooms/<topic_id>.fsd`.
* `topic_id: &TopicId` — ID của phòng cần đóng.

---

## 2. Thao tác Canvas & Sheet (CRDT + Auto-Save 3s)

Mọi thao tác dưới đây đều tự động chốt `doc.commit()`, lên lịch **auto-save sau 3 giây** (throttle bằng `AtomicBool`, ghi đè nguyên tử qua file `.tmp`), và broadcast gói `MSG_DELTA` ra mạng.

### `add_sheet(topic_id, sheet_id) -> anyhow::Result<()>`
Tạo mới 1 sheet rỗng (gồm `components` và `layer_order`) nếu chưa tồn tại. An toàn CRDT khi hai peer cùng tạo trùng `sheet_id`.
* `topic_id: &TopicId` — ID phòng.
* `sheet_id: &str` — Tên/ID định danh của sheet.

### `add_component(topic_id, sheet_id, comp) -> anyhow::Result<()>`
Thêm 1 component vào sheet (gọi lại `add_components_batch` với vector 1 phần tử).
* `topic_id: &TopicId` — ID phòng.
* `sheet_id: &str` — ID của sheet chứa component.
* `comp: ComponentInput` — Dữ liệu component (`id: String`, `props: serde_json::Value`).

### `add_components_batch(topic_id, sheet_id, comps) -> anyhow::Result<()>`
Thêm hàng loạt component vào sheet trong **đúng 1 commit** và **1 gói `MSG_DELTA`** (tối ưu cho undo/redo và băng thông). Tự tạo sheet nếu chưa có.
* `topic_id: &TopicId` — ID phòng.
* `sheet_id: &str` — ID của sheet.
* `comps: Vec<ComponentInput>` — Danh sách các component cần thêm.

### `move_layer(topic_id, sheet_id, comp_id, new_index) -> anyhow::Result<()>`
Đổi thứ tự z-index của một component bên trong `layer_order` của riêng sheet đó (dùng `LoroMovableList::mov`).
* `topic_id: &TopicId` — ID phòng.
* `sheet_id: &str` — ID của sheet (bắt buộc phải tồn tại).
* `comp_id: &str` — ID của component cần di chuyển.
* `new_index: usize` — Vị trí z-index mới (tự động kẹp trong khoảng hợp lệ `0..len`).

---

## 3. Tương tác Real-time & Phân quyền

### `update_cursor(topic_id, x, y) -> anyhow::Result<()>`
Gửi tọa độ con trỏ chuột tức thời qua `gossip` (không ghi vào `LoroDoc`, không lưu đĩa).
* `topic_id: &TopicId` — ID phòng.
* `x: f64`, `y: f64` — Tọa độ chuột trên canvas.

### `FSDCore::get_peer_role_from_doc(doc, peer_id) -> RoomRole`
Hàm tĩnh đọc quyền của một peer từ `LoroMap("permissions")`. Nếu chưa được cấp quyền thì mặc định trả về `RoomRole::ReadOnly`.
* `doc: &LoroDoc` — Tham chiếu tới `LoroDoc` của phòng.
* `peer_id: &str` — Chuỗi ID (`EndpointId`) của peer cần kiểm tra.

### `set_peer_role(topic_id, target_peer_id, new_role) -> anyhow::Result<()>`
Thay đổi quyền của thành viên trong phòng và broadcast delta. Chỉ **Owner** mới được phép gọi.
* `topic_id: &TopicId` — ID phòng.
* `target_peer_id: &str` — Chuỗi `EndpointId` của người được đổi quyền.
* `new_role: RoomRole` — Quyền mới (`Owner`, `Editor`, `ReadOnly`).

---

## 4. Quản lý Asset / Ảnh (`iroh-blobs`)

### `add_asset_bytes(bytes) -> anyhow::Result<String>`
Lưu dữ liệu ảnh thô từ RAM vào `FsStore` và gắn tag `asset:<hash>` để tránh bị GC dọn mất. Trả về chuỗi hex BLAKE3 hash (64 ký tự).
* `bytes: Vec<u8>` — Dữ liệu nhị phân của file/ảnh.

### `add_asset_file(path) -> anyhow::Result<String>`
Đọc file trực tiếp từ đường dẫn ổ cứng đưa vào `FsStore` và gắn tag bảo vệ. Trả về chuỗi hex BLAKE3 hash.
* `path: impl AsRef<Path>` — Đường dẫn tới file trên máy.

### `get_asset_bytes(hash_hex) -> anyhow::Result<Option<Vec<u8>>>`
Đọc lại dữ liệu ảnh từ `FsStore` để đẩy lên UI vẽ. Trả về `Ok(None)` nếu ảnh chưa có trong máy.
* `hash_hex: &str` — Chuỗi hex BLAKE3 hash của ảnh.

### `remove_asset(hash_hex) -> anyhow::Result<()>`
Gỡ tag `asset:<hash>` để cho phép `FsStore` giải phóng dung lượng đĩa.
* `hash_hex: &str` — Chuỗi hex BLAKE3 hash của ảnh cần xóa.

### `ensure_asset(topic_id, hash_hex, peers, event_tx) -> anyhow::Result<bool>`
Kiểm tra ảnh trong máy: trả `Ok(true)` nếu đã có sẵn; nếu chưa có thì trả `Ok(false)` và tự chạy task nền kéo ảnh từ danh sách `peers` qua `iroh-blobs` (xong sẽ bắn `CoreEvent::AssetReady` hoặc `AssetError`).
* `topic_id: &TopicId` — ID phòng.
* `hash_hex: &str` — Chuỗi hex BLAKE3 hash cần kiểm tra/tải.
* `peers: Vec<EndpointId>` — Danh sách các peer để kéo ảnh về.
* `event_tx: mpsc::UnboundedSender<CoreEvent>` — Kênh báo kết quả tải ảnh.



---

## 5. Cơ chế bắn sự kiện (`CoreEvent`)

`FSDCore` giao tiếp một chiều từ lõi mạng lên tầng UI thông qua kênh bất đồng bộ **`tokio::sync::mpsc::unbounded_channel::<CoreEvent>()`**.
* Khi gọi `create_room`, `open_room` hoặc `join_room_by_invite`, tầng ngoài tạo cặp `(event_tx, mut event_rx)` và truyền `event_tx` vào.
* Task nền (`spawn_receiver_task`) và các task tải ảnh (`auto_fetch_hashes`, `ensure_asset`) sẽ tự động gửi `CoreEvent` qua `event_tx`.
* Tầng UI/server chỉ cần chạy 1 vòng lặp `while let Some(ev) = event_rx.recv().await { ... }` để cập nhật giao diện theo thời gian thực.

### Các biến thể của `CoreEvent`

| Sự kiện | Ý nghĩa | Các trường dữ liệu |
|---|---|---|
| **`PeerJoined`** | Có peer mới vừa nối vào mesh P2P của phòng. Core tự gửi `Presence` và `MSG_SYNC_REQ` sau 200ms. | `topic_id: TopicId`, `peer_id: EndpointId` |
| **`PeerLeft`** | Một peer vừa ngắt kết nối hoặc rớt mạng khỏi phòng. | `topic_id: TopicId`, `peer_id: EndpointId` |
| **`PresenceUpdated`** | Nhận được thông tin hiển thị (tên, màu) của một peer trong phòng. | `topic_id: TopicId`, `presence: PeerPresence` |
| **`DeltaApplied`** | `LoroDoc` vừa import thành công dữ liệu mới (`SyncRes` hoặc `Delta`) và **có thay đổi thực sự** (`after != before`). Tầng UI đọc lại `doc` để vẽ lại canvas. | `topic_id: TopicId`, `from: EndpointId` |
| **`SyncError`** | Có lỗi khi giải mã gói tin mạng, import `LoroDoc` hoặc lỗi tầng `gossip`. | `topic_id: TopicId`, `message: String` |
| **`CursorMoved`** | Nhận được tọa độ con trỏ chuột real-time từ bạn bè (không lưu vào `LoroDoc`). | `topic_id: TopicId`, `cursor: CursorUpdate` |
| **`AssetReady`** | Đã tải xong file/ảnh qua `iroh-blobs` và gắn tag lưu vào `<core_path>/assets/`. Có thể gọi `get_asset_bytes(hash)` để hiển thị lên UI. | `topic_id: TopicId`, `hash: String` |
| **`AssetError`** | Tải ảnh nền qua `iroh-blobs` thất bại. | `topic_id: TopicId`, `hash: String`, `message: String` |
| **`RoleChanged`** | Quyền hạn của chính máy hiện tại (`my_id`) trong `permissions` vừa thay đổi sau khi đồng bộ. | `topic_id: TopicId`, `peer_id: String`, `new_role: RoomRole` |

### Ví dụ lắng nghe sự kiện ở tầng ngoài

```rust
let (event_tx, mut event_rx) = mpsc::unbounded_channel::<CoreEvent>();

tokio::spawn(async move {
    while let Some(ev) = event_rx.recv().await {
        match ev {
            CoreEvent::PeerJoined { peer_id, .. } => { /* thêm vào danh sách online */ }
            CoreEvent::PeerLeft { peer_id, .. } => { /* xóa khỏi danh sách online */ }
            CoreEvent::PresenceUpdated { presence, .. } => { /* cập nhật tên, màu */ }
            CoreEvent::CursorMoved { cursor, .. } => { /* vẽ lại con trỏ chuột */ }
            CoreEvent::DeltaApplied { topic_id, .. } => { /* đọc lại sheets & render */ }
            CoreEvent::AssetReady { hash, .. } => { /* gọi get_asset_bytes(&hash) */ }
            CoreEvent::RoleChanged { new_role, .. } => { /* khóa/mở quyền vẽ trên UI */ }
            CoreEvent::SyncError { message, .. }
            | CoreEvent::AssetError { message, .. } => { eprintln!("{message}"); }
        }
    }
});
```