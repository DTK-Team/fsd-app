use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use futures_lite::StreamExt;
use iroh::{Endpoint, EndpointId, SecretKey, protocol::Router};
use iroh_blobs::{
    BlobsProtocol, Hash as HashFromBlobs, HashAndFormat, api::Tag, store::fs::FsStore,
};
use iroh_gossip::{Event, Gossip, GossipReceiver, GossipSender, TopicId};
use loro::{ExportMode, LoroDoc, LoroValue, UndoManager, VersionVector};
use rand::{RngExt, rngs::ThreadRng};
use serde_json::Value as JsonValue;
use tokio::{
    sync::{RwLock, mpsc}, task::JoinHandle,
};

use crate::utils::fsd_archive::ExtractedFsdPackage;

use iroh_blobs::ALPN as BLOBS_ALPN;
use iroh_gossip::ALPN as GOSSIP_ALPN;

use anyhow::Context;
use std::str::FromStr;

use crate::{
    core::{
        RoomInvite, RoomRole,
        protocol::{
            MSG_DELTA, MSG_SYNC_REQ, MSG_SYNC_RES, Packet, decode_packet, encode_cursor,
            encode_presence, encode_raw,
        },
        types::{ComponentInput, CoreEvent, CursorUpdate, PeerPresence},
    },
    utils::save_doc_to_disk,
};

pub struct RoomSession {
    pub doc: LoroDoc,
    pub sender: GossipSender,
    pub receiver_task: JoinHandle<()>,
    pub undo_manager: UndoManager,
    pub snapshot_path: PathBuf,
    pub save_scheduled: Arc<AtomicBool>,
}

pub struct FSDCore {
    pub endpoint: Endpoint,
    pub gossip: Gossip,
    pub router: Router,
    pub store: FsStore,
    pub blobs: BlobsProtocol,
    pub core_path: PathBuf,

    pub active_rooms: Arc<RwLock<HashMap<TopicId, RoomSession>>>,
}

