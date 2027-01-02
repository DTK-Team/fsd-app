use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use futures_lite::StreamExt;
use iroh::{Endpoint, EndpointId, SecretKey, protocol::Router};
use iroh_blobs::{
    BlobsProtocol, Hash as HashFromBlobs, HashAndFormat, api::Tag, store::fs::FsStore,
};
use iroh_gossip::{DeliveryScope, Event, Gossip, GossipReceiver, GossipSender, TopicId};
use loro::{ExportMode, LoroDoc, LoroValue, UndoManager, VersionVector};
use rand::{RngExt, rngs::ThreadRng};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use tokio::{
    sync::{RwLock, mpsc},
    task::JoinHandle,
};

use crate::utils::fsd_archive::ExtractedFsdPackage;
use crate::utils::{log_error, log_info, log_warn};

use iroh_blobs::ALPN as BLOBS_ALPN;
use iroh_gossip::ALPN as GOSSIP_ALPN;

use anyhow::Context;
use std::str::FromStr;

use crate::{
    core::{
        ConflictResolutionEntry, NodeConflict, RoomInvite, RoomRole,
        merge_conflict::{
            ConflictAnalysis, ConflictResolutionStamp, analyze_incoming_conflicts,
            apply_conflict_resolutions, make_conflict_id, parse_resolution_stamp,
            read_resolution_stamps, write_conflict_resolution_stamps,
        },
        protocol::{
            MSG_DELTA, MSG_SYNC_REQ, MSG_SYNC_RES, Packet, decode_packet, encode_raw,
            encode_signed_cursor, encode_signed_presence, encode_signed_room_closed,
        },
        types::{ComponentInput, CoreEvent, CursorUpdate, PeerPresence},
    },
    utils::{
        LoadSource, append_wal_frame_sync, load_loro_doc_with_recovery, remove_doc_sidecars,
        save_doc_to_disk, should_compact_wal, sync_dir, wal_path_for, write_bytes_atomic_durable,
    },
};

pub struct RoomSession {
    pub doc: LoroDoc,
    pub sender: GossipSender,
    pub receiver_task: JoinHandle<()>,
    pub snapshot_path: PathBuf,
    pub save_scheduled: Arc<AtomicBool>,
    pub wal_frames: Arc<AtomicUsize>,
    pub pending_conflicts: Arc<RwLock<Vec<NodeConflict>>>,
    pub my_presence: Arc<RwLock<PeerPresence>>,
    pub undo_manager: UndoManager,
    pub pending_asset_gc: HashSet<String>,
}

pub struct FSDCore {
    pub endpoint: Endpoint,
    secret_key: SecretKey,
    pub gossip: Gossip,
    pub router: Router,
    pub store: FsStore,
    pub blobs: BlobsProtocol,
    pub core_path: PathBuf,

    pub active_rooms: Arc<RwLock<HashMap<TopicId, RoomSession>>>,
    cursor_seq: AtomicU64,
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
            .secret_key(secret_key.clone())
            .bind()
            .await?;

        // Tăng giới hạn gói gossip từ mặc định 4 KiB lên 1 MiB để MSG_SYNC_RES/MSG_DELTA không bị rớt khi doc > 4 KiB
        const GOSSIP_MAX_MESSAGE_SIZE: usize = 1024 * 1024;
        let gossip: Gossip = Gossip::builder()
            .max_message_size(GOSSIP_MAX_MESSAGE_SIZE)
            .spawn(endpoint.clone());

        //create image storage
        let store: FsStore = FsStore::load(&asset_path).await?;

        //create blobs to transfer image
        let blobs: BlobsProtocol = BlobsProtocol::new(&store, None);

        //create router
        let router: Router = Router::builder(endpoint.clone())
            .accept(GOSSIP_ALPN, gossip.clone())
            .accept(BLOBS_ALPN, blobs.clone())
            .spawn();

        let initial_cursor_seq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Result::Ok(FSDCore {
            endpoint,
            secret_key,
            gossip,
            router,
            store,
            blobs,
            core_path,
            active_rooms: Arc::new(RwLock::new(HashMap::new())),
            cursor_seq: AtomicU64::new(initial_cursor_seq.wrapping_shl(16)),
        })
    }

    pub fn topic_id_to_hex(topic_id: &TopicId) -> String {
        topic_id
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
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

    /// Đọc SecretKey 32 byte cố định để giữ nguyên EndpointId/quyền qua các lần tắt/mở app; chỉ tạo mới khi chưa tồn tại.
    pub fn load_or_create_secret_key(core_path: &Path) -> anyhow::Result<[u8; 32]> {
        let key_path = core_path.join("secret.key");
        if key_path.exists() {
            let bytes = std::fs::read(&key_path)
                .with_context(|| format!("failed to read secret key at {}", key_path.display()))?;
            let key: [u8; 32] = bytes.as_slice().try_into().map_err(|_| {
                anyhow::anyhow!(
                    "invalid secret key length at {}: expected 32 bytes, got {}",
                    key_path.display(),
                    bytes.len()
                )
            })?;
            return Ok(key);
        }

        std::fs::create_dir_all(core_path)
            .with_context(|| format!("failed to create core dir at {}", core_path.display()))?;
        let mut rng: ThreadRng = rand::rng();
        let key: [u8; 32] = rng.random();

        let tmp_path = core_path.join("secret.key.tmp");
        std::fs::write(&tmp_path, key)
            .with_context(|| format!("failed to write temp key at {}", tmp_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp_path, &key_path)
            .with_context(|| format!("failed to persist secret key at {}", key_path.display()))?;
        Ok(key)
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

        // Người tạo phòng mặc định là Owner và ghi ngay xuống đĩa để không mất quyền khi tắt app đột ngột
        let my_id = self.endpoint.id().to_string();
        let flush_target = {
            let rooms = self.active_rooms.read().await;
            if let Some(session) = rooms.get(&topic_id) {
                let perms = session.doc.get_map("permissions");
                perms.insert(&my_id, RoomRole::Owner.as_str())?;
                session.doc.commit();
                session.save_scheduled.store(false, Ordering::SeqCst);
                Some((session.doc.clone(), session.snapshot_path.clone()))
            } else {
                None
            }
        };
        if let Some((doc, snapshot_path)) = flush_target
            && let Err(err) = save_doc_to_disk(&doc, &snapshot_path).await
        {
            log_error(&format!(
                "[CREATE ROOM] Lưu snapshot Owner ban đầu thất bại: {err}"
            ));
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
        let trusted_bootstrap_peers: HashSet<EndpointId> =
            bootstrap_peers.iter().copied().collect();
        self.open_room_with_trusted(
            topic_id,
            snapshot_bytes,
            bootstrap_peers,
            trusted_bootstrap_peers,
            my_presence,
            event_tx,
        )
        .await
    }

    async fn open_room_with_trusted(
        &self,
        topic_id: TopicId,
        snapshot_bytes: Option<Vec<u8>>,
        bootstrap_peers: Vec<EndpointId>,
        trusted_bootstrap_peers: HashSet<EndpointId>,
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<()> {
        if self.active_rooms.read().await.contains_key(&topic_id) {
            return Ok(());
        }

        let my_endpoint_id = self.endpoint.id();
        let bootstrap_peers: Vec<EndpointId> = bootstrap_peers
            .into_iter()
            .filter(|peer| *peer != my_endpoint_id)
            .collect();
        let trusted_bootstrap_peers: HashSet<EndpointId> = trusted_bootstrap_peers
            .into_iter()
            .filter(|peer| *peer != my_endpoint_id)
            .collect();

        // 1. Tạo đường dẫn core_path/rooms/<topic_id>.fsd và cờ auto-save/WAL
        let snapshot_path = self.core_path.join("rooms").join(format!("{topic_id}.fsd"));
        let save_scheduled = Arc::new(AtomicBool::new(false));
        let wal_frames = Arc::new(AtomicUsize::new(0));
        let pending_conflicts = Arc::new(RwLock::new(Vec::new()));

        // 2. Load dữ liệu từ snapshot_bytes (nếu truyền vào) hoặc chạy chuỗi khôi phục (primary -> .bak + WAL)
        let doc = if let Some(bytes) = snapshot_bytes {
            let doc = LoroDoc::new();
            doc.import(&bytes)?;
            Self::persist_pending_conflicts_sync(&snapshot_path, &[]);
            doc
        } else {
            let path_for_load = snapshot_path.clone();
            let recovered =
                tokio::task::spawn_blocking(move || load_loro_doc_with_recovery(&path_for_load))
                    .await
                    .map_err(|err| anyhow::anyhow!("recovery join error: {err}"))??;

            if recovered.needs_compaction
                && let Err(err) = save_doc_to_disk(&recovered.doc, &snapshot_path).await
            {
                log_error(&format!(
                    "[RECOVERY] Compact sau khôi phục ({topic_id:?}) thất bại: {err}"
                ));
            }

            if recovered.source == LoadSource::Backup
                || recovered.wal_frames_replayed > 0
                || recovered.wal_truncated
                || !recovered.quarantined_paths.is_empty()
            {
                let source_label = match recovered.source {
                    LoadSource::Primary => "primary",
                    LoadSource::Backup => "backup",
                    LoadSource::Empty => "empty",
                }
                .to_string();
                let quarantined_files = recovered
                    .quarantined_paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                let _ = event_tx.send(CoreEvent::RoomRecovered {
                    topic_id,
                    source: source_label,
                    wal_frames_replayed: recovered.wal_frames_replayed,
                    wal_truncated: recovered.wal_truncated,
                    quarantined_files,
                });
            }

            let persisted_conflicts = Self::load_pending_conflicts_from_disk(&snapshot_path);
            if !persisted_conflicts.is_empty() {
                if Self::get_peer_role_from_doc(&recovered.doc, &my_endpoint_id.to_string())
                    .can_edit()
                {
                    *pending_conflicts.write().await = persisted_conflicts.clone();
                    let _ = event_tx.send(CoreEvent::ConflictsDetected {
                        topic_id,
                        conflicts: persisted_conflicts,
                    });
                } else {
                    Self::persist_pending_conflicts_sync(&snapshot_path, &[]);
                }
            }

            recovered.doc
        };

        let undo_manager = UndoManager::new(&doc);

        let topic = self
            .gossip
            .subscribe(topic_id, bootstrap_peers.clone())
            .await?;
        let (sender, receiver) = topic.split();

        let mut my_presence = my_presence;
        my_presence.peer_id = my_endpoint_id.to_string();
        let my_presence = Arc::new(RwLock::new(my_presence));

        // 3. Truyền snapshot_path, save_scheduled, wal_frames & pending_conflicts vào task nhận gói tin
        let receiver_task = Self::spawn_receiver_task(
            topic_id,
            doc.clone(),
            sender.clone(),
            receiver,
            self.store.clone(),
            self.endpoint.clone(),
            self.secret_key.clone(),
            my_presence.clone(),
            event_tx,
            snapshot_path.clone(),
            save_scheduled.clone(),
            wal_frames.clone(),
            pending_conflicts.clone(),
            trusted_bootstrap_peers,
            bootstrap_peers,
        );

        // 4. Lưu đầy đủ vào RoomSession
        let session = RoomSession {
            doc,
            sender,
            receiver_task,
            snapshot_path,
            save_scheduled,
            wal_frames,
            pending_conflicts,
            my_presence,
            undo_manager,
            pending_asset_gc: HashSet::new(),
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

    /// Mở lại phòng đã lưu sau khi khởi động lại app, ghép bootstrap từ mã mời và các peer đã biết
    pub async fn reopen_room(
        &self,
        topic_id: TopicId,
        invite_code: Option<&str>,
        known_peer_ids: &[String],
        my_presence: PeerPresence,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<()> {
        let mut bootstrap = Vec::new();
        let mut trusted_bootstrap = HashSet::new();
        let mut seen = HashSet::new();
        let my_id = self.endpoint.id();
        if let Some(code) = invite_code
            && let Ok(invite) = RoomInvite::decode(code)
        {
            for peer in invite.bootstrap_peers {
                if peer != my_id && seen.insert(peer) {
                    bootstrap.push(peer);
                    trusted_bootstrap.insert(peer);
                }
            }
        }
        for raw_id in known_peer_ids {
            if let Ok(peer) = EndpointId::from_str(raw_id.trim())
                && peer != my_id
                && seen.insert(peer)
            {
                bootstrap.push(peer);
            }
        }
        self.open_room_with_trusted(
            topic_id,
            None,
            bootstrap,
            trusted_bootstrap,
            my_presence,
            event_tx,
        )
        .await
    }

    /// Cập nhật trạng thái đang mở file trong Editor và phát ngay gói Presence cho phòng
    pub async fn set_presence_in_editor(
        &self,
        topic_id: &TopicId,
        in_editor: bool,
        display_name: Option<&str>,
    ) -> anyhow::Result<()> {
        let (sender, presence, sync_vv) = {
            let rooms = self.active_rooms.read().await;
            let Some(session) = rooms.get(topic_id) else {
                return Ok(());
            };
            let my_id = self.endpoint.id().to_string();
            if Self::get_peer_role_from_doc(&session.doc, &my_id).is_kicked() {
                return Ok(());
            }
            let mut guard = session.my_presence.write().await;
            guard.peer_id = my_id;
            guard.in_editor = in_editor;
            if let Some(name) = display_name {
                let clean = name.trim();
                if !clean.is_empty() && clean != "You" {
                    guard.display_name = clean.to_string();
                }
            }
            let vv = if in_editor {
                Some(session.doc.oplog_vv().encode())
            } else {
                None
            };
            (session.sender.clone(), guard.clone(), vv)
        };
        if let Ok(pkt) = encode_signed_presence(topic_id, &self.secret_key, &presence) {
            sender.broadcast(pkt).await?;
        }
        if let Some(vv_bytes) = sync_vv {
            let _ = sender
                .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                .await;
        }
        Ok(())
    }

    /// Dừng sạch các phòng, router và giải phóng khóa FsStore trước khi thoát app
    pub async fn shutdown(&self) {
        let sessions: Vec<(TopicId, RoomSession)> = {
            let mut rooms = self.active_rooms.write().await;
            rooms.drain().collect()
        };
        for (topic_id, session) in sessions {
            session.receiver_task.abort();
            session.save_scheduled.store(false, Ordering::SeqCst);
            session.wal_frames.store(0, Ordering::SeqCst);
            if let Err(err) = save_doc_to_disk(&session.doc, &session.snapshot_path).await {
                log_error(&format!(
                    "[SHUTDOWN] Lưu snapshot ({topic_id:?}) thất bại: {err}"
                ));
            }
        }
        let _ = self.router.shutdown().await;
        let _ = self.store.shutdown().await;
    }

    /// Đóng phòng: gỡ khỏi active_rooms, dừng task nền và trả snapshot cuối
    pub async fn close_room(&self, topic_id: &TopicId) {
        let session = match self.active_rooms.write().await.remove(topic_id) {
            Some(s) => s,
            None => return,
        };

        // 1. Hủy task nhận gói tin từ mạng
        session.receiver_task.abort();

        // 2. Chặn lịch auto-save đang chờ (nếu có) và ép lưu ngay xuống ổ cứng (kèm xóa WAL)
        session.save_scheduled.store(false, Ordering::SeqCst);
        session.wal_frames.store(0, Ordering::SeqCst);

        if let Err(e) = save_doc_to_disk(&session.doc, &session.snapshot_path).await {
            log_error(&format!(
                "[CLOSE ROOM] Lưu snapshot cuối cùng ({topic_id:?}) thất bại: {e}"
            ));
        } else {
            log_info(&format!(
                "[CLOSE ROOM] Đã lưu và đóng phòng ({topic_id:?}) -> {:?}",
                session.snapshot_path
            ));
        }
    }

    /// Chủ phòng phát tín hiệu đóng phòng (ký Ed25519) để các khách trong phòng ngắt đồng bộ ngay.
    pub async fn broadcast_room_closed(
        &self,
        topic_id: &TopicId,
        reason: Option<String>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let sender = {
            let rooms = self.active_rooms.read().await;
            let Some(session) = rooms.get(topic_id) else {
                return Ok(());
            };
            if Self::get_peer_role_from_doc(&session.doc, &my_id) != RoomRole::Owner {
                anyhow::bail!("Chỉ chủ phòng mới có quyền phát tín hiệu đóng phòng");
            }
            session.sender.clone()
        };
        let pkt = encode_signed_room_closed(
            topic_id,
            &self.secret_key,
            &my_id,
            reason.as_deref(),
        )?;
        sender.broadcast(pkt).await?;
        // Đợi ngắn để iroh-gossip kịp đẩy gói tin ra QUIC trước khi delete_room hủy topic.
        tokio::time::sleep(Duration::from_millis(80)).await;
        Ok(())
    }

    /// Đóng phòng và xóa luôn snapshot `<topic_id>.fsd` cùng sidecar `.bak`/`.wal`/`.tmp`
    pub async fn delete_room(&self, topic_id: &TopicId) {
        let snapshot_path = match self.active_rooms.write().await.remove(topic_id) {
            Some(session) => {
                session.receiver_task.abort();
                session.save_scheduled.store(false, Ordering::SeqCst);
                session.wal_frames.store(0, Ordering::SeqCst);
                session.snapshot_path
            }
            None => self.core_path.join("rooms").join(format!("{topic_id}.fsd")),
        };

        remove_doc_sidecars(&snapshot_path);
    }

    /// Xóa các file snapshot `<topic_id>.fsd` (và sidecar `.bak`/`.wal`/`.corrupt-*`/`.tmp`) mồ côi
    pub async fn prune_orphan_room_snapshots(&self, keep_topic_hexes: &HashSet<String>) -> usize {
        let mut keep: HashSet<String> = keep_topic_hexes
            .iter()
            .map(|hex| hex.trim().to_ascii_lowercase())
            .collect();
        {
            let active = self.active_rooms.read().await;
            for topic_id in active.keys() {
                keep.insert(Self::topic_id_to_hex(topic_id));
            }
        }

        let rooms_dir = self.core_path.join("rooms");
        let Ok(entries) = std::fs::read_dir(&rooms_dir) else {
            return 0;
        };

        let mut removed = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(raw_hex) = file_name
                .strip_suffix(".fsd")
                .or_else(|| file_name.strip_suffix(".fsd.bak"))
                .or_else(|| file_name.strip_suffix(".fsd.wal"))
                .or_else(|| file_name.strip_suffix(".fsd.conflicts.json"))
                .or_else(|| file_name.split_once(".fsd.corrupt-").map(|(hex, _)| hex))
                .or_else(|| {
                    file_name
                        .strip_suffix(".loro.tmp")
                        .and_then(|stem| stem.split('.').next())
                })
            else {
                continue;
            };
            if raw_hex.len() != 64 || !raw_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            if !keep.contains(&raw_hex.to_ascii_lowercase()) && std::fs::remove_file(&path).is_ok()
            {
                removed += 1;
            }
        }
        removed
    }

    /// Tạo mới 1 sheet rỗng (nếu chưa có) và đồng bộ qua mạng
    pub async fn add_sheet(&self, topic_id: &TopicId, sheet_id: &str) -> anyhow::Result<()> {
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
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

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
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
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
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

            // Cắt đúng phần vừa thêm mới
            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        // Nhả lock xong mới ghi WAL bền vững rồi broadcast ra mạng
        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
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
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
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

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        // 5. Nhả lock rồi ghi WAL bền vững & broadcast ra mạng
        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast_neighbors(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    pub async fn update_cursor(&self, topic_id: &TopicId, x: f64, y: f64) -> anyhow::Result<()> {
        self.update_cursor_on_sheet(topic_id, x, y, None, Vec::new())
            .await
    }

    pub async fn update_cursor_on_sheet(
        &self,
        topic_id: &TopicId,
        x: f64,
        y: f64,
        sheet_id: Option<String>,
        selected_ids: Vec<String>,
    ) -> anyhow::Result<()> {
        self.broadcast_cursor(topic_id, x, y, sheet_id, false, None, selected_ids)
            .await
    }

    pub async fn update_cursor_for_ai(
        &self,
        topic_id: &TopicId,
        x: f64,
        y: f64,
        sheet_id: Option<String>,
        peer_name: Option<String>,
    ) -> anyhow::Result<()> {
        self.broadcast_cursor(topic_id, x, y, sheet_id, true, peer_name, Vec::new())
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn broadcast_cursor(
        &self,
        topic_id: &TopicId,
        x: f64,
        y: f64,
        sheet_id: Option<String>,
        is_ai: bool,
        peer_name: Option<String>,
        selected_ids: Vec<String>,
    ) -> anyhow::Result<()> {
        let sender = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            if Self::get_peer_role_from_doc(&session.doc, &self.endpoint.id().to_string())
                .is_kicked()
            {
                return Ok(());
            }
            session.sender.clone()
        };

        let seq = self.cursor_seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let pkt = encode_signed_cursor(
            topic_id,
            &self.secret_key,
            &CursorUpdate {
                peer_id: self.endpoint.id().to_string(),
                x,
                y,
                sheet_id: sheet_id
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                is_ai: is_ai.then_some(true),
                peer_name: peer_name
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                selected_ids,
                seq,
            },
        )?;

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
        self.get_peer_role(topic_id, &my_id).await
    }

    /// Đọc quyền của 1 peer bất kỳ từ phòng đang mở
    pub async fn get_peer_role(&self, topic_id: &TopicId, peer_id: &str) -> RoomRole {
        let rooms = self.active_rooms.read().await;
        match rooms.get(topic_id) {
            Some(session) => Self::get_peer_role_from_doc(&session.doc, peer_id),
            None => RoomRole::ReadOnly,
        }
    }

    /// Đọc toàn bộ bảng quyền trong LoroMap("permissions") của phòng
    pub async fn get_all_peer_roles(&self, topic_id: &TopicId) -> HashMap<String, RoomRole> {
        let rooms = self.active_rooms.read().await;
        let Some(session) = rooms.get(topic_id) else {
            return HashMap::new();
        };
        let perms = session.doc.get_map("permissions");
        let mut roles = HashMap::new();
        if let LoroValue::Map(entries) = perms.get_value() {
            for (peer_id, value) in entries.iter() {
                if let LoroValue::String(role_str) = value {
                    roles.insert(peer_id.clone(), RoomRole::from_str(role_str.as_str()));
                }
            }
        }
        roles
    }

    /// Hàm riêng để chỉnh quyền (chỉ Owner mới có quyền gọi)
    pub async fn set_peer_role(
        &self,
        topic_id: &TopicId,
        target_peer_id: &str,
        new_role: RoomRole,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();

        let (sender, delta_bytes, doc, snapshot_path) = {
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
            if (target_peer_id == my_id || target_peer_id == "local") && new_role != RoomRole::Owner
            {
                anyhow::bail!("permission denied: owner cannot demote self");
            }

            // 2. Ghi quyền mới vào LoroMap("permissions") và xuất delta
            let before_vv = doc.oplog_vv();
            let perms = doc.get_map("permissions");
            perms.insert(target_peer_id, new_role.as_str())?;
            doc.commit();
            session.save_scheduled.store(false, Ordering::SeqCst);

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
            )
        };

        // 3. Nhả lock rồi ghi đĩa ngay và broadcast cập nhật quyền cho cả phòng
        if let Err(err) = save_doc_to_disk(&doc, &snapshot_path).await {
            log_error(&format!(
                "[SET ROLE] Lưu snapshot quyền thất bại ({topic_id:?}): {err}"
            ));
        }
        if !delta_bytes.is_empty() {
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(())
    }

    /// Ghi trạng thái khởi tạo (tên tệp + nodes + snapshots + tabs) vào phòng P2P theo từng khóa CRDT
    pub async fn seed_document_state(
        &self,
        topic_id: &TopicId,
        title: &str,
        nodes: Vec<JsonValue>,
        snapshots: Vec<JsonValue>,
        primary_tab_meta: Option<(String, u32)>,
        tabs: Vec<RoomTabState>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot seed document");
            }

            let before_vv = doc.oplog_vv();
            let trimmed_title = title.trim();
            if !trimmed_title.is_empty() {
                let meta_map = doc.get_map("meta");
                if meta_map
                    .get("title")
                    .and_then(|v| {
                        v.as_value()
                            .and_then(|lv| lv.as_string())
                            .map(|s| s.as_str().to_string())
                    })
                    .as_deref()
                    != Some(trimmed_title)
                {
                    meta_map.insert("title", trimmed_title)?;
                }
            }
            if let Some((tab_title, tab_order)) = primary_tab_meta {
                write_primary_tab_meta_to_doc(doc, &tab_title, tab_order)?;
            }
            let nodes_map = doc.get_map("nodes");
            for node in nodes {
                if let Some(id) = node
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                {
                    let node_map = nodes_map.ensure_mergeable_map(&id)?;
                    write_json_diff_to_loro_map(&node_map, &node)?;
                }
            }
            let snapshots_map = doc.get_map("snapshots");
            for snap in snapshots {
                if let Some(id) = snap
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                {
                    snapshots_map.insert(&id, json_to_loro(snap))?;
                }
            }
            for tab in tabs {
                write_tab_meta_to_doc(doc, &tab.id, &tab.title, tab.order)?;
                if !tab.nodes.is_empty() {
                    write_tab_delta_to_doc(doc, &tab.id, &tab.nodes, &[], &[])?;
                }
            }
            doc.commit();

            (
                session.sender.clone(),
                doc.export(ExportMode::updates(&before_vv))?,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Áp dụng chỉ các thay đổi (added / updated / removed_ids) vào LoroMap("nodes") để gộp CRDT không ghi đè node khác
    pub async fn apply_document_delta(
        &self,
        topic_id: &TopicId,
        added: Vec<JsonValue>,
        updated: Vec<JsonValue>,
        removed_ids: Vec<String>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot sync delta");
            }

            let before_vv = doc.oplog_vv();
            write_document_delta_to_doc(doc, &added, &updated, &removed_ids)?;
            doc.commit();

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Áp dụng chỉ các thay đổi node vào LoroMap("tabs")[tab_id]["nodes"]
    pub async fn apply_tab_delta(
        &self,
        topic_id: &TopicId,
        tab_id: &str,
        added: Vec<JsonValue>,
        updated: Vec<JsonValue>,
        removed_ids: Vec<String>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot sync tab delta");
            }

            let before_vv = doc.oplog_vv();
            write_tab_delta_to_doc(doc, tab_id, &added, &updated, &removed_ids)?;
            doc.commit();

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Đồng bộ tên/thứ tự của tab gốc (lưu trong meta để tương thích khi boardId của owner/guest khác nhau)
    pub async fn sync_primary_tab_meta(
        &self,
        topic_id: &TopicId,
        title: &str,
        order: u32,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot update primary tab");
            }

            let before_vv = doc.oplog_vv();
            write_primary_tab_meta_to_doc(doc, title, order)?;
            doc.commit();

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Tạo hoặc cập nhật metadata (title, order) của tab phụ mà không ghi đè nodes bên trong
    pub async fn sync_tab_meta(
        &self,
        topic_id: &TopicId,
        tab_id: &str,
        title: &str,
        order: u32,
        seed_nodes: Vec<JsonValue>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot update tab");
            }

            let before_vv = doc.oplog_vv();
            write_tab_meta_to_doc(doc, tab_id, title, order)?;
            if !seed_nodes.is_empty() {
                write_tab_delta_to_doc(doc, tab_id, &seed_nodes, &[], &[])?;
            }
            doc.commit();

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Xóa một tab phụ khỏi LoroMap("tabs")
    pub async fn delete_tab(&self, topic_id: &TopicId, tab_id: &str) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot delete tab");
            }

            let before_vv = doc.oplog_vv();
            delete_tab_from_doc(doc, tab_id)?;
            doc.commit();

            let delta = doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Đồng bộ tên tệp (meta.title) của phòng P2P sang các thành viên khác
    pub async fn sync_room_title(&self, topic_id: &TopicId, title: &str) -> anyhow::Result<()> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot rename room");
            }

            let before_vv = doc.oplog_vv();
            let meta_map = doc.get_map("meta");
            meta_map.insert("title", trimmed)?;
            doc.commit();

            (
                session.sender.clone(),
                doc.export(ExportMode::updates(&before_vv))?,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Đồng bộ thêm/cập nhật hoặc xóa các mốc snapshot (kèm payload nodes đầy đủ) vào LoroDoc CRDT của phòng P2P.
    pub async fn upsert_room_snapshots(
        &self,
        topic_id: &TopicId,
        upserted: Vec<RoomSnapshotRecord>,
        removed_ids: Vec<String>,
    ) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let doc = &session.doc;
            let my_role = Self::get_peer_role_from_doc(doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot mutate room snapshots");
            }

            let before_vv = doc.oplog_vv();
            let payloads_map = doc.get_map(SNAPSHOT_PAYLOADS_MAP);
            let legacy_snaps_map = doc.get_map("snapshots");
            let meta_map = doc.get_map("meta");
            let already_migrated = meta_map
                .get(SNAPSHOTS_MIGRATED_META_KEY)
                .and_then(|v| v.as_value().and_then(|lv| lv.as_bool().copied()))
                .unwrap_or(false);
            if !already_migrated {
                meta_map.insert(SNAPSHOTS_MIGRATED_META_KEY, true)?;
            }

            for snap in upserted {
                if snap.id.trim().is_empty() {
                    continue;
                }
                let encoded = serde_json::to_string(&snap)?;
                payloads_map.insert(&snap.id, encoded)?;
                if snap.tab_id.is_none() {
                    let meta_entry = serde_json::json!({
                        "id": snap.id,
                        "createdAt": snap.created_at,
                        "label": snap.label,
                    });
                    legacy_snaps_map.insert(&snap.id, json_to_loro(meta_entry))?;
                }
            }
            for rem_id in removed_ids {
                if rem_id.trim().is_empty() {
                    continue;
                }
                let _ = payloads_map.delete(&rem_id);
                let _ = legacy_snaps_map.delete(&rem_id);
            }
            doc.commit();

            (
                session.sender.clone(),
                doc.export(ExportMode::updates(&before_vv))?,
                doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(())
    }

    /// Đọc `RoomDocumentState` (tên tệp, tab gốc, document chính, và các tab phụ) từ LoroDoc CRDT
    pub async fn get_document_state(&self, topic_id: &TopicId) -> Option<RoomDocumentState> {
        let rooms = self.active_rooms.read().await;
        let session = rooms.get(topic_id)?;
        Some(read_document_state_from_doc(&session.doc))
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

    /// Biến thể nhận danh sách `peer_id` dạng chuỗi để tầng Tauri không phải phụ thuộc trực tiếp `iroh::EndpointId`.
    pub async fn ensure_asset_from_peer_ids(
        &self,
        topic_id: &TopicId,
        hash_hex: &str,
        peer_ids: &[String],
        event_tx: mpsc::UnboundedSender<CoreEvent>,
    ) -> anyhow::Result<bool> {
        let peers: Vec<EndpointId> = peer_ids
            .iter()
            .filter_map(|id| EndpointId::from_str(id).ok())
            .collect();
        if peers.is_empty() {
            let hash = HashFromBlobs::from_str(hash_hex).context("invalid asset hash")?;
            return Ok(self.store.blobs().has(hash).await?);
        }
        self.ensure_asset(topic_id, hash_hex, peers, event_tx).await
    }

    /// Hoàn tác 1 bước (Undo): chưa xóa ảnh ngay, đẩy hash vào pending_asset_gc
    pub async fn undo(&self, topic_id: &TopicId) -> anyhow::Result<bool> {
        let (sender, delta_bytes, did_undo, doc, snapshot_path, wal_frames, save_scheduled) = {
            let mut rooms = self.active_rooms.write().await;
            let session = rooms
                .get_mut(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let before_vv = session.doc.oplog_vv();
            let before_hashes = Self::collect_all_asset_hashes_in_doc(&session.doc);

            let did_undo = session.undo_manager.undo()?;
            if !did_undo {
                return Ok(false);
            }

            session.doc.commit();

            let after_hashes = Self::collect_all_asset_hashes_in_doc(&session.doc);
            for hash in before_hashes.difference(&after_hashes) {
                session.pending_asset_gc.insert(hash.clone());
            }

            let delta = session.doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                did_undo,
                session.doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(did_undo)
    }

    /// Làm lại 1 bước (Redo): ảnh quay lại sẽ được gỡ khỏi pending_asset_gc
    pub async fn redo(&self, topic_id: &TopicId) -> anyhow::Result<bool> {
        let (sender, delta_bytes, did_redo, doc, snapshot_path, wal_frames, save_scheduled) = {
            let mut rooms = self.active_rooms.write().await;
            let session = rooms
                .get_mut(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;

            let before_vv = session.doc.oplog_vv();
            let did_redo = session.undo_manager.redo()?;
            if !did_redo {
                return Ok(false);
            }

            session.doc.commit();

            let after_hashes = Self::collect_all_asset_hashes_in_doc(&session.doc);
            session
                .pending_asset_gc
                .retain(|hash| !after_hashes.contains(hash));

            let delta = session.doc.export(ExportMode::updates(&before_vv))?;
            (
                session.sender.clone(),
                delta,
                did_redo,
                session.doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }

        Ok(did_redo)
    }

    pub async fn can_undo(&self, topic_id: &TopicId) -> bool {
        let rooms = self.active_rooms.read().await;
        rooms
            .get(topic_id)
            .map(|s| s.undo_manager.can_undo())
            .unwrap_or(false)
    }

    pub async fn can_redo(&self, topic_id: &TopicId) -> bool {
        let rooms = self.active_rooms.read().await;
        rooms
            .get(topic_id)
            .map(|s| s.undo_manager.can_redo())
            .unwrap_or(false)
    }

    /// Chỉ xóa các hash trong pending_asset_gc khi không còn Redo được nữa (hoặc force = true lúc đóng phòng)
    pub async fn flush_pending_asset_gc(&self, topic_id: &TopicId, force: bool) -> usize {
        let hashes_to_remove = {
            let mut rooms = self.active_rooms.write().await;
            let Some(session) = rooms.get_mut(topic_id) else {
                return 0;
            };

            if session.pending_asset_gc.is_empty() {
                return 0;
            }
            if !force && session.undo_manager.can_redo() {
                return 0;
            }

            let live_hashes = Self::collect_all_asset_hashes_in_doc(&session.doc);
            session
                .pending_asset_gc
                .drain()
                .filter(|h| !live_hashes.contains(h))
                .collect::<Vec<String>>()
        };

        let mut removed = 0usize;
        for hash in hashes_to_remove {
            if self.remove_asset(&hash).await.is_ok() {
                removed += 1;
            }
        }
        removed
    }

    /// Chuẩn hoá `asset_hash` / `assetRef` (dạng `assets/<blake3>.<ext>` hoặc `<blake3>`) về chuỗi hex BLAKE3 64 ký tự.
    pub fn extract_asset_blob_hash(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let name = trimmed.strip_prefix("assets/").unwrap_or(trimmed);
        if name.contains(['/', '\\', '\0']) || name.contains("..") {
            return None;
        }
        let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
        HashFromBlobs::from_str(stem).ok().map(|h| h.to_string())
    }

    fn collect_all_asset_hashes_in_doc(doc: &LoroDoc) -> HashSet<String> {
        let mut hashes = HashSet::new();

        fn scan_json(val: &JsonValue, out: &mut HashSet<String>) {
            match val {
                JsonValue::Object(map) => {
                    for key in ["asset_hash", "assetRef", "asset_ref"] {
                        if let Some(JsonValue::String(s)) = map.get(key)
                            && let Some(hash) = FSDCore::extract_asset_blob_hash(s)
                        {
                            out.insert(hash);
                        }
                    }
                    for v in map.values() {
                        scan_json(v, out);
                    }
                }
                JsonValue::Array(arr) => {
                    for v in arr {
                        scan_json(v, out);
                    }
                }
                _ => {}
            }
        }

        for root_name in ["sheets", "nodes", "tabs", "components"] {
            if let Ok(json_val) = serde_json::to_value(doc.get_map(root_name).get_deep_value()) {
                scan_json(&json_val, &mut hashes);
            }
        }

        hashes
    }

    /// Kick 1 peer khỏi phòng: chuyển quyền sang Kicked để mọi máy trong phòng chặn truy cập
    pub async fn kick_peer(&self, topic_id: &TopicId, target_peer_id: &str) -> anyhow::Result<()> {
        let my_id = self.endpoint.id().to_string();
        if target_peer_id == my_id || target_peer_id == "local" {
            anyhow::bail!("permission denied: owner cannot kick self");
        }
        self.set_peer_role(topic_id, target_peer_id, RoomRole::Kicked)
            .await
    }

    pub async fn is_peer_kicked(&self, topic_id: &TopicId, peer_id: &str) -> bool {
        self.get_peer_role(topic_id, peer_id).await.is_kicked()
    }

    fn collect_changed_asset_hashes(
        doc: &LoroDoc,
        _before_frontiers: &loro::Frontiers,
        _after_frontiers: &loro::Frontiers,
    ) -> Vec<String> {
        // Quét toàn bộ assetRef/asset_hash hiện có trong doc (nodes, sheets, tabs, components);
        // `auto_fetch_hashes` tự bỏ qua mọi blob đã có sẵn trong FsStore local.
        Self::collect_all_asset_hashes_in_doc(doc)
            .into_iter()
            .collect()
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

    /// Xác định tác giả thật sự của gói Presence/Cursor trên gossip đa chặng:
    /// - Gói có chữ ký Ed25519 hợp lệ luôn tin theo tác giả đã ký (kể cả khi đi qua relay).
    /// - Gói cũ chưa có chữ ký: giữ nguyên `claimed_peer_id` nếu đi qua relay (tránh ghi đè
    ///   tên của peer trung gian bằng `msg.delivered_from`), và từ chối nếu tác giả đã từng ký.
    #[allow(clippy::too_many_arguments)]
    fn resolve_packet_author(
        packet_kind: &str,
        topic_id: &TopicId,
        claimed_peer_id: &str,
        verified_author: anyhow::Result<Option<EndpointId>>,
        delivered_from: EndpointId,
        scope: DeliveryScope,
        my_endpoint_id: EndpointId,
        signed_peers: &mut HashSet<EndpointId>,
        doc: &LoroDoc,
    ) -> Option<(EndpointId, bool)> {
        let (author, is_signed) = match verified_author {
            Ok(Some(author)) => {
                signed_peers.insert(author);
                (author, true)
            }
            Ok(None) => {
                let candidate = if scope.is_direct() {
                    delivered_from
                } else {
                    match EndpointId::from_str(claimed_peer_id.trim()) {
                        Ok(parsed) => parsed,
                        Err(_) => return None,
                    }
                };
                if signed_peers.contains(&candidate) {
                    log_warn(&format!(
                        "[P2P] Bỏ qua gói {packet_kind} không chữ ký giả mạo peer đã ký {candidate} (topic={topic_id:?})"
                    ));
                    return None;
                }
                (candidate, false)
            }
            Err(err) => {
                log_warn(&format!(
                    "[P2P] Bỏ qua gói {packet_kind} chữ ký không hợp lệ từ {delivered_from} (topic={topic_id:?}): {err}"
                ));
                return None;
            }
        };
        if author == my_endpoint_id {
            return None;
        }
        let author_id = author.to_string();
        if Self::get_peer_role_from_doc(doc, &author_id).is_kicked() {
            return None;
        }
        Some((author, is_signed))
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
        secret_key: SecretKey,
        my_presence: Arc<RwLock<PeerPresence>>,
        event_tx: mpsc::UnboundedSender<CoreEvent>,
        snapshot_path: PathBuf,
        save_scheduled: Arc<AtomicBool>,
        wal_frames: Arc<AtomicUsize>,
        pending_conflicts: Arc<RwLock<Vec<NodeConflict>>>,
        trusted_bootstrap_peers: HashSet<EndpointId>,
        bootstrap_peers: Vec<EndpointId>,
    ) -> JoinHandle<()> {
        tokio::spawn(async move {
            let my_endpoint_id = endpoint.id();
            let my_id = my_endpoint_id.to_string();
            let mut last_sync_req: Option<std::time::Instant> = None;
            let sync_cooldown = Duration::from_secs(2);
            let mut last_presence_on_sync: HashMap<EndpointId, std::time::Instant> = HashMap::new();
            let presence_sync_cooldown = Duration::from_secs(15);
            let mut signed_peers: HashSet<EndpointId> = HashSet::new();
            let mut last_presence_seq: HashMap<EndpointId, (u128, u64)> = HashMap::new();
            let mut neighbor_presence_packets: HashMap<EndpointId, Bytes> = HashMap::new();
            let mut last_rejoin: Option<std::time::Instant> = None;
            let rejoin_cooldown = Duration::from_secs(9);
            let mut sync_interval = tokio::time::interval(Duration::from_secs(3));
            sync_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            // Bỏ qua tick đầu tiên ngay lúc vừa subscribe để tránh spam trước khi NeighborUp
            sync_interval.tick().await;
            let mut known_neighbors: HashSet<EndpointId> = HashSet::new();
            let mut last_cursor_seq: HashMap<String, u64> = HashMap::new();
            let mut reconnect_peers: HashSet<EndpointId> = bootstrap_peers
                .into_iter()
                .filter(|peer| *peer != my_endpoint_id)
                .collect();

            loop {
                let event = tokio::select! {
                    maybe_event = receiver.next() => {
                        let Some(ev) = maybe_event else {
                            break;
                        };
                        ev
                    }
                    _ = sync_interval.tick() => {
                        if known_neighbors.is_empty() {
                            // Chủ động dial lại peer đã biết sau NeighborDown / rớt relay
                            if !reconnect_peers.is_empty()
                                && last_rejoin.is_none_or(|t| t.elapsed() >= rejoin_cooldown)
                            {
                                let peers: Vec<EndpointId> =
                                    reconnect_peers.iter().copied().collect();
                                if let Err(err) = sender.join_peers(peers).await {
                                    log_warn(&format!(
                                        "[P2P] Rejoin peers thất bại (topic={topic_id:?}): {err}"
                                    ));
                                }
                                last_rejoin = Some(std::time::Instant::now());
                            }
                            continue;
                        }
                        if Self::get_peer_role_from_doc(&doc, &my_id).is_kicked() {
                            continue;
                        }
                        // Đồng bộ anti-entropy định kỳ khi có neighbor kết nối để tự hồi phục sau restart/mất gói/3-peer relay
                        if last_sync_req.is_none_or(|t| t.elapsed() >= sync_cooldown) {
                            let vv_bytes = doc.oplog_vv().encode();
                            if let Err(err) = sender
                                .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                                .await
                            {
                                log_warn(&format!(
                                    "[SYNC REQ] Gửi anti-entropy thất bại ({} byte, topic={topic_id:?}): {err}",
                                    vv_bytes.len()
                                ));
                            }
                            last_sync_req = Some(std::time::Instant::now());
                        }
                        continue;
                    }
                };

                match event {
                    Ok(Event::NeighborUp(peer_id)) => {
                        if Self::get_peer_role_from_doc(&doc, &my_id).is_kicked() {
                            continue;
                        }
                        known_neighbors.insert(peer_id);
                        last_presence_on_sync.remove(&peer_id);
                        if peer_id != my_endpoint_id {
                            reconnect_peers.insert(peer_id);
                        }
                        log_info(&format!(
                            "[P2P] NeighborUp peer={peer_id} topic={topic_id:?} (neighbors={})",
                            known_neighbors.len()
                        ));
                        let _ = event_tx.send(CoreEvent::PeerJoined { topic_id, peer_id });

                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

                        if Self::get_peer_role_from_doc(&doc, &my_id).is_kicked() {
                            continue;
                        }
                        let current_presence = my_presence.read().await.clone();
                        if let Ok(pkt) =
                            encode_signed_presence(&topic_id, &secret_key, &current_presence)
                        {
                            let _ = sender.broadcast(pkt).await;
                        }
                        // Chuyển tiếp gói Presence đã ký của các neighbor trực tiếp khác để peer mới thấy đủ tên ngay
                        for (&other_id, cached_pkt) in &neighbor_presence_packets {
                            if other_id != peer_id
                                && known_neighbors.contains(&other_id)
                                && !Self::get_peer_role_from_doc(&doc, &other_id.to_string())
                                    .is_kicked()
                            {
                                let _ = sender.broadcast_neighbors(cached_pkt.clone()).await;
                            }
                        }

                        let vv_bytes = doc.oplog_vv().encode();
                        let _ = sender
                            .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                            .await;
                        last_sync_req = Some(std::time::Instant::now());
                    }

                    Ok(Event::NeighborDown(peer_id)) => {
                        known_neighbors.remove(&peer_id);
                        last_presence_on_sync.remove(&peer_id);
                        neighbor_presence_packets.remove(&peer_id);
                        let peer_key = peer_id.to_string();
                        last_cursor_seq.remove(&peer_key);
                        last_cursor_seq.remove(&format!("{peer_key}:ai"));
                        log_info(&format!(
                            "[P2P] NeighborDown peer={peer_id} topic={topic_id:?} (neighbors={})",
                            known_neighbors.len()
                        ));
                        let _ = event_tx.send(CoreEvent::PeerLeft { topic_id, peer_id });
                    }

                    Ok(Event::Lagged) => {
                        if Self::get_peer_role_from_doc(&doc, &my_id).is_kicked() {
                            continue;
                        }
                        log_warn(&format!(
                            "[P2P] Gossip Event::Lagged topic={topic_id:?} -> xin đồng bộ lại"
                        ));
                        if last_sync_req.is_none_or(|t| t.elapsed() >= sync_cooldown) {
                            let vv_bytes = doc.oplog_vv().encode();
                            let _ = sender
                                .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                                .await;
                            last_sync_req = Some(std::time::Instant::now());
                        }
                    }

                    Ok(Event::Received(msg)) => {
                        if Self::get_peer_role_from_doc(&doc, &my_id).is_kicked() {
                            continue;
                        }
                        let sender_id = msg.delivered_from.to_string();
                        if Self::get_peer_role_from_doc(&doc, &sender_id).is_kicked() {
                            log_warn(&format!(
                                "[KICK GUARD] Bỏ qua gói tin từ peer đã bị kick {sender_id} (topic={topic_id:?})"
                            ));
                            continue;
                        }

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
                            // 1. Nhánh đồng bộ: khi bảng permissions còn rỗng (bootstrap lần đầu), chỉ tin
                            // peer trong danh sách bootstrap của mã mời (Owner) để chống đầu độc bảng quyền;
                            // sau khi đã có permissions, chỉ chấp nhận từ peer có quyền sửa và cấm non-Owner sửa permissions.
                            Packet::SyncRes(bytes) => {
                                let sender_id = msg.delivered_from.to_string();
                                let perms_empty = doc.get_map("permissions").is_empty();
                                if perms_empty {
                                    if !trusted_bootstrap_peers.is_empty()
                                        && !trusted_bootstrap_peers.contains(&msg.delivered_from)
                                    {
                                        log_warn(&format!(
                                            "[SYNC RES DROP] Bỏ qua SyncRes bootstrap từ peer không nằm trong bootstrap_peers {sender_id} (topic={topic_id:?})"
                                        ));
                                        continue;
                                    }
                                } else {
                                    let sender_role =
                                        Self::get_peer_role_from_doc(&doc, &sender_id);
                                    if !sender_role.can_edit() {
                                        log_warn(&format!(
                                            "[SYNC RES DROP] Bỏ qua SyncRes từ peer chỉ xem {sender_id} (topic={topic_id:?})"
                                        ));
                                        continue;
                                    }
                                    if sender_role != RoomRole::Owner {
                                        let perms_before = doc.get_map("permissions").get_value();
                                        let staging = doc.fork();
                                        match staging.import(&bytes) {
                                            Ok(_) => {
                                                let perms_after =
                                                    staging.get_map("permissions").get_value();
                                                if perms_after != perms_before {
                                                    log_warn(&format!(
                                                        "[SYNC RES DROP] Non-owner {sender_id} cố thay đổi bảng permissions (topic={topic_id:?})"
                                                    ));
                                                    continue;
                                                }
                                            }
                                            Err(e) => {
                                                log_error(&format!(
                                                    "[SYNC RES] Import snapshot thất bại ({topic_id:?}): {e}"
                                                ));
                                                let _ = event_tx.send(CoreEvent::SyncError {
                                                    topic_id,
                                                    message: format!(
                                                        "loro sync import failed: {e}"
                                                    ),
                                                });
                                                continue;
                                            }
                                        }
                                    }
                                }

                                let old_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                let before = doc.oplog_frontiers();
                                let stamps_before = read_resolution_stamps(&doc);
                                let analysis = Self::analyze_conflicts_against_doc(&doc, &bytes);

                                if let Err(e) = doc.import(&bytes) {
                                    log_error(&format!(
                                        "[SYNC RES] Import snapshot thất bại ({topic_id:?}): {e}"
                                    ));
                                    let _ = event_tx.send(CoreEvent::SyncError {
                                        topic_id,
                                        message: format!("loro sync import failed: {e}"),
                                    });
                                } else {
                                    let after = doc.oplog_frontiers();

                                    // Chỉ xử lý kéo ảnh, WAL/compaction, check role và báo UI khi doc thực sự có thay đổi mới
                                    if after != before {
                                        log_info(&format!(
                                            "[SYNC RES] Đã hợp nhất {} byte từ {} (topic={topic_id:?})",
                                            bytes.len(),
                                            msg.delivered_from
                                        ));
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

                                        Self::persist_wal_or_compact(
                                            topic_id,
                                            &doc,
                                            &bytes,
                                            &snapshot_path,
                                            &wal_frames,
                                            &save_scheduled,
                                        )
                                        .await;

                                        let new_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                        Self::reconcile_conflicts_after_import(
                                            topic_id,
                                            &doc,
                                            new_role,
                                            &stamps_before,
                                            analysis,
                                            &pending_conflicts,
                                            &snapshot_path,
                                            &event_tx,
                                        )
                                        .await;

                                        if new_role != old_role {
                                            let _ = event_tx.send(CoreEvent::RoleChanged {
                                                topic_id,
                                                peer_id: my_id.clone(),
                                                new_role,
                                            });
                                        }
                                        if !new_role.is_kicked() {
                                            let _ = event_tx.send(CoreEvent::DeltaApplied {
                                                topic_id,
                                                from: msg.delivered_from,
                                            });
                                        }
                                    }
                                }
                            }

                            // 2. Nhánh cập nhật trực tiếp: kiểm tra quyền của người gửi TRƯỚC khi import
                            Packet::Delta(bytes) => {
                                let sender_id = msg.delivered_from.to_string();
                                let role = Self::get_peer_role_from_doc(&doc, &sender_id);
                                if !role.can_edit() {
                                    let perms_empty = doc.get_map("permissions").is_empty();
                                    log_warn(&format!(
                                        "[DELTA DROP] Bỏ qua delta từ {sender_id} (perms_empty={perms_empty}, topic={topic_id:?})"
                                    ));
                                    // Xin đồng bộ lại theo cooldown kể cả khi permissions không rỗng
                                    // (phòng trường hợp snapshot cũ chưa có quyền Editor mới được cấp)
                                    if last_sync_req.is_none_or(|t| t.elapsed() >= sync_cooldown) {
                                        let vv_bytes = doc.oplog_vv().encode();
                                        let _ = sender
                                            .broadcast_neighbors(encode_raw(
                                                MSG_SYNC_REQ,
                                                &vv_bytes,
                                            ))
                                            .await;
                                        last_sync_req = Some(std::time::Instant::now());
                                    }
                                    continue;
                                }
                                if role != RoomRole::Owner {
                                    let perms_before = doc.get_map("permissions").get_value();
                                    let staging = doc.fork();
                                    match staging.import(&bytes) {
                                        Ok(_) => {
                                            let perms_after =
                                                staging.get_map("permissions").get_value();
                                            if perms_after != perms_before {
                                                log_warn(&format!(
                                                    "[DELTA DROP] Non-owner {sender_id} cố thay đổi bảng permissions (topic={topic_id:?})"
                                                ));
                                                continue;
                                            }
                                        }
                                        Err(e) => {
                                            log_error(&format!(
                                                "[DELTA] Import thất bại ({topic_id:?}): {e}"
                                            ));
                                            let _ = event_tx.send(CoreEvent::SyncError {
                                                topic_id,
                                                message: format!("loro import failed: {e}"),
                                            });
                                            continue;
                                        }
                                    }
                                }

                                let old_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                let before = doc.oplog_frontiers();
                                let stamps_before = read_resolution_stamps(&doc);
                                let analysis = Self::analyze_conflicts_against_doc(&doc, &bytes);

                                if let Err(e) = doc.import(&bytes) {
                                    log_error(&format!(
                                        "[DELTA] Import thất bại ({topic_id:?}): {e}"
                                    ));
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

                                        Self::persist_wal_or_compact(
                                            topic_id,
                                            &doc,
                                            &bytes,
                                            &snapshot_path,
                                            &wal_frames,
                                            &save_scheduled,
                                        )
                                        .await;

                                        let new_role = Self::get_peer_role_from_doc(&doc, &my_id);
                                        Self::reconcile_conflicts_after_import(
                                            topic_id,
                                            &doc,
                                            new_role,
                                            &stamps_before,
                                            analysis,
                                            &pending_conflicts,
                                            &snapshot_path,
                                            &event_tx,
                                        )
                                        .await;

                                        if new_role != old_role {
                                            let _ = event_tx.send(CoreEvent::RoleChanged {
                                                topic_id,
                                                peer_id: my_id.clone(),
                                                new_role,
                                            });
                                        }
                                        if !new_role.is_kicked() {
                                            let _ = event_tx.send(CoreEvent::DeltaApplied {
                                                topic_id,
                                                from: msg.delivered_from,
                                            });
                                        }
                                    }
                                }
                            }

                            Packet::SyncReq(vv_bytes) => {
                                // Gửi lại Presence mới nhất khi peer xin đồng bộ (theo từng neighbor để peer mới vào nhận ngay)
                                let should_send_presence = last_presence_on_sync
                                    .get(&msg.delivered_from)
                                    .is_none_or(|t| t.elapsed() >= presence_sync_cooldown);
                                if should_send_presence {
                                    let current_presence = my_presence.read().await.clone();
                                    if let Ok(pkt) = encode_signed_presence(
                                        &topic_id,
                                        &secret_key,
                                        &current_presence,
                                    ) {
                                        let _ = sender.broadcast(pkt).await;
                                        last_presence_on_sync
                                            .insert(msg.delivered_from, std::time::Instant::now());
                                    }
                                }

                                let diff = match VersionVector::decode(&vv_bytes) {
                                    Ok(remote_vv) if !remote_vv.is_empty() => {
                                        doc.export(ExportMode::updates(&remote_vv))
                                    }
                                    _ => doc.export(ExportMode::snapshot()),
                                };

                                match diff {
                                    Ok(bytes) if !bytes.is_empty() => {
                                        if let Err(err) = sender
                                            .broadcast_neighbors(encode_raw(MSG_SYNC_RES, &bytes))
                                            .await
                                        {
                                            log_error(&format!(
                                                "[SYNC RES] Gửi thất bại ({} byte, topic={topic_id:?}): {err}",
                                                bytes.len()
                                            ));
                                        }
                                    }
                                    Ok(_) => {}
                                    Err(err) => {
                                        log_error(&format!(
                                            "[SYNC RES] Xuất diff thất bại (topic={topic_id:?}): {err}"
                                        ));
                                    }
                                }
                            }

                            Packet::Presence(decoded) => {
                                let verified = decoded.verify_author(&topic_id);
                                let Some((author, is_signed)) = Self::resolve_packet_author(
                                    "Presence",
                                    &topic_id,
                                    &decoded.presence.peer_id,
                                    verified,
                                    msg.delivered_from,
                                    msg.scope,
                                    my_endpoint_id,
                                    &mut signed_peers,
                                    &doc,
                                ) else {
                                    continue;
                                };
                                if is_signed {
                                    if let Some(seq) = decoded.parsed_seq() {
                                        if last_presence_seq
                                            .get(&author)
                                            .is_some_and(|&prev| seq <= prev)
                                        {
                                            continue;
                                        }
                                        last_presence_seq.insert(author, seq);
                                    }
                                    if known_neighbors.contains(&author) {
                                        neighbor_presence_packets
                                            .insert(author, msg.content.clone());
                                    }
                                }
                                let mut presence = decoded.presence;
                                presence.peer_id = author.to_string();
                                let _ = event_tx
                                    .send(CoreEvent::PresenceUpdated { topic_id, presence });
                                // Nếu đã nhận được Presence nhưng chưa có bảng permissions (mất gói SyncReq/SyncRes ban đầu),
                                // chủ động xin đồng bộ lại theo cooldown để không bị kẹt ở màn hình trống / Can view.
                                if doc.get_map("permissions").is_empty()
                                    && last_sync_req.is_none_or(|t| t.elapsed() >= sync_cooldown)
                                {
                                    let vv_bytes = doc.oplog_vv().encode();
                                    let _ = sender
                                        .broadcast_neighbors(encode_raw(MSG_SYNC_REQ, &vv_bytes))
                                        .await;
                                    last_sync_req = Some(std::time::Instant::now());
                                }
                            }

                            Packet::Cursor(decoded) => {
                                let verified = decoded.verify_author(&topic_id);
                                let Some((author, _)) = Self::resolve_packet_author(
                                    "Cursor",
                                    &topic_id,
                                    &decoded.cursor.peer_id,
                                    verified,
                                    msg.delivered_from,
                                    msg.scope,
                                    my_endpoint_id,
                                    &mut signed_peers,
                                    &doc,
                                ) else {
                                    continue;
                                };
                                let mut cursor = decoded.cursor;
                                cursor.peer_id = author.to_string();
                                if cursor.seq > 0 {
                                    let seq_key = if cursor.is_ai == Some(true) {
                                        format!("{}:ai", cursor.peer_id)
                                    } else {
                                        cursor.peer_id.clone()
                                    };
                                    if let Some(&prev) = last_cursor_seq.get(&seq_key)
                                        && cursor.seq <= prev
                                    {
                                        continue;
                                    }
                                    last_cursor_seq.insert(seq_key, cursor.seq);
                                }
                                let _ = event_tx.send(CoreEvent::CursorMoved { topic_id, cursor });
                            }

                            Packet::RoomClosed(decoded) => {
                                let owner = match decoded.verify_owner(&topic_id) {
                                    Ok(id) => id,
                                    Err(err) => {
                                        log_warn(&format!(
                                            "[P2P] Bỏ qua gói RoomClosed chữ ký không hợp lệ từ {} (topic={topic_id:?}): {err}",
                                            msg.delivered_from
                                        ));
                                        continue;
                                    }
                                };
                                if owner == my_endpoint_id {
                                    continue;
                                }
                                if Self::get_peer_role_from_doc(&doc, &owner.to_string())
                                    != RoomRole::Owner
                                {
                                    log_warn(&format!(
                                        "[P2P] Bỏ qua gói RoomClosed từ peer không phải chủ phòng {owner} (topic={topic_id:?})"
                                    ));
                                    continue;
                                }
                                log_info(&format!(
                                    "[P2P] Chủ phòng {owner} đã đóng phòng (topic={topic_id:?})"
                                ));
                                let _ = event_tx.send(CoreEvent::RoomClosed {
                                    topic_id,
                                    reason: decoded.reason,
                                });
                                break;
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

    /// Ghi delta xuống `.wal` (`write + sync_all`) ngay trên mỗi commit (spec 2A).
    /// Tự động compact sang snapshot chính khi vượt ngưỡng 512 KiB hoặc 200 frame.
    async fn persist_wal_or_compact(
        topic_id: TopicId,
        doc: &LoroDoc,
        delta_bytes: &[u8],
        snapshot_path: &Path,
        wal_frames: &Arc<AtomicUsize>,
        save_scheduled: &Arc<AtomicBool>,
    ) {
        if delta_bytes.is_empty() {
            return;
        }
        let wal_path = wal_path_for(snapshot_path);
        let payload = delta_bytes.to_vec();
        let wal_for_write = wal_path.clone();
        let append_res =
            tokio::task::spawn_blocking(move || append_wal_frame_sync(&wal_for_write, &payload))
                .await;

        match append_res {
            Ok(Ok(_)) => {
                let count = wal_frames.fetch_add(1, Ordering::SeqCst) + 1;
                if should_compact_wal(&wal_path, count) {
                    save_scheduled.store(false, Ordering::SeqCst);
                    if let Err(err) = save_doc_to_disk(doc, snapshot_path).await {
                        log_error(&format!(
                            "[WAL COMPACT] Compact snapshot ({topic_id:?}) thất bại: {err}"
                        ));
                    } else {
                        wal_frames.store(0, Ordering::SeqCst);
                    }
                } else {
                    Self::schedule_auto_save(
                        topic_id,
                        doc.clone(),
                        snapshot_path.to_path_buf(),
                        save_scheduled.clone(),
                        wal_frames.clone(),
                    );
                }
            }
            Ok(Err(err)) => {
                log_error(&format!(
                    "[WAL] Ghi frame thất bại ({topic_id:?}): {err}; chuyển sang snapshot đầy đủ"
                ));
                save_scheduled.store(false, Ordering::SeqCst);
                if let Err(save_err) = save_doc_to_disk(doc, snapshot_path).await {
                    log_error(&format!(
                        "[WAL FALLBACK] Lưu snapshot ({topic_id:?}) thất bại: {save_err}"
                    ));
                } else {
                    wal_frames.store(0, Ordering::SeqCst);
                }
            }
            Err(err) => {
                log_error(&format!("[WAL] Join error ({topic_id:?}): {err}"));
            }
        }
    }

    /// Tách 3-way conflict cho root `nodes`, toàn bộ tab phụ và `_conflict_resolutions` trước khi import.
    fn analyze_conflicts_against_doc(doc: &LoroDoc, remote_bytes: &[u8]) -> ConflictAnalysis {
        if doc.get_map("nodes").is_empty() && doc.get_map("tabs").is_empty() {
            return ConflictAnalysis::default();
        }
        match analyze_incoming_conflicts(doc, remote_bytes) {
            Ok(analysis) => analysis,
            Err(err) => {
                log_warn(&format!("[CONFLICT] Bỏ qua phân tích conflict: {err}"));
                ConflictAnalysis::default()
            }
        }
    }

    /// Đường dẫn file sidecar lưu `pending_conflicts` cạnh snapshot phòng: `<topic_id>.fsd.conflicts.json`.
    fn conflicts_path_for(snapshot_path: &Path) -> PathBuf {
        let stem = snapshot_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("room.fsd");
        snapshot_path.with_file_name(format!("{stem}.conflicts.json"))
    }

    fn load_pending_conflicts_from_disk(snapshot_path: &Path) -> Vec<NodeConflict> {
        let path = Self::conflicts_path_for(snapshot_path);
        let Ok(bytes) = std::fs::read(&path) else {
            return Vec::new();
        };
        match serde_json::from_slice::<Vec<NodeConflict>>(&bytes) {
            Ok(conflicts) => conflicts,
            Err(err) => {
                log_warn(&format!(
                    "[CONFLICT] Không đọc được sidecar xung đột {path:?}: {err}"
                ));
                Vec::new()
            }
        }
    }

    fn persist_pending_conflicts_sync(snapshot_path: &Path, conflicts: &[NodeConflict]) {
        let path = Self::conflicts_path_for(snapshot_path);
        if conflicts.is_empty() {
            if let Err(err) = std::fs::remove_file(&path)
                && err.kind() != std::io::ErrorKind::NotFound
            {
                log_warn(&format!(
                    "[CONFLICT] Không xóa được sidecar xung đột {path:?}: {err}"
                ));
            }
            return;
        }
        match serde_json::to_vec(conflicts) {
            Ok(bytes) => {
                if let Err(err) = write_bytes_atomic_durable(&path, &bytes, false) {
                    log_warn(&format!(
                        "[CONFLICT] Không lưu được sidecar xung đột {path:?}: {err}"
                    ));
                }
            }
            Err(err) => {
                log_warn(&format!(
                    "[CONFLICT] Không serialize được danh sách xung đột {path:?}: {err}"
                ));
            }
        }
    }

    /// Gộp conflict mới vào danh sách đang chờ (khử trùng theo `id`), lưu bền xuống đĩa và trả về danh sách đầy đủ.
    async fn record_pending_conflicts(
        pending_conflicts: &RwLock<Vec<NodeConflict>>,
        snapshot_path: &Path,
        incoming: Vec<NodeConflict>,
    ) -> Vec<NodeConflict> {
        let mut guard = pending_conflicts.write().await;
        for conflict in incoming {
            if let Some(existing) = guard.iter_mut().find(|c| c.id == conflict.id) {
                *existing = conflict;
            } else {
                guard.push(conflict);
            }
        }
        let snapshot = guard.clone();
        Self::persist_pending_conflicts_sync(snapshot_path, &snapshot);
        snapshot
    }

    /// Đồng bộ hóa `pending_conflicts` sau khi import gói `MSG_SYNC_RES` / `MSG_DELTA`:
    /// - Peer `ReadOnly` không bao giờ bật modal conflict (tự xóa nếu vừa bị hạ quyền).
    /// - Nếu gói tin chứa `_conflict_resolutions` stamp mới -> tự đóng modal các mục đã giải quyết
    ///   (kể cả `AutoMergeAll`) và phát `CoreEvent::ConflictsResolved`.
    /// - Nếu 2 máy bấm giải quyết đúng cùng lúc -> không mở lại modal ping-pong, hội tụ theo Loro CRDT.
    #[allow(clippy::too_many_arguments)]
    async fn reconcile_conflicts_after_import(
        topic_id: TopicId,
        doc: &LoroDoc,
        new_role: RoomRole,
        stamps_before: &BTreeMap<String, String>,
        analysis: ConflictAnalysis,
        pending_conflicts: &RwLock<Vec<NodeConflict>>,
        snapshot_path: &Path,
        event_tx: &mpsc::UnboundedSender<CoreEvent>,
    ) {
        if !new_role.can_edit() {
            let mut guard = pending_conflicts.write().await;
            if !guard.is_empty() {
                guard.clear();
                Self::persist_pending_conflicts_sync(snapshot_path, &guard);
                drop(guard);
                let _ = event_tx.send(CoreEvent::ConflictsDetected {
                    topic_id,
                    conflicts: Vec::new(),
                });
            }
            return;
        }

        let stamps_after = read_resolution_stamps(doc);
        let mut newly_stamped_ids = HashSet::new();
        for (id, raw_after) in &stamps_after {
            if stamps_before.get(id) != Some(raw_after) {
                newly_stamped_ids.insert(id.clone());
            }
        }

        let concurrent = !analysis.concurrent_resolved_ids.is_empty();
        let mut clear_ids = newly_stamped_ids;
        for id in &analysis.concurrent_resolved_ids {
            clear_ids.insert(id.clone());
        }

        let (cleared_count, remaining_after_prune) = if !clear_ids.is_empty() {
            let mut guard = pending_conflicts.write().await;
            let before_len = guard.len();
            guard.retain(|c| {
                !clear_ids.contains(&c.id)
                    && !clear_ids.contains(&make_conflict_id(c.tab_id.as_deref(), &c.node_id, "*"))
            });
            let cleared = before_len.saturating_sub(guard.len());
            if cleared > 0 {
                Self::persist_pending_conflicts_sync(snapshot_path, &guard);
            }
            (cleared, guard.clone())
        } else {
            (0, pending_conflicts.read().await.clone())
        };

        let mut incoming_conflicts = analysis.conflicts;
        if !clear_ids.is_empty() {
            incoming_conflicts.retain(|c| {
                !clear_ids.contains(&c.id)
                    && !clear_ids.contains(&make_conflict_id(c.tab_id.as_deref(), &c.node_id, "*"))
            });
        }

        if cleared_count > 0 || concurrent {
            let mut winner_id: Option<String> = None;
            let mut winner_name: Option<String> = None;
            let mut mixed_winners = false;
            for id in &clear_ids {
                if let Some(raw) = stamps_after.get(id)
                    && let Some(parsed) = parse_resolution_stamp(raw)
                {
                    match &winner_id {
                        None => {
                            winner_id = Some(parsed.resolved_by);
                            winner_name = Some(parsed.resolver_name);
                        }
                        Some(prev) if prev != &parsed.resolved_by => {
                            mixed_winners = true;
                        }
                        _ => {}
                    }
                }
            }
            let (resolved_by, resolver_name) = if mixed_winners {
                (String::new(), String::new())
            } else {
                (
                    winner_id.unwrap_or_default(),
                    winner_name.unwrap_or_default(),
                )
            };
            let resolved_count = if cleared_count > 0 {
                cleared_count
            } else {
                analysis.concurrent_resolved_ids.len()
            };
            let _ = event_tx.send(CoreEvent::ConflictsResolved {
                topic_id,
                remaining: remaining_after_prune,
                resolved_count,
                resolved_by,
                resolver_name,
                concurrent,
            });
        }

        if !incoming_conflicts.is_empty() {
            let all_pending = Self::record_pending_conflicts(
                pending_conflicts,
                snapshot_path,
                incoming_conflicts,
            )
            .await;
            if !all_pending.is_empty() {
                let _ = event_tx.send(CoreEvent::ConflictsDetected {
                    topic_id,
                    conflicts: all_pending,
                });
            }
        }
    }

    /// Hợp nhất thay đổi offline từ `local_doc` (của `AppState`) vào phòng P2P trước khi nhận remote (spec 5A).
    /// Cấm ghi đè mù; mọi conflict thật được ghi nhận vào `pending_conflicts` để hiển thị Diff View.
    pub async fn merge_local_doc_into_room(
        &self,
        topic_id: &TopicId,
        local_doc: &LoroDoc,
    ) -> anyhow::Result<Vec<NodeConflict>> {
        let my_id = self.endpoint.id().to_string();
        let is_shallow_local = local_doc.is_shallow();
        let local_bytes = if is_shallow_local {
            Vec::new()
        } else {
            local_doc.export(ExportMode::Snapshot)?
        };
        let (sender, delta_bytes, fresh_conflicts, snapshot_path, wal_frames, save_scheduled, doc) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let my_role = Self::get_peer_role_from_doc(&session.doc, &my_id);
            if !my_role.can_edit() {
                return Ok(Vec::new());
            }

            let room_bytes = session.doc.export(ExportMode::Snapshot)?;
            let analysis = Self::analyze_conflicts_against_doc(local_doc, &room_bytes);
            let before_vv = session.doc.oplog_vv();
            if is_shallow_local {
                // Shallow-compacted local docs cannot be binary-imported into a full-history room doc;
                // materialize current node state as standard CRDT ops so all peers stay compatible.
                let deep = local_doc.get_map("nodes").get_deep_value();
                if let Ok(JsonValue::Object(local_nodes)) = serde_json::to_value(deep) {
                    let room_nodes = session.doc.get_map("nodes");
                    for (node_id, node_val) in local_nodes {
                        let target = room_nodes.ensure_mergeable_map(&node_id)?;
                        write_json_diff_to_loro_map(&target, &node_val)?;
                    }
                    session.doc.commit();
                }
            } else {
                session.doc.import(&local_bytes)?;
            }
            let delta = session.doc.export(ExportMode::updates(&before_vv))?;
            let fresh = if !analysis.conflicts.is_empty() {
                Self::record_pending_conflicts(
                    &session.pending_conflicts,
                    &session.snapshot_path,
                    analysis.conflicts,
                )
                .await
            } else {
                Vec::new()
            };
            (
                session.sender.clone(),
                delta,
                fresh,
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
                session.doc.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(fresh_conflicts)
    }

    /// Lấy danh sách xung đột chưa giải quyết của phòng.
    pub async fn get_pending_conflicts(&self, topic_id: &TopicId) -> Vec<NodeConflict> {
        let rooms = self.active_rooms.read().await;
        let Some(session) = rooms.get(topic_id) else {
            return Vec::new();
        };
        let my_id = self.endpoint.id().to_string();
        if !Self::get_peer_role_from_doc(&session.doc, &my_id).can_edit() {
            return Vec::new();
        }
        session.pending_conflicts.read().await.clone()
    }

    /// Áp dụng lựa chọn giải quyết conflict từ Diff View (`KeepLocal` / `KeepRemote` / `AutoMergeAll`),
    /// đồng thời ghi `_conflict_resolutions` stamp vào `LoroDoc` để tự động đóng modal trên các máy khác.
    pub async fn resolve_conflicts(
        &self,
        topic_id: &TopicId,
        choices: Vec<ConflictResolutionEntry>,
    ) -> anyhow::Result<usize> {
        static RESOLUTION_STAMP_NONCE: AtomicU64 = AtomicU64::new(1);

        let my_id = self.endpoint.id().to_string();
        let (sender, delta_bytes, applied, doc, snapshot_path, wal_frames, save_scheduled) = {
            let rooms = self.active_rooms.read().await;
            let session = rooms
                .get(topic_id)
                .ok_or_else(|| anyhow::anyhow!("room not open: {topic_id:?}"))?;
            let my_role = Self::get_peer_role_from_doc(&session.doc, &my_id);
            if !my_role.can_edit() {
                anyhow::bail!("permission denied: read-only peer cannot resolve conflicts");
            }

            let pending = session.pending_conflicts.read().await.clone();
            if pending.is_empty() {
                return Ok(0);
            }

            let resolved_all = choices
                .iter()
                .any(|c| c.choice == fsd_contract::ConflictResolution::AutoMergeAll);
            let resolved_ids: Vec<String> = if resolved_all {
                pending.iter().map(|c| c.id.clone()).collect()
            } else {
                let choice_ids: HashSet<&str> =
                    choices.iter().map(|c| c.conflict_id.as_str()).collect();
                pending
                    .iter()
                    .filter(|c| choice_ids.contains(c.id.as_str()))
                    .map(|c| c.id.clone())
                    .collect()
            };
            if resolved_ids.is_empty() {
                return Ok(0);
            }

            let resolver_name = session.my_presence.read().await.display_name.clone();
            let resolved_at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let stamp = ConflictResolutionStamp {
                resolved_by: my_id.clone(),
                resolver_name,
                resolved_at,
                nonce: RESOLUTION_STAMP_NONCE.fetch_add(1, Ordering::SeqCst),
                mode: if resolved_all {
                    "auto".to_string()
                } else {
                    "manual".to_string()
                },
            };

            let before_vv = session.doc.oplog_vv();
            let applied = apply_conflict_resolutions(&session.doc, &pending, &choices)?;
            write_conflict_resolution_stamps(&session.doc, &resolved_ids, &stamp)?;
            let delta = session.doc.export(ExportMode::updates(&before_vv))?;

            let mut guard = session.pending_conflicts.write().await;
            if resolved_all {
                guard.clear();
            } else {
                let resolved_set: HashSet<&str> = resolved_ids.iter().map(String::as_str).collect();
                guard.retain(|c| !resolved_set.contains(c.id.as_str()));
            }
            Self::persist_pending_conflicts_sync(&session.snapshot_path, &guard);
            drop(guard);

            (
                session.sender.clone(),
                delta,
                applied,
                session.doc.clone(),
                session.snapshot_path.clone(),
                session.wal_frames.clone(),
                session.save_scheduled.clone(),
            )
        };

        if !delta_bytes.is_empty() {
            Self::persist_wal_or_compact(
                *topic_id,
                &doc,
                &delta_bytes,
                &snapshot_path,
                &wal_frames,
                &save_scheduled,
            )
            .await;
            sender
                .broadcast(encode_raw(MSG_DELTA, &delta_bytes))
                .await?;
        }
        Ok(applied)
    }

    /// Lên lịch tự động compact WAL sang snapshot chính sau 3 giây khi chưa chạm ngưỡng.
    fn schedule_auto_save(
        topic_id: TopicId,
        doc: LoroDoc,
        snapshot_path: PathBuf,
        save_scheduled: Arc<AtomicBool>,
        wal_frames: Arc<AtomicUsize>,
    ) {
        if save_scheduled
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            if !save_scheduled.swap(false, Ordering::SeqCst) {
                return;
            }
            match save_doc_to_disk(&doc, &snapshot_path).await {
                Ok(_) => {
                    wal_frames.store(0, Ordering::SeqCst);
                    log_info(&format!(
                        "[AUTO-SAVE] Đã lưu toàn bộ doc ({topic_id:?}) -> {snapshot_path:?}"
                    ));
                }
                Err(e) => {
                    log_error(&format!("[AUTO-SAVE] Lưu doc ({topic_id:?}) thất bại: {e}"));
                }
            }
        });
    }

    // Commit asset từ staging sang kho lưu trữ local-first theo cơ chế atomic; rollback nếu lỗi
    pub fn commit_staged_assets_atomic(
        package: &ExtractedFsdPackage,
        board_assets_dir: &Path,
    ) -> anyhow::Result<()> {
        let backup_dir = board_assets_dir.with_extension("bak");
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }

        // Sao lưu thư mục asset cũ (nếu có) để khôi phục nếu ghi bản mới thất bại
        let had_existing = board_assets_dir.exists();
        if had_existing {
            std::fs::rename(board_assets_dir, &backup_dir)?;
            if let Some(parent) = board_assets_dir.parent() {
                let _ = sync_dir(parent);
            }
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
            let _ = sync_dir(board_assets_dir);
            if let Some(parent) = board_assets_dir.parent() {
                let _ = sync_dir(parent);
            }
            Ok(())
        })();

        if let Err(err) = swap_result {
            let _ = std::fs::remove_dir_all(board_assets_dir);
            if had_existing {
                let _ = std::fs::rename(&backup_dir, board_assets_dir);
                if let Some(parent) = board_assets_dir.parent() {
                    let _ = sync_dir(parent);
                }
            }
            let _ = std::fs::remove_dir_all(&package.staging_dir);
            return Err(err);
        }

        if backup_dir.exists() {
            let _ = std::fs::remove_dir_all(&backup_dir);
            if let Some(parent) = board_assets_dir.parent() {
                let _ = sync_dir(parent);
            }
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

fn json_values_equal(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(na), JsonValue::Number(nb)) => {
            if let (Some(fa), Some(fb)) = (na.as_f64(), nb.as_f64()) {
                fa == fb
            } else {
                na == nb
            }
        }
        (JsonValue::Array(aa), JsonValue::Array(ab)) => {
            aa.len() == ab.len()
                && aa
                    .iter()
                    .zip(ab.iter())
                    .all(|(x, y)| json_values_equal(x, y))
        }
        (JsonValue::Object(oa), JsonValue::Object(ob)) => {
            oa.len() == ob.len()
                && oa
                    .iter()
                    .all(|(k, va)| ob.get(k).is_some_and(|vb| json_values_equal(va, vb)))
        }
        _ => a == b,
    }
}

fn write_json_diff_to_loro_map(target: &loro::LoroMap, value: &JsonValue) -> anyhow::Result<()> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    for (k, v) in obj {
        if v.is_object() {
            let existing_is_map = matches!(
                target.get(k),
                Some(loro::ValueOrContainer::Container(loro::Container::Map(_)))
            );
            if existing_is_map || target.get(k).is_none() {
                let child = target.ensure_mergeable_map(k)?;
                write_json_diff_to_loro_map(&child, v)?;
                continue;
            }
        }
        let unchanged = target
            .get(k)
            .and_then(|entry| entry.as_value().cloned())
            .and_then(|lv| serde_json::to_value(lv).ok())
            .is_some_and(|existing| json_values_equal(&existing, v));
        if !unchanged {
            target.insert(k, json_to_loro(v.clone()))?;
        }
    }
    Ok(())
}

const SNAPSHOT_PAYLOADS_MAP: &str = "snapshot_payloads";
const SNAPSHOTS_MIGRATED_META_KEY: &str = "snapshotsMigrated";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSnapshotRecord {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub is_auto: bool,
    #[serde(default)]
    pub nodes: Vec<JsonValue>,
}

#[derive(Debug, Clone)]
pub struct RoomTabState {
    pub id: String,
    pub title: String,
    pub order: u32,
    pub nodes: Vec<JsonValue>,
}

#[derive(Debug, Clone)]
pub struct RoomDocumentState {
    pub title: Option<String>,
    pub primary_tab_title: Option<String>,
    pub primary_tab_order: Option<u32>,
    pub document: JsonValue,
    pub tabs: Vec<RoomTabState>,
    pub snapshot_records: Vec<RoomSnapshotRecord>,
    pub snapshots_synced: bool,
}

fn sort_nodes_json(nodes: &mut [JsonValue]) {
    nodes.sort_by(|a, b| {
        let za = a.get("zIndex").and_then(|v| v.as_i64()).unwrap_or(0);
        let zb = b.get("zIndex").and_then(|v| v.as_i64()).unwrap_or(0);
        za.cmp(&zb).then_with(|| {
            let ia = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let ib = b.get("id").and_then(|v| v.as_str()).unwrap_or("");
            ia.cmp(ib)
        })
    });
}

fn write_node_delta_to_map(
    nodes_map: &loro::LoroMap,
    added: &[JsonValue],
    updated: &[JsonValue],
    removed_ids: &[String],
) -> anyhow::Result<()> {
    for id in removed_ids {
        nodes_map.delete(id)?;
    }
    for node in added.iter().chain(updated.iter()) {
        if let Some(id) = node.get("id").and_then(|v| v.as_str()) {
            let node_map = nodes_map.ensure_mergeable_map(id)?;
            write_json_diff_to_loro_map(&node_map, node)?;
        }
    }
    Ok(())
}

fn write_document_delta_to_doc(
    doc: &LoroDoc,
    added: &[JsonValue],
    updated: &[JsonValue],
    removed_ids: &[String],
) -> anyhow::Result<()> {
    let nodes_map = doc.get_map("nodes");
    write_node_delta_to_map(&nodes_map, added, updated, removed_ids)
}

fn write_primary_tab_meta_to_doc(doc: &LoroDoc, title: &str, order: u32) -> anyhow::Result<()> {
    let trimmed = title.trim();
    let meta_map = doc.get_map("meta");
    if !trimmed.is_empty() {
        let current = meta_map.get("primaryTabTitle").and_then(|v| {
            v.as_value()
                .and_then(|lv| lv.as_string())
                .map(|s| s.as_str().to_string())
        });
        if current.as_deref() != Some(trimmed) {
            meta_map.insert("primaryTabTitle", trimmed)?;
        }
    }
    let current_order = meta_map
        .get("primaryTabOrder")
        .and_then(|v| v.as_value().and_then(|lv| lv.as_i64()).copied());
    if current_order != Some(order as i64) {
        meta_map.insert("primaryTabOrder", order as i64)?;
    }
    Ok(())
}

fn write_tab_meta_to_doc(
    doc: &LoroDoc,
    tab_id: &str,
    title: &str,
    order: u32,
) -> anyhow::Result<()> {
    let tabs_map = doc.get_map("tabs");
    let tab_map = tabs_map.ensure_mergeable_map(tab_id)?;
    let trimmed = title.trim();
    let effective_title = if trimmed.is_empty() { "Trang" } else { trimmed };
    let current_id = tab_map.get("id").and_then(|v| {
        v.as_value()
            .and_then(|lv| lv.as_string())
            .map(|s| s.as_str().to_string())
    });
    if current_id.as_deref() != Some(tab_id) {
        tab_map.insert("id", tab_id)?;
    }
    let current_title = tab_map.get("title").and_then(|v| {
        v.as_value()
            .and_then(|lv| lv.as_string())
            .map(|s| s.as_str().to_string())
    });
    if current_title.as_deref() != Some(effective_title) {
        tab_map.insert("title", effective_title)?;
    }
    let current_order = tab_map
        .get("order")
        .and_then(|v| v.as_value().and_then(|lv| lv.as_i64()).copied());
    if current_order != Some(order as i64) {
        tab_map.insert("order", order as i64)?;
    }
    let _ = tab_map.ensure_mergeable_map("nodes")?;
    Ok(())
}

fn write_tab_delta_to_doc(
    doc: &LoroDoc,
    tab_id: &str,
    added: &[JsonValue],
    updated: &[JsonValue],
    removed_ids: &[String],
) -> anyhow::Result<()> {
    let tabs_map = doc.get_map("tabs");
    let tab_map = tabs_map.ensure_mergeable_map(tab_id)?;
    let current_id = tab_map.get("id").and_then(|v| {
        v.as_value()
            .and_then(|lv| lv.as_string())
            .map(|s| s.as_str().to_string())
    });
    if current_id.as_deref() != Some(tab_id) {
        tab_map.insert("id", tab_id)?;
    }
    let nodes_map = tab_map.ensure_mergeable_map("nodes")?;
    write_node_delta_to_map(&nodes_map, added, updated, removed_ids)
}

fn delete_tab_from_doc(doc: &LoroDoc, tab_id: &str) -> anyhow::Result<()> {
    doc.get_map("tabs").delete(tab_id)?;
    let orphan_ids: Vec<String> = read_snapshot_records_from_doc(doc)
        .into_iter()
        .filter(|rec| rec.tab_id.as_deref() == Some(tab_id))
        .map(|rec| rec.id)
        .collect();
    if !orphan_ids.is_empty() {
        let payloads_map = doc.get_map(SNAPSHOT_PAYLOADS_MAP);
        for id in orphan_ids {
            let _ = payloads_map.delete(&id);
        }
    }
    Ok(())
}

fn read_tabs_from_doc(doc: &LoroDoc) -> Vec<RoomTabState> {
    let tabs_deep = doc.get_map("tabs").get_deep_value();
    let mut tabs = Vec::new();
    if let Ok(JsonValue::Object(map)) = serde_json::to_value(tabs_deep) {
        for (key_id, val) in map {
            let Some(obj) = val.as_object() else {
                continue;
            };
            let id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(key_id);
            let title = obj
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Trang".to_string());
            let order = obj
                .get("order")
                .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
                .unwrap_or(0) as u32;
            let mut nodes = Vec::new();
            if let Some(JsonValue::Object(nodes_obj)) = obj.get("nodes") {
                for (_node_id, node_val) in nodes_obj {
                    if node_val.is_object() {
                        nodes.push(node_val.clone());
                    }
                }
            }
            sort_nodes_json(&mut nodes);
            tabs.push(RoomTabState {
                id,
                title,
                order,
                nodes,
            });
        }
    }
    tabs.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    tabs
}

fn read_document_state_from_doc(doc: &LoroDoc) -> RoomDocumentState {
    let meta_map = doc.get_map("meta");
    let title = meta_map
        .get("title")
        .and_then(|v| {
            v.as_value()
                .and_then(|lv| lv.as_string())
                .map(|s| s.as_str().trim().to_string())
        })
        .filter(|s| !s.is_empty());
    let primary_tab_title = meta_map
        .get("primaryTabTitle")
        .and_then(|v| {
            v.as_value()
                .and_then(|lv| lv.as_string())
                .map(|s| s.as_str().trim().to_string())
        })
        .filter(|s| !s.is_empty());
    let primary_tab_order = meta_map
        .get("primaryTabOrder")
        .and_then(|v| v.as_value().and_then(|lv| lv.as_i64()).copied())
        .map(|o| o.max(0) as u32);
    let tabs = read_tabs_from_doc(doc);
    let snapshots_migrated = meta_map
        .get(SNAPSHOTS_MIGRATED_META_KEY)
        .and_then(|v| v.as_value().and_then(|lv| lv.as_bool().copied()))
        .unwrap_or(false);
    let snapshot_records = read_snapshot_records_from_doc(doc);
    let snapshots_synced = snapshots_migrated || !snapshot_records.is_empty();

    let nodes_deep = doc.get_map("nodes").get_deep_value();
    let mut nodes: Vec<JsonValue> = Vec::new();
    if let Ok(JsonValue::Object(map)) = serde_json::to_value(nodes_deep) {
        for (_id, val) in map {
            if val.is_object() {
                nodes.push(val);
            }
        }
    }
    // Hỗ trợ fallback nếu còn room cũ ghi toàn bộ vào document.payload
    if nodes.is_empty() {
        let doc_deep = doc.get_map("document").get_deep_value();
        if let Ok(val) = serde_json::to_value(doc_deep)
            && let Some(payload) = val.get("payload")
        {
            return RoomDocumentState {
                title,
                primary_tab_title,
                primary_tab_order,
                document: payload.clone(),
                tabs,
                snapshot_records,
                snapshots_synced,
            };
        }
    }

    sort_nodes_json(&mut nodes);

    let snaps_deep = doc.get_map("snapshots").get_deep_value();
    let mut snapshots: Vec<JsonValue> = Vec::new();
    if let Ok(JsonValue::Object(map)) = serde_json::to_value(snaps_deep) {
        for (_id, val) in map {
            if val.is_object() {
                snapshots.push(val);
            }
        }
    }

    RoomDocumentState {
        title,
        primary_tab_title,
        primary_tab_order,
        document: serde_json::json!({
            "nodes": nodes,
            "snapshots": snapshots,
        }),
        tabs,
        snapshot_records,
        snapshots_synced,
    }
}

fn read_snapshot_records_from_doc(doc: &LoroDoc) -> Vec<RoomSnapshotRecord> {
    let deep = doc.get_map(SNAPSHOT_PAYLOADS_MAP).get_deep_value();
    let mut records = Vec::new();
    if let Ok(JsonValue::Object(map)) = serde_json::to_value(deep) {
        for (key, val) in map {
            let parsed = match val {
                JsonValue::String(raw) => serde_json::from_str::<RoomSnapshotRecord>(&raw).ok(),
                other => serde_json::from_value::<RoomSnapshotRecord>(other).ok(),
            };
            if let Some(mut rec) = parsed {
                if rec.id.trim().is_empty() {
                    rec.id = key;
                }
                records.push(rec);
            }
        }
    }
    records.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    records
}

#[cfg(test)]
mod crdt_sync_tests {
    use super::*;

    fn node_json(id: &str, kind: &str, x: f64, text: Option<&str>, z_index: i64) -> JsonValue {
        serde_json::json!({
            "id": id,
            "kind": kind,
            "x": x,
            "y": 100.0,
            "width": 160.0,
            "height": 90.0,
            "rotation": 0.0,
            "zIndex": z_index,
            "style": {
                "fill": "#FFFFFF",
                "stroke": "#18181B",
                "strokeWidth": 1.0,
                "borderRadius": 0.0,
                "fontSize": 14.0,
                "opacity": 1.0
            },
            "locked": false,
            "visible": true,
            "groupId": null,
            "name": id,
            "text": text,
            "assetRef": null
        })
    }

    #[test]
    fn crdt_concurrent_node_and_title_edits_converge_without_overwrite() {
        let owner = LoroDoc::new();
        owner.get_map("meta").insert("title", "Untitled").unwrap();
        let rect_initial = node_json("rect-1", "rect", 50.0, Some(""), 0);
        write_document_delta_to_doc(&owner, &[rect_initial], &[], &[]).unwrap();
        owner.commit();

        let guest = LoroDoc::new();
        guest
            .import(&owner.export(ExportMode::snapshot()).unwrap())
            .unwrap();
        let guest_state = read_document_state_from_doc(&guest);
        assert_eq!(guest_state.title.as_deref(), Some("Untitled"));

        // Owner di chuyển rect-1 và thêm btn-1 đồng thời với Guest sửa text của rect-1 và thêm frame-1
        let owner_vv = owner.oplog_vv();
        let rect_moved = node_json("rect-1", "rect", 220.0, Some(""), 0);
        let button = node_json("btn-1", "button", 300.0, Some("Button"), 1);
        write_document_delta_to_doc(&owner, &[button], &[rect_moved], &[]).unwrap();
        owner.commit();
        let owner_delta = owner.export(ExportMode::updates(&owner_vv)).unwrap();

        let guest_vv = guest.oplog_vv();
        let rect_hello = node_json("rect-1", "rect", 50.0, Some("hello"), 0);
        let frame = node_json("frame-1", "frame", 400.0, None, 2);
        write_document_delta_to_doc(&guest, &[frame], &[rect_hello], &[]).unwrap();
        guest.commit();
        let guest_delta = guest.export(ExportMode::updates(&guest_vv)).unwrap();

        owner.import(&guest_delta).unwrap();
        guest.import(&owner_delta).unwrap();

        for doc in [&owner, &guest] {
            let room_state = read_document_state_from_doc(doc);
            assert_eq!(room_state.title.as_deref(), Some("Untitled"));
            let nodes = room_state.document["nodes"].as_array().unwrap();
            assert_eq!(nodes.len(), 3);
            let rect = nodes.iter().find(|n| n["id"] == "rect-1").unwrap();
            assert_eq!(rect["x"].as_f64(), Some(220.0));
            assert_eq!(rect["text"].as_str(), Some("hello"));
            assert!(nodes.iter().any(|n| n["id"] == "btn-1"));
            assert!(nodes.iter().any(|n| n["id"] == "frame-1"));
        }

        // Xóa btn-1 trên Guest cũng đồng bộ sang Owner
        let del_vv = guest.oplog_vv();
        write_document_delta_to_doc(&guest, &[], &[], &["btn-1".to_string()]).unwrap();
        guest.commit();
        owner
            .import(&guest.export(ExportMode::updates(&del_vv)).unwrap())
            .unwrap();
        let after_del = read_document_state_from_doc(&owner);
        assert_eq!(after_del.document["nodes"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn crdt_concurrent_tab_create_rename_edit_and_delete_converge() {
        let owner = LoroDoc::new();
        owner.get_map("meta").insert("title", "TeamDoc").unwrap();
        write_primary_tab_meta_to_doc(&owner, "Trang 1", 0).unwrap();
        write_tab_meta_to_doc(&owner, "tab-a", "Trang 2", 1).unwrap();
        write_tab_delta_to_doc(
            &owner,
            "tab-a",
            &[node_json("n-1", "rect", 10.0, Some("old"), 0)],
            &[],
            &[],
        )
        .unwrap();
        owner.commit();

        let guest = LoroDoc::new();
        guest
            .import(&owner.export(ExportMode::snapshot()).unwrap())
            .unwrap();

        // Owner đổi tên tab gốc và tab-a đồng thời với Guest tạo tab-b và sửa node trong tab-a
        let owner_vv = owner.oplog_vv();
        write_primary_tab_meta_to_doc(&owner, "Tổng quan", 0).unwrap();
        write_tab_meta_to_doc(&owner, "tab-a", "Sơ đồ luồng", 1).unwrap();
        owner.commit();
        let owner_delta = owner.export(ExportMode::updates(&owner_vv)).unwrap();

        let guest_vv = guest.oplog_vv();
        write_tab_meta_to_doc(&guest, "tab-b", "Trang 3", 2).unwrap();
        write_tab_delta_to_doc(
            &guest,
            "tab-a",
            &[],
            &[node_json("n-1", "rect", 99.0, Some("updated"), 0)],
            &[],
        )
        .unwrap();
        guest.commit();
        let guest_delta = guest.export(ExportMode::updates(&guest_vv)).unwrap();

        owner.import(&guest_delta).unwrap();
        guest.import(&owner_delta).unwrap();

        for doc in [&owner, &guest] {
            let state = read_document_state_from_doc(doc);
            assert_eq!(state.primary_tab_title.as_deref(), Some("Tổng quan"));
            assert_eq!(state.tabs.len(), 2);
            assert_eq!(state.tabs[0].id, "tab-a");
            assert_eq!(state.tabs[0].title, "Sơ đồ luồng");
            assert_eq!(state.tabs[0].nodes.len(), 1);
            assert_eq!(state.tabs[0].nodes[0]["x"].as_f64(), Some(99.0));
            assert_eq!(state.tabs[0].nodes[0]["text"].as_str(), Some("updated"));
            assert_eq!(state.tabs[1].id, "tab-b");
            assert_eq!(state.tabs[1].title, "Trang 3");
        }

        // Xóa tab-a trên Owner đồng bộ sang Guest, giữ nguyên tab-b
        let del_vv = owner.oplog_vv();
        delete_tab_from_doc(&owner, "tab-a").unwrap();
        owner.commit();
        guest
            .import(&owner.export(ExportMode::updates(&del_vv)).unwrap())
            .unwrap();
        let after_del = read_document_state_from_doc(&guest);
        assert_eq!(after_del.tabs.len(), 1);
        assert_eq!(after_del.tabs[0].id, "tab-b");
    }

    #[tokio::test]
    async fn room_restart_preserves_owner_and_guest_roles_with_persistent_key() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-dra45-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let host_dir = base_dir.join("host");
        let guest_dir = base_dir.join("guest");

        let host_key = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        let host_key_reloaded = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        assert_eq!(host_key, host_key_reloaded);

        let guest_key = FSDCore::load_or_create_secret_key(&guest_dir).unwrap();

        let core_host_1 = FSDCore::init(Some(host_key), host_dir.clone())
            .await
            .unwrap();
        let host_id_1 = core_host_1.endpoint.id().to_string();
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let topic_id = core_host_1
            .create_room(
                PeerPresence {
                    peer_id: host_id_1.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                tx1,
            )
            .await
            .unwrap();
        let invite_code = core_host_1.create_invite_code(&topic_id).await.unwrap();

        let guest_id = iroh::SecretKey::from_bytes(&guest_key).public().to_string();
        core_host_1
            .set_peer_role(&topic_id, &guest_id, RoomRole::Editor)
            .await
            .unwrap();

        // Tắt app đột ngột mà không gọi close_room (không sleep 3s)
        core_host_1.shutdown().await;
        drop(core_host_1);

        // Tái hiện lỗi cũ: khởi động lại với secret_key_bytes = None -> mất quyền Owner
        let core_ephemeral = FSDCore::init(None, host_dir.clone()).await.unwrap();
        let (tx_eph, _rx_eph) = mpsc::unbounded_channel();
        core_ephemeral
            .reopen_room(
                topic_id,
                Some(&invite_code),
                std::slice::from_ref(&guest_id),
                PeerPresence {
                    peer_id: core_ephemeral.endpoint.id().to_string(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                tx_eph,
            )
            .await
            .unwrap();
        assert_eq!(
            core_ephemeral.get_my_role(&topic_id).await,
            RoomRole::ReadOnly
        );
        assert!(core_ephemeral.create_invite_code(&topic_id).await.is_err());
        assert!(
            core_ephemeral
                .set_peer_role(&topic_id, &guest_id, RoomRole::ReadOnly)
                .await
                .is_err()
        );
        core_ephemeral.shutdown().await;
        drop(core_ephemeral);

        // Với bản sửa (dùng secret key đã lưu): Host giữ nguyên Owner, invite code & quyền của Guest
        let core_host_2 = FSDCore::init(Some(host_key_reloaded), host_dir.clone())
            .await
            .unwrap();
        assert_eq!(core_host_2.endpoint.id().to_string(), host_id_1);
        let (tx2, _rx2) = mpsc::unbounded_channel();
        core_host_2
            .reopen_room(
                topic_id,
                Some(&invite_code),
                std::slice::from_ref(&guest_id),
                PeerPresence {
                    peer_id: host_id_1.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                tx2,
            )
            .await
            .unwrap();

        assert_eq!(core_host_2.get_my_role(&topic_id).await, RoomRole::Owner);
        assert_eq!(
            core_host_2.get_peer_role(&topic_id, &guest_id).await,
            RoomRole::Editor
        );
        let all_roles = core_host_2.get_all_peer_roles(&topic_id).await;
        assert_eq!(all_roles.get(&host_id_1), Some(&RoomRole::Owner));
        assert_eq!(all_roles.get(&guest_id), Some(&RoomRole::Editor));
        assert_eq!(
            core_host_2.create_invite_code(&topic_id).await.unwrap(),
            invite_code
        );
        core_host_2.shutdown().await;

        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test]
    async fn host_restart_resyncs_new_edits_and_presence_to_guest() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-dra47-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let host_dir = base_dir.join("host");
        let guest_dir = base_dir.join("guest");

        let host_key = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        let guest_key = FSDCore::load_or_create_secret_key(&guest_dir).unwrap();

        let core_host_1 = FSDCore::init(Some(host_key), host_dir.clone())
            .await
            .unwrap();
        let core_guest = FSDCore::init(Some(guest_key), guest_dir.clone())
            .await
            .unwrap();

        let host_id = core_host_1.endpoint.id().to_string();
        let guest_id = core_guest.endpoint.id().to_string();

        let (host_tx_1, _host_rx_1) = mpsc::unbounded_channel();
        let topic_id = core_host_1
            .create_room(
                PeerPresence {
                    peer_id: host_id.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                host_tx_1,
            )
            .await
            .unwrap();
        let invite_code = core_host_1.create_invite_code(&topic_id).await.unwrap();

        core_host_1
            .apply_document_delta(
                &topic_id,
                vec![node_json("n1", "rect", 10.0, Some("A"), 0)],
                vec![],
                vec![],
            )
            .await
            .unwrap();

        let (guest_tx, mut guest_rx) = mpsc::unbounded_channel();
        core_guest
            .join_room_by_invite(
                &invite_code,
                None,
                PeerPresence {
                    peer_id: guest_id.clone(),
                    display_name: "Guest".to_string(),
                    color: "#10b981".to_string(),
                    in_editor: true,
                },
                guest_tx,
            )
            .await
            .unwrap();

        // Chờ Guest nhận được node n1 ban đầu
        let got_n1 = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Some(state) = core_guest.get_document_state(&topic_id).await {
                    let has_n1 = state
                        .document
                        .get("nodes")
                        .and_then(|v| v.as_array())
                        .is_some_and(|arr| {
                            arr.iter()
                                .any(|n| n.get("id").and_then(|v| v.as_str()) == Some("n1"))
                        });
                    if has_n1 {
                        return true;
                    }
                }
                if guest_rx.recv().await.is_none() {
                    return false;
                }
            }
        })
        .await
        .unwrap_or(false);
        assert!(got_n1, "guest did not receive initial node n1");

        // Host thoát app và mở lại với cùng secret.key
        core_host_1.shutdown().await;
        drop(core_host_1);
        while guest_rx.try_recv().is_ok() {}

        let host_key_reloaded = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        let core_host_2 = FSDCore::init(Some(host_key_reloaded), host_dir.clone())
            .await
            .unwrap();
        let (host_tx_2, _host_rx_2) = mpsc::unbounded_channel();
        core_host_2
            .reopen_room(
                topic_id,
                Some(&invite_code),
                std::slice::from_ref(&guest_id),
                PeerPresence {
                    peer_id: host_id.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                host_tx_2,
            )
            .await
            .unwrap();

        // Host vẽ thêm n2 ngay sau khi mở lại file
        core_host_2
            .apply_document_delta(
                &topic_id,
                vec![node_json("n2", "rect", 120.0, Some("B"), 1)],
                vec![],
                vec![],
            )
            .await
            .unwrap();

        // Guest phải nhận được n2 và thấy presence "Host" sau khi Host kết nối lại
        let (got_n2, got_host_presence) = tokio::time::timeout(Duration::from_secs(20), async {
            let mut has_n2 = false;
            let mut has_presence = false;
            loop {
                if let Some(state) = core_guest.get_document_state(&topic_id).await {
                    has_n2 = state
                        .document
                        .get("nodes")
                        .and_then(|v| v.as_array())
                        .is_some_and(|arr| {
                            arr.iter()
                                .any(|n| n.get("id").and_then(|v| v.as_str()) == Some("n2"))
                        });
                }
                if has_n2 && has_presence {
                    return (true, true);
                }
                match guest_rx.recv().await {
                    Some(CoreEvent::PresenceUpdated { presence, .. })
                        if presence.peer_id == host_id && presence.display_name == "Host" =>
                    {
                        has_presence = true;
                    }
                    Some(_) => {}
                    None => return (has_n2, has_presence),
                }
            }
        })
        .await
        .unwrap_or((false, false));

        core_host_2.shutdown().await;
        core_guest.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);

        assert!(got_n2, "guest did not receive n2 after host restart");
        assert!(
            got_host_presence,
            "guest did not receive Host presence after host restart"
        );
    }

    #[tokio::test]
    async fn delete_room_and_prune_orphan_snapshots_clean_disk() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-prune-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let key = FSDCore::load_or_create_secret_key(&base_dir).unwrap();
        let core = FSDCore::init(Some(key), base_dir.clone()).await.unwrap();
        let my_id = core.endpoint.id().to_string();

        let (tx1, _rx1) = mpsc::unbounded_channel();
        let topic_deleted = core
            .create_room(
                PeerPresence {
                    peer_id: my_id.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                tx1,
            )
            .await
            .unwrap();
        let deleted_path = base_dir.join("rooms").join(format!("{topic_deleted}.fsd"));
        assert!(deleted_path.exists());

        // Tạo 1 file .fsd và 1 file .loro.tmp mồ côi, plus 1 file không phải hex để đảm bảo không bị xóa nhầm
        let orphan_hex = "aa".repeat(32);
        let keep_hex = "bb".repeat(32);
        let orphan_path = base_dir.join("rooms").join(format!("{orphan_hex}.fsd"));
        let orphan_tmp = base_dir
            .join("rooms")
            .join(format!("{orphan_hex}.loro.tmp"));
        let keep_path = base_dir.join("rooms").join(format!("{keep_hex}.fsd"));
        let non_hex_path = base_dir.join("rooms").join("notes.fsd");
        std::fs::write(&orphan_path, b"stale").unwrap();
        std::fs::write(&orphan_tmp, b"tmp").unwrap();
        std::fs::write(&keep_path, b"keep").unwrap();
        std::fs::write(&non_hex_path, b"ignore").unwrap();

        core.delete_room(&topic_deleted).await;
        assert!(!deleted_path.exists(), "delete_room must remove snapshot");

        let mut keep = HashSet::new();
        keep.insert(keep_hex);
        let pruned = core.prune_orphan_room_snapshots(&keep).await;
        assert_eq!(pruned, 2);
        assert!(!orphan_path.exists());
        assert!(!orphan_tmp.exists());
        assert!(keep_path.exists());
        assert!(non_hex_path.exists());

        core.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn presence_in_editor_serde_defaults_for_legacy_packets() {
        let legacy: PeerPresence = serde_json::from_str(
            r##"{"peer_id":"peer-1","display_name":"Test","color":"#18181b"}"##,
        )
        .unwrap();
        assert!(legacy.in_editor);

        let bg = PeerPresence {
            peer_id: "peer-1".to_string(),
            display_name: "Test".to_string(),
            color: "#18181b".to_string(),
            in_editor: false,
        };
        let encoded = crate::core::protocol::encode_presence(&bg).unwrap();
        match decode_packet(&encoded).unwrap() {
            Packet::Presence(decoded) => {
                assert!(!decoded.presence.in_editor);
                assert!(decoded.sig.is_none());
            }
            _ => panic!("expected Presence packet"),
        }
    }

    #[test]
    fn signed_presence_and_cursor_verify_author_and_reject_tampering() {
        let topic_id = TopicId::from_bytes([7u8; 32]);
        let other_topic = TopicId::from_bytes([8u8; 32]);
        let alice_key = SecretKey::from_bytes(&[1u8; 32]);
        let bob_key = SecretKey::from_bytes(&[2u8; 32]);
        let alice_id = alice_key.public();
        let bob_id = bob_key.public();

        let presence = PeerPresence {
            peer_id: alice_id.to_string(),
            display_name: "Alice".to_string(),
            color: "#18181b".to_string(),
            in_editor: true,
        };
        let encoded = encode_signed_presence(&topic_id, &alice_key, &presence).unwrap();
        let decoded = match decode_packet(&encoded).unwrap() {
            Packet::Presence(d) => d,
            _ => panic!("expected Presence packet"),
        };
        // Xác thực đúng tác giả Alice dù gói đi qua relay
        assert_eq!(decoded.verify_author(&topic_id).unwrap(), Some(alice_id));
        // Khác topic_id phải từ chối
        assert!(decoded.verify_author(&other_topic).is_err());

        // Gói Presence kế tiếp phải có seq tăng dần để chống replay/đảo thứ tự
        let encoded_next = encode_signed_presence(&topic_id, &alice_key, &presence).unwrap();
        let decoded_next = match decode_packet(&encoded_next).unwrap() {
            Packet::Presence(d) => d,
            _ => panic!("expected Presence packet"),
        };
        assert!(decoded_next.parsed_seq() > decoded.parsed_seq());

        // Giả mạo tên hoặc peer_id phải bị từ chối
        let mut tampered_name = decoded.clone();
        tampered_name.presence.display_name = "Mallory".to_string();
        assert!(tampered_name.verify_author(&topic_id).is_err());

        let mut tampered_peer = decoded.clone();
        tampered_peer.presence.peer_id = bob_id.to_string();
        assert!(tampered_peer.verify_author(&topic_id).is_err());

        // Gói Cursor có chữ ký xác thực đúng tác giả và chống giả mạo
        let cursor = CursorUpdate {
            peer_id: bob_id.to_string(),
            x: 120.5,
            y: -0.0,
            sheet_id: Some("sheet-1".to_string()),
            is_ai: None,
            peer_name: None,
            selected_ids: vec!["n1".to_string()],
            seq: 1,
        };
        let encoded_cursor = encode_signed_cursor(&topic_id, &bob_key, &cursor).unwrap();
        let decoded_cursor = match decode_packet(&encoded_cursor).unwrap() {
            Packet::Cursor(d) => d,
            _ => panic!("expected Cursor packet"),
        };
        assert_eq!(decoded_cursor.verify_author(&topic_id).unwrap(), Some(bob_id));
        assert!(decoded_cursor.verify_author(&other_topic).is_err());
        let mut tampered_cursor_seq = decoded_cursor.clone();
        tampered_cursor_seq.cursor.seq = 999;
        assert!(tampered_cursor_seq.verify_author(&topic_id).is_err());

        // Gói RoomClosed bắt buộc chữ ký hợp lệ và khớp topic_id
        let encoded_closed = encode_signed_room_closed(
            &topic_id,
            &alice_key,
            &alice_id.to_string(),
            Some("Chủ phòng đã đóng phòng."),
        )
        .unwrap();
        let decoded_closed = match decode_packet(&encoded_closed).unwrap() {
            Packet::RoomClosed(d) => d,
            _ => panic!("expected RoomClosed packet"),
        };
        assert_eq!(decoded_closed.verify_owner(&topic_id).unwrap(), alice_id);
        assert!(decoded_closed.verify_owner(&other_topic).is_err());
        let mut tampered_closed = decoded_closed.clone();
        tampered_closed.reason = Some("Fake".to_string());
        assert!(tampered_closed.verify_owner(&topic_id).is_err());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn owner_broadcast_room_closed_notifies_guest_and_blocks_guest_forgery() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!("fsd-room-closed-{nanos}"));
        let owner = FSDCore::init(None, base_dir.join("owner")).await.unwrap();
        let guest = FSDCore::init(None, base_dir.join("guest")).await.unwrap();

        let (owner_tx, _owner_rx) = mpsc::unbounded_channel::<CoreEvent>();
        let topic_id = owner
            .create_room(
                PeerPresence {
                    peer_id: owner.endpoint.id().to_string(),
                    display_name: "Owner".to_string(),
                    color: "#18181b".to_string(),
                    in_editor: true,
                },
                owner_tx,
            )
            .await
            .unwrap();
        let invite = owner.create_invite_code(&topic_id).await.unwrap();

        let (guest_tx, mut guest_rx) = mpsc::unbounded_channel::<CoreEvent>();
        guest
            .join_room_by_invite(
                &invite,
                None,
                PeerPresence {
                    peer_id: guest.endpoint.id().to_string(),
                    display_name: "Guest".to_string(),
                    color: "#047857".to_string(),
                    in_editor: true,
                },
                guest_tx,
            )
            .await
            .unwrap();

        // Đợi guest đồng bộ xong bảng permissions (biết ai là Owner)
        let owner_id = owner.endpoint.id().to_string();
        let sync_deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        while tokio::time::Instant::now() < sync_deadline {
            if guest.get_peer_role(&topic_id, &owner_id).await == RoomRole::Owner {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(
            guest.get_peer_role(&topic_id, &owner_id).await,
            RoomRole::Owner
        );

        // Khách không được phép phát tín hiệu đóng phòng
        assert!(guest.broadcast_room_closed(&topic_id, None).await.is_err());

        // Chủ phòng đóng phòng -> khách nhận được CoreEvent::RoomClosed
        owner
            .broadcast_room_closed(&topic_id, Some("Chủ phòng đã đóng phòng.".to_string()))
            .await
            .unwrap();

        let mut received_reason: Option<Option<String>> = None;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_millis(200), guest_rx.recv()).await {
                Ok(Some(CoreEvent::RoomClosed {
                    topic_id: ev_topic,
                    reason,
                })) if ev_topic == topic_id => {
                    received_reason = Some(reason);
                    break;
                }
                Ok(Some(_)) => {}
                _ => {}
            }
        }
        assert_eq!(
            received_reason,
            Some(Some("Chủ phòng đã đóng phòng.".to_string()))
        );

        owner.shutdown().await;
        guest.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn three_peer_star_mesh_preserves_distinct_member_names_without_relay_overwrite() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!("fsd-3peer-names-{nanos}"));
        let owner = FSDCore::init(None, base_dir.join("owner")).await.unwrap();
        let guest_b = FSDCore::init(None, base_dir.join("guest-b")).await.unwrap();
        let guest_c = FSDCore::init(None, base_dir.join("guest-c")).await.unwrap();

        let owner_id = owner.endpoint.id().to_string();
        let b_id = guest_b.endpoint.id().to_string();
        let c_id = guest_c.endpoint.id().to_string();

        let expected: HashMap<String, &str> = HashMap::from([
            (owner_id.clone(), "Alice"),
            (b_id.clone(), "Bob"),
            (c_id.clone(), "Charlie"),
        ]);

        let (owner_tx, mut owner_rx) = mpsc::unbounded_channel::<CoreEvent>();
        let topic_id = owner
            .create_room(
                PeerPresence {
                    peer_id: owner_id.clone(),
                    display_name: "Alice".to_string(),
                    color: "#18181b".to_string(),
                    in_editor: true,
                },
                owner_tx,
            )
            .await
            .unwrap();
        let invite = owner.create_invite_code(&topic_id).await.unwrap();

        let (b_tx, mut b_rx) = mpsc::unbounded_channel::<CoreEvent>();
        guest_b
            .join_room_by_invite(
                &invite,
                None,
                PeerPresence {
                    peer_id: b_id.clone(),
                    display_name: "Bob".to_string(),
                    color: "#047857".to_string(),
                    in_editor: true,
                },
                b_tx,
            )
            .await
            .unwrap();

        let (c_tx, mut c_rx) = mpsc::unbounded_channel::<CoreEvent>();
        guest_c
            .join_room_by_invite(
                &invite,
                None,
                PeerPresence {
                    peer_id: c_id.clone(),
                    display_name: "Charlie".to_string(),
                    color: "#7c3aed".to_string(),
                    in_editor: true,
                },
                c_tx,
            )
            .await
            .unwrap();

        // Thu thập Presence trên cả 3 node, đảm bảo không bao giờ bị ghi đè nhầm tên qua relay
        let mut owner_seen: HashMap<String, String> = HashMap::new();
        let mut b_seen: HashMap<String, String> = HashMap::new();
        let mut c_seen: HashMap<String, String> = HashMap::new();
        let mut re_sent = false;

        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        while tokio::time::Instant::now() < deadline {
            if owner_seen.len() == 2 && b_seen.len() == 2 && c_seen.len() == 2 {
                break;
            }
            if !re_sent && owner_seen.len() == 2 {
                // Chủ động phát lại Presence từ B và C để buộc relay qua Owner A
                let _ = guest_b
                    .set_presence_in_editor(&topic_id, true, Some("Bob"))
                    .await;
                let _ = guest_c
                    .set_presence_in_editor(&topic_id, true, Some("Charlie"))
                    .await;
                re_sent = true;
            }
            tokio::select! {
                Some(ev) = owner_rx.recv() => {
                    if let CoreEvent::PresenceUpdated { presence, .. } = ev {
                        assert_ne!(presence.peer_id, owner_id, "owner must not receive own presence");
                        assert_eq!(
                            expected.get(&presence.peer_id).copied(),
                            Some(presence.display_name.as_str()),
                            "owner received mismatched peer name for {}: {}",
                            presence.peer_id,
                            presence.display_name
                        );
                        owner_seen.insert(presence.peer_id, presence.display_name);
                    }
                }
                Some(ev) = b_rx.recv() => {
                    if let CoreEvent::PresenceUpdated { presence, .. } = ev {
                        assert_ne!(presence.peer_id, b_id, "guest B must not receive own presence");
                        assert_eq!(
                            expected.get(&presence.peer_id).copied(),
                            Some(presence.display_name.as_str()),
                            "guest B received mismatched peer name for {}: {}",
                            presence.peer_id,
                            presence.display_name
                        );
                        b_seen.insert(presence.peer_id, presence.display_name);
                    }
                }
                Some(ev) = c_rx.recv() => {
                    if let CoreEvent::PresenceUpdated { presence, .. } = ev {
                        assert_ne!(presence.peer_id, c_id, "guest C must not receive own presence");
                        assert_eq!(
                            expected.get(&presence.peer_id).copied(),
                            Some(presence.display_name.as_str()),
                            "guest C received mismatched peer name for {}: {}",
                            presence.peer_id,
                            presence.display_name
                        );
                        c_seen.insert(presence.peer_id, presence.display_name);
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }

        assert_eq!(owner_seen.get(&b_id).map(String::as_str), Some("Bob"));
        assert_eq!(owner_seen.get(&c_id).map(String::as_str), Some("Charlie"));
        assert_eq!(b_seen.get(&owner_id).map(String::as_str), Some("Alice"));
        assert_eq!(b_seen.get(&c_id).map(String::as_str), Some("Charlie"));
        assert_eq!(c_seen.get(&owner_id).map(String::as_str), Some("Alice"));
        assert_eq!(c_seen.get(&b_id).map(String::as_str), Some("Bob"));

        owner.shutdown().await;
        guest_b.shutdown().await;
        guest_c.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test]
    async fn large_doc_over_4kb_syncs_via_gossip() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-large-sync-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let host_dir = base_dir.join("host");
        let guest_dir = base_dir.join("guest");

        let host_key = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        let guest_key = FSDCore::load_or_create_secret_key(&guest_dir).unwrap();
        let core_host = FSDCore::init(Some(host_key), host_dir).await.unwrap();
        let core_guest = FSDCore::init(Some(guest_key), guest_dir).await.unwrap();

        let host_id = core_host.endpoint.id().to_string();
        let guest_id = core_guest.endpoint.id().to_string();

        let (host_tx, _host_rx) = mpsc::unbounded_channel();
        let topic_id = core_host
            .create_room(
                PeerPresence {
                    peer_id: host_id,
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                host_tx,
            )
            .await
            .unwrap();
        let invite_code = core_host.create_invite_code(&topic_id).await.unwrap();

        let padding = "noi dung kiem thu lon hon gioi han 4kb mac dinh cua iroh gossip ".repeat(4);
        let nodes: Vec<serde_json::Value> = (0..40)
            .map(|i| {
                node_json(
                    &format!("big-{i}"),
                    "text",
                    i as f64 * 12.0,
                    Some(&format!("#{i}: {padding}")),
                    i,
                )
            })
            .collect();
        core_host
            .apply_document_delta(&topic_id, nodes, vec![], vec![])
            .await
            .unwrap();

        let snapshot_len = {
            let rooms = core_host.active_rooms.read().await;
            rooms
                .get(&topic_id)
                .unwrap()
                .doc
                .export(ExportMode::snapshot())
                .unwrap()
                .len()
        };
        assert!(
            snapshot_len > iroh_gossip::DEFAULT_MAX_MESSAGE_SIZE,
            "expected snapshot > {} bytes, got {snapshot_len}",
            iroh_gossip::DEFAULT_MAX_MESSAGE_SIZE
        );

        let (guest_tx, mut guest_rx) = mpsc::unbounded_channel();
        core_guest
            .join_room_by_invite(
                &invite_code,
                None,
                PeerPresence {
                    peer_id: guest_id,
                    display_name: "Guest".to_string(),
                    color: "#10b981".to_string(),
                    in_editor: true,
                },
                guest_tx,
            )
            .await
            .unwrap();

        let got_all = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Some(state) = core_guest.get_document_state(&topic_id).await {
                    let count = state
                        .document
                        .get("nodes")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.len())
                        .unwrap_or(0);
                    if count == 40 {
                        return true;
                    }
                }
                if guest_rx.recv().await.is_none() {
                    return false;
                }
            }
        })
        .await
        .unwrap_or(false);

        core_host.shutdown().await;
        core_guest.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);

        assert!(
            got_all,
            "guest failed to sync 40 nodes ({snapshot_len} byte snapshot)"
        );
    }

    #[tokio::test]
    async fn guest_receives_initial_doc_and_live_role_updates() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-role-sync-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let host_dir = base_dir.join("host");
        let guest_dir = base_dir.join("guest");

        let host_key = FSDCore::load_or_create_secret_key(&host_dir).unwrap();
        let guest_key = FSDCore::load_or_create_secret_key(&guest_dir).unwrap();

        let core_host = FSDCore::init(Some(host_key), host_dir.clone())
            .await
            .unwrap();
        let core_guest = FSDCore::init(Some(guest_key), guest_dir.clone())
            .await
            .unwrap();

        let host_id = core_host.endpoint.id().to_string();
        let guest_id = core_guest.endpoint.id().to_string();

        let (host_tx, _host_rx) = mpsc::unbounded_channel();
        let topic_id = core_host
            .create_room(
                PeerPresence {
                    peer_id: host_id.clone(),
                    display_name: "Host".to_string(),
                    color: "#000000".to_string(),
                    in_editor: true,
                },
                host_tx,
            )
            .await
            .unwrap();
        let invite_code = core_host.create_invite_code(&topic_id).await.unwrap();

        core_host
            .seed_document_state(
                &topic_id,
                "Untitled-3",
                vec![node_json("rect-1", "rect", 50.0, None, 0)],
                vec![],
                None,
                vec![],
            )
            .await
            .unwrap();

        let (guest_tx, mut guest_rx) = mpsc::unbounded_channel();
        core_guest
            .join_room_by_invite(
                &invite_code,
                None,
                PeerPresence {
                    peer_id: guest_id.clone(),
                    display_name: "Guest".to_string(),
                    color: "#10b981".to_string(),
                    in_editor: false,
                },
                guest_tx,
            )
            .await
            .unwrap();

        let _ = core_guest
            .set_presence_in_editor(&topic_id, true, Some("Guest"))
            .await;

        let got_initial = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Some(state) = core_guest.get_document_state(&topic_id).await {
                    let has_title = state.title.as_deref() == Some("Untitled-3");
                    let has_node = state
                        .document
                        .get("nodes")
                        .and_then(|v| v.as_array())
                        .is_some_and(|arr| {
                            arr.iter()
                                .any(|n| n.get("id").and_then(|v| v.as_str()) == Some("rect-1"))
                        });
                    if has_title && has_node {
                        return true;
                    }
                }
                if guest_rx.recv().await.is_none() {
                    return false;
                }
            }
        })
        .await
        .unwrap_or(false);
        assert!(got_initial, "guest did not receive initial title and node");
        assert_eq!(core_guest.get_my_role(&topic_id).await, RoomRole::ReadOnly);

        core_host
            .set_peer_role(&topic_id, &guest_id, RoomRole::Editor)
            .await
            .unwrap();

        let got_editor = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if core_guest.get_my_role(&topic_id).await == RoomRole::Editor {
                    return true;
                }
                match guest_rx.recv().await {
                    Some(CoreEvent::RoleChanged {
                        new_role: RoomRole::Editor,
                        ..
                    }) => return true,
                    Some(_) => {}
                    None => return false,
                }
            }
        })
        .await
        .unwrap_or(false);

        core_host.shutdown().await;
        core_guest.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);

        assert!(got_editor, "guest did not receive Editor role update");
    }

    #[tokio::test]
    async fn rbac_blocks_sync_res_takeover_and_non_owner_permission_edits() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!("fsd-rbac-guard-{nanos}"));
        let dir_owner = base_dir.join("owner");
        let dir_guest = base_dir.join("guest");

        let owner = FSDCore::init(None, dir_owner).await.unwrap();
        let guest = FSDCore::init(None, dir_guest).await.unwrap();
        let owner_id = owner.endpoint.id().to_string();
        let guest_id = guest.endpoint.id().to_string();

        let (owner_tx, mut owner_rx) = mpsc::unbounded_channel::<CoreEvent>();
        let topic_id = owner
            .create_room(
                PeerPresence {
                    peer_id: owner_id.clone(),
                    display_name: "Owner".into(),
                    color: "#111111".into(),
                    in_editor: true,
                },
                owner_tx,
            )
            .await
            .unwrap();

        // Owner cannot demote self
        assert!(
            owner
                .set_peer_role(&topic_id, &owner_id, RoomRole::ReadOnly)
                .await
                .is_err()
        );
        assert!(
            owner
                .set_peer_role(&topic_id, "local", RoomRole::Editor)
                .await
                .is_err()
        );
        assert_eq!(owner.get_my_role(&topic_id).await, RoomRole::Owner);

        owner
            .seed_document_state(
                &topic_id,
                "Protected Board",
                vec![serde_json::json!({
                    "id": "n1",
                    "kind": "rect",
                    "x": 10,
                    "y": 20,
                    "width": 100,
                    "height": 50,
                    "zIndex": 0
                })],
                vec![],
                None,
                vec![],
            )
            .await
            .unwrap();

        let invite = owner.create_invite_code(&topic_id).await.unwrap();
        let (guest_tx, mut guest_rx) = mpsc::unbounded_channel::<CoreEvent>();
        guest
            .join_room_by_invite(
                &invite,
                None,
                PeerPresence {
                    peer_id: "local".into(), // Spoof attempt — must be overwritten by authenticated EndpointId
                    display_name: "Guest".into(),
                    color: "#222222".into(),
                    in_editor: true,
                },
                guest_tx,
            )
            .await
            .unwrap();

        let synced = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if guest
                    .get_document_state(&topic_id)
                    .await
                    .and_then(|s| s.title)
                    .as_deref()
                    == Some("Protected Board")
                {
                    return true;
                }
                if guest_rx.recv().await.is_none() {
                    return false;
                }
            }
        })
        .await
        .unwrap_or(false);
        assert!(synced, "guest should sync initial board");

        // Verify presence received on owner has authenticated guest_id, NOT spoofed "local"
        let mut saw_authenticated_presence = false;
        while let Ok(ev) = owner_rx.try_recv() {
            if let CoreEvent::PresenceUpdated { presence, .. } = ev {
                assert_ne!(presence.peer_id, "local");
                if presence.peer_id == guest_id {
                    saw_authenticated_presence = true;
                }
            }
        }
        assert!(
            saw_authenticated_presence,
            "presence peer_id must match authenticated sender"
        );

        // Attack 1: ReadOnly guest sends crafted SyncRes attempting takeover & wipe
        let (sender, evil_sync_res) = {
            let rooms = guest.active_rooms.read().await;
            let session = rooms.get(&topic_id).unwrap();
            let before_vv = session.doc.oplog_vv();
            let perms = session.doc.get_map("permissions");
            perms.insert(&guest_id, RoomRole::Owner.as_str()).unwrap();
            perms
                .insert(&owner_id, RoomRole::ReadOnly.as_str())
                .unwrap();
            session.doc.get_map("nodes").delete("n1").unwrap();
            session
                .doc
                .get_map("meta")
                .insert("title", "PWNED")
                .unwrap();
            session.doc.commit();
            (
                session.sender.clone(),
                session.doc.export(ExportMode::updates(&before_vv)).unwrap(),
            )
        };
        sender
            .broadcast_neighbors(encode_raw(MSG_SYNC_RES, &evil_sync_res))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;

        assert_eq!(owner.get_my_role(&topic_id).await, RoomRole::Owner);
        assert_eq!(
            owner.get_peer_role(&topic_id, &guest_id).await,
            RoomRole::ReadOnly
        );
        let owner_state = owner.get_document_state(&topic_id).await.unwrap();
        assert_eq!(owner_state.title.as_deref(), Some("Protected Board"));
        assert_eq!(
            owner_state
                .document
                .get("nodes")
                .and_then(|v| v.as_array())
                .map(|a| a.len()),
            Some(1)
        );

        // Attack 2: Even after promotion to Editor, guest cannot mutate permissions via Delta or SyncRes
        owner
            .set_peer_role(&topic_id, &guest_id, RoomRole::Editor)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        sender
            .broadcast_neighbors(encode_raw(MSG_DELTA, &evil_sync_res))
            .await
            .unwrap();
        sender
            .broadcast_neighbors(encode_raw(MSG_SYNC_RES, &evil_sync_res))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;

        assert_eq!(owner.get_my_role(&topic_id).await, RoomRole::Owner);
        assert_eq!(
            owner.get_peer_role(&topic_id, &guest_id).await,
            RoomRole::Editor
        );

        owner.shutdown().await;
        guest.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test]
    async fn concurrent_save_doc_to_disk_has_zero_tmp_races() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-save-race-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("room.fsd");
        let doc = LoroDoc::new();
        doc.get_map("m").insert("k", "payload".repeat(256)).unwrap();
        doc.commit();

        let mut handles = Vec::new();
        for _ in 0..16 {
            let d = doc.clone();
            let p = path.clone();
            handles.push(tokio::spawn(async move {
                for _ in 0..10 {
                    save_doc_to_disk(&d, &p)
                        .await
                        .expect("save_doc_to_disk must not race");
                }
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
        let reloaded = LoroDoc::new();
        reloaded
            .import(&std::fs::read(&path).unwrap())
            .expect("saved snapshot must be valid loro bytes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn persist_wal_or_compact_schedules_auto_save_and_resets_wal_frames() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-autosave-wal-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let snapshot_path = dir.join("room.fsd");
        let wal_path = wal_path_for(&snapshot_path);

        let doc = LoroDoc::new();
        let before_vv = doc.oplog_vv();
        doc.get_map("nodes").insert("n1", "hello").unwrap();
        doc.commit();
        let delta = doc.export(ExportMode::updates(&before_vv)).unwrap();

        let wal_frames = Arc::new(AtomicUsize::new(0));
        let save_scheduled = Arc::new(AtomicBool::new(false));
        let topic_id = TopicId::from_bytes([7u8; 32]);

        FSDCore::persist_wal_or_compact(
            topic_id,
            &doc,
            &delta,
            &snapshot_path,
            &wal_frames,
            &save_scheduled,
        )
        .await;

        assert!(wal_path.is_file(), "WAL file must be created immediately");
        assert_eq!(wal_frames.load(Ordering::SeqCst), 1);
        assert!(save_scheduled.load(Ordering::SeqCst));

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while tokio::time::Instant::now() < deadline {
            if snapshot_path.is_file()
                && !wal_path.exists()
                && wal_frames.load(Ordering::SeqCst) == 0
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert!(
            snapshot_path.is_file(),
            "snapshot must be compacted by auto-save"
        );
        assert!(
            !wal_path.exists(),
            "WAL file must be removed after auto-save compaction"
        );
        assert_eq!(wal_frames.load(Ordering::SeqCst), 0);
        assert!(!save_scheduled.load(Ordering::SeqCst));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn bootstrap_sync_res_rejects_untrusted_peer_when_permissions_empty() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!("fsd-bootstrap-poison-{nanos}"));
        let dir_attacker = base_dir.join("attacker");
        let dir_victim = base_dir.join("victim");

        let attacker = FSDCore::init(None, dir_attacker).await.unwrap();
        let victim = FSDCore::init(None, dir_victim).await.unwrap();
        let attacker_id = attacker.endpoint.id().to_string();
        let victim_id = victim.endpoint.id().to_string();

        // Real Owner is offline; invite code only lists trusted_owner_id in bootstrap_peers
        let trusted_owner_key = iroh::SecretKey::generate();
        let trusted_owner_id = trusted_owner_key.public();
        let topic_id = TopicId::from_bytes(rand::random());
        let invite = RoomInvite {
            topic_id,
            bootstrap_peers: vec![trusted_owner_id],
        };
        let invite_code = invite.encode_compact().unwrap();

        // Attacker holds a crafted snapshot claiming Owner + poisoned title on the same topic
        let poison_doc = LoroDoc::new();
        poison_doc
            .get_map("permissions")
            .insert(&attacker_id, RoomRole::Owner.as_str())
            .unwrap();
        poison_doc
            .get_map("meta")
            .insert("title", "POISONED")
            .unwrap();
        poison_doc.commit();
        let poison_snapshot = poison_doc.export(ExportMode::snapshot()).unwrap();

        let (att_tx, mut att_rx) = mpsc::unbounded_channel::<CoreEvent>();
        attacker
            .open_room(
                topic_id,
                Some(poison_snapshot.clone()),
                vec![],
                PeerPresence {
                    peer_id: attacker_id.clone(),
                    display_name: "Attacker".into(),
                    color: "#ff0000".into(),
                    in_editor: true,
                },
                att_tx,
            )
            .await
            .unwrap();

        // Victim joins with invite_code (trusting only trusted_owner_id) while dialing attacker via known_peer_ids
        let (vic_tx, _vic_rx) = mpsc::unbounded_channel::<CoreEvent>();
        victim
            .reopen_room(
                topic_id,
                Some(&invite_code),
                std::slice::from_ref(&attacker_id),
                PeerPresence {
                    peer_id: victim_id.clone(),
                    display_name: "Victim".into(),
                    color: "#00ff00".into(),
                    in_editor: true,
                },
                vic_tx,
            )
            .await
            .unwrap();

        // Wait until attacker sees victim connect as neighbor, then also push an explicit SyncRes
        let connected = tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(ev) = att_rx.recv().await {
                if matches!(ev, CoreEvent::PeerJoined { .. }) {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false);
        assert!(
            connected,
            "victim and attacker should connect on gossip topic"
        );

        let att_sender = {
            let rooms = attacker.active_rooms.read().await;
            rooms.get(&topic_id).unwrap().sender.clone()
        };
        att_sender
            .broadcast_neighbors(encode_raw(MSG_SYNC_RES, &poison_snapshot))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;

        assert_eq!(
            victim.get_peer_role(&topic_id, &attacker_id).await,
            RoomRole::ReadOnly,
            "untrusted peer must not poison empty permissions during bootstrap"
        );
        let vic_title = victim
            .get_document_state(&topic_id)
            .await
            .and_then(|s| s.title);
        assert_ne!(vic_title.as_deref(), Some("POISONED"));

        attacker.shutdown().await;
        victim.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test]
    async fn pending_conflicts_persist_across_restart_and_clear_on_resolve() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-conflict-persist-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let key = FSDCore::load_or_create_secret_key(&base_dir).unwrap();
        let core = FSDCore::init(Some(key), base_dir.clone()).await.unwrap();
        let my_id = core.endpoint.id().to_string();
        let presence = PeerPresence {
            peer_id: my_id.clone(),
            display_name: "Host".to_string(),
            color: "#112233".to_string(),
            in_editor: true,
        };

        let (tx1, _rx1) = mpsc::unbounded_channel();
        let topic_id = core.create_room(presence.clone(), tx1).await.unwrap();

        let conflict = NodeConflict {
            id: make_conflict_id(None, "node-1", "text"),
            node_id: "node-1".to_string(),
            node_name: "Card".to_string(),
            field: "text".to_string(),
            kind: fsd_contract::ConflictKind::FieldModified,
            local_value: Some(serde_json::json!("local")),
            remote_value: Some(serde_json::json!("remote")),
            tab_id: None,
        };

        let snapshot_path = {
            let rooms = core.active_rooms.read().await;
            let session = rooms.get(&topic_id).unwrap();
            let node_map = session
                .doc
                .get_map("nodes")
                .ensure_mergeable_map("node-1")
                .unwrap();
            node_map.insert("text", "local").unwrap();
            session.doc.commit();
            save_doc_to_disk(&session.doc, &session.snapshot_path)
                .await
                .unwrap();
            FSDCore::record_pending_conflicts(
                &session.pending_conflicts,
                &session.snapshot_path,
                vec![conflict.clone()],
            )
            .await;
            session.snapshot_path.clone()
        };

        let conflicts_path = FSDCore::conflicts_path_for(&snapshot_path);
        assert!(
            conflicts_path.exists(),
            "conflicts sidecar must be persisted to disk"
        );

        // Simulate app/machine restart
        core.shutdown().await;
        let key2 = FSDCore::load_or_create_secret_key(&base_dir).unwrap();
        let core2 = FSDCore::init(Some(key2), base_dir.clone()).await.unwrap();
        let (tx2, mut rx2) = mpsc::unbounded_channel();
        core2
            .open_room(topic_id, None, vec![], presence.clone(), tx2)
            .await
            .unwrap();

        let restored = core2.get_pending_conflicts(&topic_id).await;
        assert_eq!(restored, vec![conflict.clone()]);

        let mut saw_event = false;
        while let Ok(ev) = rx2.try_recv() {
            if let CoreEvent::ConflictsDetected {
                topic_id: ev_topic,
                conflicts,
            } = ev
                && ev_topic == topic_id
            {
                assert_eq!(conflicts, vec![conflict.clone()]);
                saw_event = true;
            }
        }
        assert!(
            saw_event,
            "reopening room with persisted conflicts must emit CoreEvent::ConflictsDetected"
        );

        // Resolving clears both in-memory list and disk sidecar
        core2
            .resolve_conflicts(
                &topic_id,
                vec![ConflictResolutionEntry {
                    conflict_id: conflict.id.clone(),
                    choice: fsd_contract::ConflictResolution::KeepLocal,
                }],
            )
            .await
            .unwrap();
        assert!(core2.get_pending_conflicts(&topic_id).await.is_empty());
        assert!(
            !conflicts_path.exists(),
            "conflicts sidecar must be removed after resolution"
        );

        // Orphan sidecar cleanup & remove_doc_sidecars
        let orphan_hex = "cc".repeat(32);
        let orphan_conflicts = base_dir
            .join("rooms")
            .join(format!("{orphan_hex}.fsd.conflicts.json"));
        std::fs::write(&orphan_conflicts, b"[]").unwrap();
        let pruned = core2.prune_orphan_room_snapshots(&HashSet::new()).await;
        assert!(pruned >= 1);
        assert!(!orphan_conflicts.exists());

        std::fs::write(&conflicts_path, b"[]").unwrap();
        remove_doc_sidecars(&snapshot_path);
        assert!(!conflicts_path.exists());

        // Read-only peer reopening with stale sidecar clears it without emitting conflicts
        let ro_dir = base_dir.join("readonly");
        let ro_key = FSDCore::load_or_create_secret_key(&ro_dir).unwrap();
        let ro_core = FSDCore::init(Some(ro_key), ro_dir.clone()).await.unwrap();
        let ro_id = ro_core.endpoint.id().to_string();
        let ro_snapshot_path = ro_dir.join("rooms").join(format!("{topic_id}.fsd"));
        std::fs::create_dir_all(ro_snapshot_path.parent().unwrap()).unwrap();
        let ro_doc = LoroDoc::new();
        ro_doc
            .get_map("permissions")
            .insert(&my_id, RoomRole::Owner.as_str())
            .unwrap();
        ro_doc
            .get_map("permissions")
            .insert(&ro_id, RoomRole::ReadOnly.as_str())
            .unwrap();
        ro_doc.commit();
        save_doc_to_disk(&ro_doc, &ro_snapshot_path).await.unwrap();
        FSDCore::persist_pending_conflicts_sync(&ro_snapshot_path, std::slice::from_ref(&conflict));
        let ro_conflicts_path = FSDCore::conflicts_path_for(&ro_snapshot_path);
        assert!(ro_conflicts_path.exists());

        let (ro_tx, mut ro_rx) = mpsc::unbounded_channel();
        ro_core
            .open_room(
                topic_id,
                None,
                vec![],
                PeerPresence {
                    peer_id: ro_id,
                    display_name: "Viewer".to_string(),
                    color: "#445566".to_string(),
                    in_editor: true,
                },
                ro_tx,
            )
            .await
            .unwrap();
        assert!(ro_core.get_pending_conflicts(&topic_id).await.is_empty());
        assert!(!ro_conflicts_path.exists());
        while let Ok(ev) = ro_rx.try_recv() {
            assert!(!matches!(ev, CoreEvent::ConflictsDetected { .. }));
        }

        ro_core.shutdown().await;
        core2.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[tokio::test]
    async fn room_snapshots_upsert_delete_persist_and_enforce_permissions() {
        let base_dir = std::env::temp_dir().join(format!(
            "fsd-room-snapshots-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let key = FSDCore::load_or_create_secret_key(&base_dir).unwrap();
        let core = FSDCore::init(Some(key), base_dir.clone()).await.unwrap();
        let my_id = core.endpoint.id().to_string();
        let presence = PeerPresence {
            peer_id: my_id.clone(),
            display_name: "Host".to_string(),
            color: "#112233".to_string(),
            in_editor: true,
        };

        let (tx, _rx) = mpsc::unbounded_channel();
        let topic_id = core.create_room(presence.clone(), tx).await.unwrap();

        let initial = core.get_document_state(&topic_id).await.unwrap();
        assert!(!initial.snapshots_synced);
        assert!(initial.snapshot_records.is_empty());

        let primary_snap = RoomSnapshotRecord {
            id: "snap-1".to_string(),
            tab_id: None,
            created_at: "2026-12-27T01:00:00Z".to_string(),
            label: Some("trước khi merge".to_string()),
            is_auto: false,
            nodes: vec![serde_json::json!({ "id": "n1", "type": "rect" })],
        };
        let tab_snap = RoomSnapshotRecord {
            id: "snap-tab-1".to_string(),
            tab_id: Some("tab-2".to_string()),
            created_at: "2026-12-27T01:05:00Z".to_string(),
            label: Some("Trước khi khôi phục".to_string()),
            is_auto: true,
            nodes: vec![serde_json::json!({ "id": "n2", "type": "text" })],
        };

        core.upsert_room_snapshots(
            &topic_id,
            vec![primary_snap.clone(), tab_snap.clone()],
            vec![],
        )
        .await
        .unwrap();

        let after_upsert = core.get_document_state(&topic_id).await.unwrap();
        assert!(after_upsert.snapshots_synced);
        assert_eq!(after_upsert.snapshot_records.len(), 2);
        assert_eq!(after_upsert.snapshot_records[0].id, "snap-1");
        assert_eq!(after_upsert.snapshot_records[1].id, "snap-tab-1");
        assert_eq!(after_upsert.snapshot_records[0].nodes.len(), 1);
        // Primary metadata is mirrored into legacy `snapshots` map for backward compatibility.
        assert_eq!(
            after_upsert.document["snapshots"]
                .as_array()
                .map(|a| a.len()),
            Some(1)
        );

        // Delete primary snapshot and verify persistence across restart
        core.upsert_room_snapshots(&topic_id, vec![], vec!["snap-1".to_string()])
            .await
            .unwrap();
        core.shutdown().await;

        let key2 = FSDCore::load_or_create_secret_key(&base_dir).unwrap();
        let core2 = FSDCore::init(Some(key2), base_dir.clone()).await.unwrap();
        let (tx2, _rx2) = mpsc::unbounded_channel();
        core2
            .open_room(topic_id, None, vec![], presence.clone(), tx2)
            .await
            .unwrap();
        let reopened = core2.get_document_state(&topic_id).await.unwrap();
        assert!(reopened.snapshots_synced);
        assert_eq!(reopened.snapshot_records.len(), 1);
        assert_eq!(reopened.snapshot_records[0], tab_snap);
        assert!(
            reopened.document["snapshots"]
                .as_array()
                .is_some_and(|a| a.is_empty())
        );

        // Deleting secondary tab must also prune orphaned snapshots belonging to that tab
        core2.delete_tab(&topic_id, "tab-2").await.unwrap();
        let after_tab_delete = core2.get_document_state(&topic_id).await.unwrap();
        assert!(
            after_tab_delete.snapshot_records.is_empty(),
            "deleting a tab must clean up its snapshot_payloads entries"
        );

        // Read-only peer must be rejected from mutating snapshots
        let ro_dir = base_dir.join("readonly");
        let ro_key = FSDCore::load_or_create_secret_key(&ro_dir).unwrap();
        let ro_core = FSDCore::init(Some(ro_key), ro_dir.clone()).await.unwrap();
        let ro_id = ro_core.endpoint.id().to_string();
        let ro_snapshot_path = ro_dir.join("rooms").join(format!("{topic_id}.fsd"));
        std::fs::create_dir_all(ro_snapshot_path.parent().unwrap()).unwrap();
        let ro_doc = LoroDoc::new();
        ro_doc
            .get_map("permissions")
            .insert(&my_id, RoomRole::Owner.as_str())
            .unwrap();
        ro_doc
            .get_map("permissions")
            .insert(&ro_id, RoomRole::ReadOnly.as_str())
            .unwrap();
        ro_doc.commit();
        save_doc_to_disk(&ro_doc, &ro_snapshot_path).await.unwrap();

        let (ro_tx, _ro_rx) = mpsc::unbounded_channel();
        ro_core
            .open_room(
                topic_id,
                None,
                vec![],
                PeerPresence {
                    peer_id: ro_id,
                    display_name: "Viewer".to_string(),
                    color: "#445566".to_string(),
                    in_editor: true,
                },
                ro_tx,
            )
            .await
            .unwrap();
        let ro_err = ro_core
            .upsert_room_snapshots(&topic_id, vec![primary_snap], vec![])
            .await;
        assert!(
            ro_err.is_err(),
            "read-only peer must not mutate room snapshots"
        );

        ro_core.shutdown().await;
        core2.shutdown().await;
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn extract_asset_blob_hash_parses_asset_refs_and_rejects_invalid() {
        let valid_hash = HashFromBlobs::new(b"hello-fsd-image").to_string();
        assert_eq!(
            FSDCore::extract_asset_blob_hash(&format!("assets/{valid_hash}.png")),
            Some(valid_hash.clone())
        );
        assert_eq!(
            FSDCore::extract_asset_blob_hash(&valid_hash),
            Some(valid_hash)
        );
        assert_eq!(
            FSDCore::extract_asset_blob_hash("assets/0123456789abcdef-42.png"),
            None
        );
        assert_eq!(
            FSDCore::extract_asset_blob_hash("assets/../manifest.json"),
            None
        );
        assert_eq!(FSDCore::extract_asset_blob_hash(""), None);
    }
}