impl FSDCore {
    pub async fn init(
        secret_key_bytes: Option<[u8; 32]>,
        core_path: PathBuf,
    ) -> anyhow::Result<Self> {
        let asset_path = core_path.join("assets");
        let room_path = core_path.join("rooms");

        tokio::fs::create_dir_all(&asset_path).await?;
        tokio::fs::create_dir_all(&room_path).await?;
        //create secret key
        let secret_key: SecretKey = match secret_key_bytes {
            Some(bytes) => SecretKey::from_bytes(&bytes),
            None => {
                let mut rng: ThreadRng = rand::rng();
                SecretKey::from_bytes(&rng.random())
            }
        };

        //create endpoint
        let endpoint: Endpoint = Endpoint::builder(iroh::endpoint::presets::N0)
            .secret_key(secret_key)
            .bind()
            .await?;

        //create gossip to tranfer data
        let gossip: Gossip = Gossip::builder().spawn(endpoint.clone());

        //create image storage
        let store: FsStore = FsStore::load(&asset_path).await?;

        //create blobs to transfer image
        let blobs: BlobsProtocol = BlobsProtocol::new(&store, None);

        //create router
        let router: Router = Router::builder(endpoint.clone())
            .accept(GOSSIP_ALPN, gossip.clone())
            .accept(BLOBS_ALPN, blobs.clone())
            .spawn();

        Result::Ok(FSDCore {
            endpoint,
            gossip,
            router,
            store,
            blobs,
            core_path,
            active_rooms: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn topic_id_to_hex(topic_id: &TopicId) -> String {
        topic_id.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn parse_topic_id_hex(raw: &str) -> anyhow::Result<TopicId> {
        let hex_part = raw.rsplit(':').next().unwrap_or(raw).trim();
        if hex_part.len() != 64 || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
            anyhow::bail!("invalid TopicId hex");
        }
        let mut bytes = [0u8; 32];
        for (i, slot) in bytes.iter_mut().enumerate() {
            *slot = u8::from_str_radix(&hex_part[i * 2..i * 2 + 2], 16)?;
        }
        Ok(TopicId::from_bytes(bytes))
    }

    /// Tạo phòng mới: sinh TopicId ngẫu nhiên rồi tái sử dụng thẳng open_room
    pub async fn create_room(
        &self,
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<TopicId> {
        let topic_id = TopicId::from_bytes(rand::random());
        self.open_room(topic_id, None, vec![], my_presence, event_tx)
            .await?;

        // Người tạo phòng mặc định là Owner
        let my_id = self.endpoint.id().to_string();
        {
            let rooms = self.active_rooms.read().await;
            if let Some(session) = rooms.get(&topic_id) {
                let perms = session.doc.get_map("permissions");
                perms.insert(&my_id, RoomRole::Owner.as_str())?;
                session.doc.commit();

                Self::schedule_auto_save(
                    topic_id,
                    session.doc.clone(),
                    session.snapshot_path.clone(),
                    session.save_scheduled.clone(),
                );
            }
        }

        Ok(topic_id)
    }

    /// Mở phòng cũ hoặc tham gia phòng bạn bè
    pub async fn open_room(
        &self,
        topic_id: TopicId,
        snapshot_bytes: Option<Vec<u8>>,
        bootstrap_peers: Vec<EndpointId>,
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<()> {
        if self.active_rooms.read().await.contains_key(&topic_id) {
            return Ok(());
        }

        // 1. Tạo đường dẫn core_path/room/<topic_id>.fsd và cờ auto-save
        let snapshot_path = self.core_path.join("rooms").join(format!("{topic_id}.fsd"));
        let save_scheduled = Arc::new(AtomicBool::new(false));

        // 2. Load dữ liệu từ snapshot_bytes (nếu truyền vào) hoặc đọc thẳng từ file .fsd cũ
        let doc = LoroDoc::new();
        if let Some(bytes) = snapshot_bytes {
            doc.import(&bytes)?;
        } else if snapshot_path.exists() {
            let bytes = tokio::fs::read(&snapshot_path).await?;
            doc.import(&bytes)?;
        }
        let undo_manager = UndoManager::new(&doc);

        let topic = self.gossip.subscribe(topic_id, bootstrap_peers).await?;
        let (sender, receiver) = topic.split();

        // 3. Truyền snapshot_path & save_scheduled vào task nhận gói tin
        let receiver_task = Self::spawn_receiver_task(
            topic_id,
            doc.clone(),
            sender.clone(),
            receiver,
            self.store.clone(),
            self.endpoint.clone(),
            my_presence,
            event_tx,
            snapshot_path.clone(),
            save_scheduled.clone(),
        );

        // 4. Lưu đầy đủ vào RoomSession
        let session = RoomSession {
            doc,
            sender,
            receiver_task,
            undo_manager,
            snapshot_path,
            save_scheduled,
        };
        self.active_rooms.write().await.insert(topic_id, session);

        Ok(())
    }

    /// Owner lấy mã mời chứa (topic_id + bootstrap_peers) để gửi cho bạn bè
    pub async fn create_invite_code(&self, topic_id: &TopicId) -> anyhow::Result<String> {
        let my_id = self.endpoint.id();
        let my_id_str = my_id.to_string();

        // 1. Kiểm tra phòng có đang mở & người gọi có phải Owner không
        {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let my_role = Self::get_peer_role_from_doc(&session.doc, &my_id_str);
            if my_role != RoomRole::Owner {
                anyhow::bail!("permission denied: only owner can create invite code");
            }
        }

        // 2. Đóng gói thông tin tối thiểu để peer khác có thể subscribe & bootstrap
        let invite = RoomInvite {
            topic_id: *topic_id,
            bootstrap_peers: vec![my_id],
        };

        // 3. Đóng gói gọn dạng fsd-invite:<base64url>
        let code = invite.encode_compact()?;
        Ok(code)
    }

    /// Peer khác truyền mã mời vào để tự tách topic_id + bootstrap_peers rồi gọi open_room
    pub async fn join_room_by_invite(
        &self,
        invite_code: &str,
        snapshot_bytes: Option<Vec<u8>>,
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<TopicId> {
        let invite = RoomInvite::decode(invite_code).context("invalid invite code")?;

        self.open_room(
            invite.topic_id,
            snapshot_bytes,
            invite.bootstrap_peers,
            my_presence,
            event_tx,
        )
        .await?;

        Ok(invite.topic_id)
    }

    /// Đóng phòng: gỡ khỏi active_rooms, dừng task nền và trả snapshot cuối
    pub async fn close_room(&self, topic_id: &TopicId) {
        let session = match self.active_rooms.write().await.remove(topic_id) {
            Some(s) => s,
            None => return,
        };

        // 1. Hủy task nhận gói tin từ mạng
        session.receiver_task.abort();

        // 2. Chặn lịch auto-save đang chờ (nếu có) và ép lưu ngay xuống ổ cứng
        session.save_scheduled.store(false, Ordering::SeqCst);

        if let Err(e) = save_doc_to_disk(&session.doc, &session.snapshot_path).await {
            eprintln!(
                "[CLOSE ROOM ERROR] Lưu snapshot cuối cùng ({:?}) thất bại: {}",
                topic_id, e
            );
        } else {
            println!(
                "[CLOSE ROOM] Đã lưu và đóng phòng ({:?}) -> {:?}",
                topic_id, session.snapshot_path
            );
        }
    }

    /// Tạo mới 1 sheet rỗng (nếu chưa có) và đồng bộ qua mạng
    pub async fn add_sheet(&self, topic_id: &TopicId, sheet_id: &str) -> anyhow::Result<()> {
        let (sender, delta_bytes) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let doc = &session.doc;
            let before_vv = doc.oplog_vv();

            // Dùng ensure_mergeable_* để an toàn CRDT khi 2 peer cùng tạo chung sheet_id
            let sheets_map = doc.get_map("sheets");
            let sheet_map = sheets_map.ensure_mergeable_map(sheet_id)?;
            let _components_map = sheet_map.ensure_mergeable_map("components")?;
            let _layer_order = sheet_map.ensure_mergeable_movable_list("layer_order")?;

            doc.commit();

            Self::schedule_auto_save(
                *topic_id,
                doc.clone(),
                session.snapshot_path.clone(),
                session.save_scheduled.clone(),
            );

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (session.sender.clone(), delta)
        };

        if !delta_bytes.is_empty() {
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    /// 1. Thêm 1 component vào đúng 1 sheet
    pub async fn add_component(
        &self,
        topic_id: &TopicId,
        sheet_id: &str,
        comp: ComponentInput,
    ) -> anyhow::Result<()> {
        self.add_components_batch(topic_id, sheet_id, vec![comp])
            .await
    }

    /// 2. Thêm hàng loạt component vào đúng 1 sheet trong 1 commit & 1 gói MSG_DELTA
    pub async fn add_components_batch(
        &self,
        topic_id: &TopicId,
        sheet_id: &str,
        comps: Vec<ComponentInput>,
    ) -> anyhow::Result<()> {
        if comps.is_empty() {
            return Ok(());
        }

        // Chỉ giữ lock đủ để ghi vào LoroDoc, commit và xuất delta
        let (sender, delta_bytes) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let doc = &session.doc;
            let before_vv = doc.oplog_vv();

            // Dùng ensure_mergeable_* để 2 peer cùng tạo 1 sheet vẫn tự gộp CRDT không bị đè
            let sheets_map = doc.get_map("sheets");
            let sheet_map = sheets_map.ensure_mergeable_map(sheet_id)?;
            let components_map = sheet_map.ensure_mergeable_map("components")?;
            let layer_order = sheet_map.ensure_mergeable_movable_list("layer_order")?;

            for comp in comps {
                // Ghi thuộc tính vào sheets[sheet_id]["components"][comp.id]
                let loro_val = json_to_loro(comp.props);
                components_map.insert(&comp.id, loro_val)?;

                // Đẩy id xuống cuối danh sách layer của riêng sheet đó
                let len = layer_order.len();
                layer_order.insert(len, comp.id)?;
            }

            // Chốt toàn bộ lô này thành đúng 1 bước trong OpLog & UndoManager
            doc.commit();

            Self::schedule_auto_save(
                *topic_id,
                doc.clone(),
                session.snapshot_path.clone(),
                session.save_scheduled.clone(),
            );

            // Cắt đúng phần vừa thêm mới
            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (session.sender.clone(), delta)
        };

        // Nhả lock xong mới broadcast ra mạng
        if !delta_bytes.is_empty() {
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    /// 3. Di chuyển thứ tự layer (z-index) bên trong đúng 1 sheet
    pub async fn move_layer(
        &self,
        topic_id: &TopicId,
        sheet_id: &str,
        comp_id: &str,
        new_index: usize,
    ) -> anyhow::Result<()> {
        let (sender, delta_bytes) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let doc = &session.doc;
            let before_vv = doc.oplog_vv();

            // Lấy đúng layer_order bên trong sheets[sheet_id]
            let sheets_map = doc.get_map("sheets");
            let sheet_map = sheets_map
                .get(sheet_id)
                .and_then(|v| v.into_container().ok())
                .and_then(|c| c.into_map().ok())
                .ok_or_else(|| anyhow::anyhow!("sheet not found: {sheet_id}"))?;

            let layer_order = sheet_map
                .get("layer_order")
                .and_then(|v| v.into_container().ok())
                .and_then(|c| c.into_movable_list().ok())
                .ok_or_else(|| anyhow::anyhow!("layer_order not found in sheet: {sheet_id}"))?;

            // 1. Tìm vị trí hiện tại (from_index) của comp_id trong layer_order
            let mut from_index = None;
            for i in 0..layer_order.len() {
                if let Some(val) = layer_order.get(i)
                    && let Some(id_str) = val.as_value().and_then(|v| v.as_string())
                    && id_str.as_str() == comp_id
                {
                    from_index = Some(i);
                    break;
                }
            }

            let from = match from_index {
                Some(idx) => idx,
                None => {
                    return Err(anyhow::anyhow!(
                        "component not found in layer_order of sheet '{sheet_id}': {comp_id}"
                    ));
                }
            };

            // 2. Kẹp new_index để không bị out-of-bounds
            let len = layer_order.len();
            let target = new_index.min(len.saturating_sub(1));

            // Nếu vị trí không đổi thì thoát luôn, khỏi commit thừa
            if from == target {
                return Ok(());
            }

            // 3. Di chuyển trực tiếp bằng mov(from, to) của LoroMovableList
            layer_order.mov(from, target)?;

            // 4. Chốt gói và xuất delta
            doc.commit();

            Self::schedule_auto_save(
                *topic_id,
                doc.clone(),
                session.snapshot_path.clone(),
                session.save_scheduled.clone(),
            );

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (session.sender.clone(), delta)
        };

        // 5. Nhả lock rồi mới broadcast ra mạng
        if !delta_bytes.is_empty() {
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    pub async fn update_cursor(&self, topic_id: &TopicId, x: f64, y: f64) -> anyhow::Result<()> {
        let sender = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            session.sender.clone()
        };

        let pkt = encode_cursor(&CursorUpdate {
            peer_id: self.endpoint.id().to_string(),
            x,
            y,
        })?;

        sender.broadcast(pkt).await?;
        Ok(())
    }

    /// Đọc quyền của 1 peer bất kỳ (chưa có trong map -> mặc định ReadOnly)
    pub fn get_peer_role_from_doc(doc: &LoroDoc, peer_id: &str) -> RoomRole {
        let perms = doc.get_map("permissions");
        match perms.get(peer_id) {
            Some(val) => val
                .as_value()
                .and_then(|v| v.as_string())
                .map(|s| RoomRole::from_str(s.as_str()))
                .unwrap_or(RoomRole::ReadOnly),
            None => RoomRole::ReadOnly,
        }
    }

    /// Đọc quyền của chính thiết bị hiện tại theo EndpointId thật
    pub async fn get_my_role(&self, topic_id: &TopicId) -> RoomRole {
        let my_id = self.endpoint.id().to_string();
        let rooms = self.active_rooms.read().await;
        match rooms.get(topic_id) {
            Some(session) => Self::get_peer_role_from_doc(&session.doc, &my_id),
            None => RoomRole::ReadOnly,
        }
    }

    /// Hàm riêng để chỉnh quyền (chỉ Owner mới có quyền gọi)
    pub async fn set_peer_role(
        &self,
        topic_id: &TopicId,
        target_peer_id: &str,
        new_role: RoomRole,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();

        let (sender, delta_bytes) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let doc = &session.doc;

            // 1. Kiểm tra chính mình có phải Owner không
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if my_role != RoomRole::Owner {
                anyhow::bail!("permission denied: only owner can change roles");
            }

            // 2. Ghi quyền mới vào LoroMap("permissions") và xuất delta
            let before_vv = doc.oplog_vv();
            let perms = doc.get_map("permissions");
            perms.insert(target_peer_id, new_role.as_str())?;
            doc.commit();

            Self::schedule_auto_save(
                *topic_id,
                doc.clone(),
                session.snapshot_path.clone(),
                session.save_scheduled.clone(),
            );

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (session.sender.clone(), delta)
        };

        // 3. Nhả lock rồi broadcast cập nhật quyền cho cả phòng
        if !delta_bytes.is_empty() {
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    /// Ghi và phát toàn bộ payload BoardDocument vào phòng P2P qua LoroMap("document")["payload"]
    pub async fn sync_document_payload(
        &self,
        topic_id: &TopicId,
        payload_json: JsonValue,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();

        let (sender, delta_bytes) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;

            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot sync document");
            }

            let before_vv = doc.oplog_vv();
            let root = doc.get_map("document");
            root.insert("payload", json_to_loro(payload_json))?;
            doc.commit();

            Self::schedule_auto_save(
                *topic_id,
                doc.clone(),
                session.snapshot_path.clone(),
                session.save_scheduled.clone(),
            );

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (session.sender.clone(), delta)
        };

        if !delta_bytes.is_empty() {
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    /// Đọc payload BoardDocument hiện tại từ LoroMap("document")["payload"]
    pub async fn get_document_payload(&self, topic_id: &TopicId) -> Option<JsonValue> {
        let rooms = self.active_rooms.read().await;
        let session = rooms.get(topic_id)?;
        let deep = session.doc.get_map("document").get_deep_value();
        let val = serde_json::to_value(deep).ok()?;
        val.get("payload").cloned()
    }

    /// 1. Thêm ảnh bằng bytes vào FsStore & gắn tag giữ lại trên đĩa.
    ///
    /// Trả về chuỗi hex Hash (64 ký tự BLAKE3) để lưu vào LoroDoc.
    pub async fn add_asset_bytes(&self, bytes: Vec<u8>) -> anyhow::Result<String> {
        let tag_info = self
            .store
            .blobs()
            .add_bytes(bytes)
            .await
            .context("iroh-blobs add_bytes failed")?;

        let hash_str = tag_info.hash.to_string();
        // Gắn tag theo hash để FsStore không tự dọn mất khi chạy GC
        let tag = Tag::from(format!("asset:{hash_str}"));
        self.store
            .tags()
            .set(tag, tag_info.hash_and_format())
            .await?;

        Ok(hash_str)
    }

    /// 2. Thêm ảnh bằng đường dẫn file trên đĩa vào FsStore
    pub async fn add_asset_file(&self, path: impl AsRef<Path>) -> anyhow::Result<String> {
        let path_ref = path.as_ref();
        let tag_info = self
            .store
            .blobs()
            .add_path(path_ref)
            .await
            .with_context(|| format!("iroh-blobs add_path failed: {:?}", path_ref))?;

        let hash_str = tag_info.hash.to_string();
        let tag = Tag::from(format!("asset:{hash_str}"));
        self.store
            .tags()
            .set(tag, tag_info.hash_and_format())
            .await?;

        Ok(hash_str)
    }

    /// Đọc lại bytes ảnh từ FsStore để đẩy lên UI/canvas vẽ
    pub async fn get_asset_bytes(&self, hash_hex: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let hash = HashFromBlobs::from_str(hash_hex).context("invalid asset hash")?;
        if !self.store.blobs().has(hash).await? {
            return Ok(None);
        }
        let bytes = self.store.blobs().get_bytes(hash).await?;
        Ok(Some(bytes.to_vec()))
    }

    /// 3. Xóa ảnh khỏi FsStore (gỡ tag để cho phép giải phóng dung lượng đĩa)
    pub async fn remove_asset(&self, hash_hex: &str) -> anyhow::Result<()> {
        let tag = Tag::from(format!("asset:{hash_hex}"));
        self.store.tags().delete(tag).await?;
        Ok(())
    }

    /// 4. Kiểm tra ảnh: có sẵn thì trả true, chưa có thì tự kéo từ danh sách peer trong phòng
    pub async fn ensure_asset(
        &self,
        topic_id: &TopicId,
        hash_hex: &str,
        peers: Vec<EndpointId>,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<bool> {
        let hash = HashFromBlobs::from_str(hash_hex).context("invalid asset hash")?;

        if self.store.blobs().has(hash).await? {
            return Ok(true);
        }

        let store = self.store.clone();
        let endpoint = self.endpoint.clone();
        let topic_id = *topic_id;
        let hash_owned = hash_hex.to_string();

        tokio::spawn(async move {
            let downloader = store.downloader(&endpoint);
            let req = HashAndFormat::raw(hash);

            match downloader.download(req, peers).await {
                Ok(_) => {
                    let tag = Tag::from(format!("asset:{hash_owned}"));
                    let _ = store.tags().set(tag, req).await;
                    let _ = event_tx.send(CoreEvent::AssetReady {
                        topic_id,
                        hash: hash_owned,
                    });
                }
                Err(e) => {
                    let _ = event_tx.send(CoreEvent::AssetError {
                        topic_id,
                        hash: hash_owned,
                        message: format!("download blob failed: {e}"),
                    });
                }
            }
        });

        Ok(false)
    }

    fn collect_changed_asset_hashes(
        doc: &LoroDoc,
        before_frontiers: &loro::Frontiers,
        after_frontiers: &loro::Frontiers,
    ) -> Vec<String> {
        let mut hashes = HashSet::new();

        let Ok(diff_batch) = doc.diff(before_frontiers, after_frontiers) else {
            return vec![];
        };

        // Thêm .iter() ở đây vì DiffBatch không implement trực tiếp IntoIterator
        for (container_id, diff) in diff_batch.iter() {
            if container_id.name().as_str() == "components"
                && let loro::event::Diff::Map(map_diff) = diff
            {
                for val_opt in map_diff.updated.values() {
                    if let Some(loro::ValueOrContainer::Value(LoroValue::Map(props))) = val_opt
                        && let Some(LoroValue::String(h)) = props.get("asset_hash")
                    {
                        let s = h.as_str();
                        if !s.is_empty() {
                            hashes.insert(s.to_string());
                        }
                    }
                }
            }
        }

        hashes.into_iter().collect()
    }

    fn auto_fetch_hashes(
        topic_id: TopicId,
        hashes: Vec<String>,
        from: EndpointId,
        store: &FsStore,
        endpoint: &Endpoint,
        event_tx: &mpsc::UnboundedSender<CoreEvent>,
    ) {
        for hash_hex in hashes {
            let hash = match HashFromBlobs::from_str(&hash_hex) {
                Ok(h) => h,
                Err(_) => continue,
            };

            let store = store.clone();
            let endpoint = endpoint.clone();
            let event_tx = event_tx.clone();

            tokio::spawn(async move {
                // Đã có sẵn trong máy rồi thì bỏ qua
                if let Ok(true) = store.blobs().has(hash).await {
                    return;
                }

                // Chưa có -> tự kéo thẳng từ người vừa gửi delta/sync
                let downloader = store.downloader(&endpoint);
                let req = HashAndFormat::raw(hash);

                match downloader.download(req, vec![from]).await {
                    Ok(_) => {
                        let tag = Tag::from(format!("asset:{hash_hex}"));
                        let _ = store.tags().set(tag, req).await;
                        let _ = event_tx.send(CoreEvent::AssetReady {
                            topic_id,
                            hash: hash_hex,
                        });
                    }
                    Err(e) => {
                        let _ = event_tx.send(CoreEvent::AssetError {
                            topic_id,
                            hash: hash_hex,
                            message: format!("auto download blob failed: {e}"),
                        });
                    }
                }
            });
        }
    }

    /// Helper nội bộ: chạy vòng lặp nhận tin từ iroh-gossip và bắn CoreEvent lên tầng ngoài
    #[allow(clippy::too_many_arguments)]
    fn spawn_receiver_task(
        topic_id: TopicId,
        doc: LoroDoc,
        sender: GossipSender,
        mut receiver: GossipReceiver,
        store: FsStore, // <-- thêm dòng này
        endpoint: Endpoint,
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
        snapshot_path: PathBuf,          // <-- thêm dòng này
        save_scheduled: Arc<AtomicBool>, // <-- thêm dòng này
    ) -> JoinHandle<()> {
        tokio::spawn(async move {
            let my_id = endpoint.id().to_string();
            while let Some(event) = receiver.next().await {
                match event {
                    Ok(Event::NeighborUp(peer_id)) => {
                        let _ = event_tx.send(CoreEvent::PeerJoined { topic_id, peer_id });

                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

                        if let Ok(pkt) = encode_presence(&my_presence) {
                            let _ = sender.broadcast_neighbors(pkt).await;
                        }

                        let vv_bytes = doc.oplog_vv().encode();
                        let _ = sender
                            .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                            .await;
                    }

                    Ok(Event::NeighborDown(peer_id)) => {
                        let _ = event_tx.send(CoreEvent::PeerLeft { topic_id, peer_id });
                    }

                    Ok(Event::Received(msg)) => {
                        println!(
                            "[DEBUG] NHẬN RAW gói {} bytes (tag={:?}) từ {:?}",
                            msg.content.len(),
                            msg.content.first(),
                            msg.delivered_from
                        );
                        let packet = match decode_packet(&msg.content) {
                            Ok(p) => p,
                            Err(e) => {
                                let _ = event_tx.send(CoreEvent::SyncError {
                                    topic_id,
                                    message: format!("invalid packet: {e}"),
                                });
                                continue;
                            }
                        };

                        match packet {
                            // 1. Nhánh đồng bộ ban đầu: LUÔN cho import để lấy cả bảng permissions + dữ liệu phòng
                            Packet::SyncRes(bytes) => {
                                let old_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                let before = doc.oplog_frontiers();

                                if let Err(e) = doc.import(&bytes) {
                                    let _ = event_tx.send(CoreEvent::SyncError {
                                        topic_id,
                                        message: format!("loro sync import failed: {e}"),
                                    });
                                } else {
                                    let after = doc.oplog_frontiers();

                                    // Chỉ xử lý kéo ảnh, auto-save, check role và báo UI khi doc thực sự có thay đổi mới
                                    if after != before {
                                        let changed_hashes = Self::collect_changed_asset_hashes(
                                            &doc, &before, &after,
                                        );
                                        if !changed_hashes.is_empty() {
                                            Self::auto_fetch_hashes(
                                                topic_id,
                                                changed_hashes,
                                                msg.delivered_from,
                                                &store,
                                                &endpoint,
                                                &event_tx,
                                            );
                                        }

                                        Self::schedule_auto_save(
                                            topic_id,
                                            doc.clone(),
                                            snapshot_path.clone(),
                                            save_scheduled.clone(),
                                        );

                                        let new_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                        if new_role != old_role {
                                            let _ = event_tx.send(CoreEvent::RoleChanged {
                                                topic_id,
                                                peer_id: my_id.clone(),
                                                new_role,
                                            });
                                        }
                                        let _ = event_tx.send(CoreEvent::DeltaApplied {
                                            topic_id,
                                            from: msg.delivered_from,
                                        });
                                    }
                                }
                            }

                            // 2. Nhánh cập nhật trực tiếp: kiểm tra quyền của người gửi TRƯỚC khi import
                            Packet::Delta(bytes) => {
                                let sender_id = msg.delivered_from.to_string();
                                let role = Self::get_peer_role_from_doc(&doc, &sender_id);
                                if !role.can_edit() {
                                    // Người gửi chỉ là ReadOnly -> bỏ qua gói vẽ này
                                    continue;
                                }

                                let old_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                let before = doc.oplog_frontiers();

                                if let Err(e) = doc.import(&bytes) {
                                    let _ = event_tx.send(CoreEvent::SyncError {
                                        topic_id,
                                        message: format!("loro import failed: {e}"),
                                    });
                                } else {
                                    let after = doc.oplog_frontiers();

                                    // Gói delta trùng/cũ không làm đổi frontiers -> bỏ qua, khỏi ghi đĩa thừa
                                    if after != before {
                                        let changed_hashes = Self::collect_changed_asset_hashes(
                                            &doc, &before, &after,
                                        );
                                        if !changed_hashes.is_empty() {
                                            Self::auto_fetch_hashes(
                                                topic_id,
                                                changed_hashes,
                                                msg.delivered_from,
                                                &store,
                                                &endpoint,
                                                &event_tx,
                                            );
                                        }

                                        Self::schedule_auto_save(
                                            topic_id,
                                            doc.clone(),
                                            snapshot_path.clone(),
                                            save_scheduled.clone(),
                                        );

                                        let new_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                        if new_role != old_role {
                                            let _ = event_tx.send(CoreEvent::RoleChanged {
                                                topic_id,
                                                peer_id: my_id.clone(),
                                                new_role,
                                            });
                                        }
                                        let _ = event_tx.send(CoreEvent::DeltaApplied {
                                            topic_id,
                                            from: msg.delivered_from,
                                        });
                                    }
                                }
                            }

                            Packet::SyncReq(vv_bytes) => {
                                let diff = match VersionVector::decode(&vv_bytes) {
                                    Ok(remote_vv) if !remote_vv.is_empty() => {
                                        doc.export(ExportMode::updates(&remote_vv))
                                    }
                                    _ => doc.export(ExportMode::snapshot()),
                                };

                                if let Ok(bytes) = diff
                                    && !bytes.is_empty()
                                {
                                    let _ = sender
                                        .broadcast_neighbors(encode_raw(MSG_SYNC_RES, &bytes))
                                        .await;
                                }
                            }

                            Packet::Presence(presence) => {
                                let _ = event_tx
                                    .send(CoreEvent::PresenceUpdated { topic_id, presence });
                            }

                            Packet::Cursor(cursor) => {
                                let _ = event_tx.send(CoreEvent::CursorMoved { topic_id, cursor });
                            }
                        }
                    }

                    Err(e) => {
                        let _ = event_tx.send(CoreEvent::SyncError {
                            topic_id,
                            message: format!("gossip error: {e}"),
                        });
                    }
                    _ => {}
                }
            }
        })
    }

    /// Lên lịch tự động lưu sau 3 giây.
    /// Nếu đã có đồng hồ đang đếm thì bỏ qua, không spawn thêm task mới.
    fn schedule_auto_save(
        topic_id: TopicId,
        doc: LoroDoc,
        snapshot_path: PathBuf,
        save_scheduled: Arc<AtomicBool>,
    ) {
        // Chỉ khi đang false -> chuyển thành true thành công mới được spawn
        if save_scheduled
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;

            // Hạ cờ về false TRƯỚC khi ghi để các thay đổi phát sinh đúng lúc đang ghi vẫn được lưu ở lượt sau
            save_scheduled.store(false, Ordering::SeqCst);

            match save_doc_to_disk(&doc, &snapshot_path).await {
                Ok(_) => {
                    println!(
                        "[AUTO-SAVE] Đã lưu toàn bộ doc ({:?}) -> {:?}",
                        topic_id, snapshot_path
                    );
                }
                Err(e) => {
                    eprintln!("[AUTO-SAVE ERROR] Lưu doc ({:?}) thất bại: {}", topic_id, e);
                }
            }
        });
    }

    // Commit asset từ staging sang kho lưu trữ local-first theo cơ chế atomic; rollback nếu lỗi
    pub fn commit_staged_assets_atomic(
        package: &ExtractedFsdPackage,
        board_assets_dir: &Path,
    ) -> anyhow::Result<()>{
        let backup_dir = board_assets_dir.with_extension("bak");
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }

        // Sao lưu thư mục asset cũ (nếu có) để khôi phục nếu ghi bản mới thất bại
        let had_existing = board_assets_dir.exists();
        if had_existing {
            std::fs::rename(board_assets_dir, &backup_dir)?;
        }

        let swap_result = (|| -> anyhow::Result<()> {
            std::fs::create_dir_all(board_assets_dir)?;
            for (entry_key, staged_file) in &package.staged_assets {
                let rel = entry_key.strip_prefix("assets/").unwrap_or(entry_key);
                let dst = board_assets_dir.join(rel);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(staged_file, &dst)?;
            }
        Ok(())
        })();

        if let Err(err) = swap_result {
            let _ = std::fs::remove_dir_all(board_assets_dir);
            if had_existing {
                let _ = std::fs::rename(&backup_dir, board_assets_dir);
            }
            let _ = std::fs::remove_dir_all(&package.staging_dir);
            return Err(err);
        }

        if backup_dir.exists() {
            let _ = std::fs::remove_dir_all(&backup_dir);
        }
        let _ = std::fs::remove_dir_all(&package.staging_dir);
        Ok(())
    }
}

/// Chuyển đổi đệ quy serde_json::Value -> loro::LoroValue
fn json_to_loro(val: JsonValue) -> LoroValue {
    match val {
        JsonValue::Null => LoroValue::Null,
        JsonValue::Bool(b) => LoroValue::Bool(b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                LoroValue::I64(i)
            } else {
                LoroValue::Double(n.as_f64().unwrap_or(0.0))
            }
        }
        JsonValue::String(s) => LoroValue::String(s.into()),
        JsonValue::Array(arr) => {
            let list: Vec<LoroValue> = arr.into_iter().map(json_to_loro).collect();
            LoroValue::List(list.into())
        }
        JsonValue::Object(map) => {
            let mut m = std::collections::HashMap::new();
            for (k, v) in map {
                m.insert(k, json_to_loro(v));
            }
            LoroValue::Map(m.into())
        }
    }
}
