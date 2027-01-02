use anyhow::Result;
use iroh::{EndpointId, SecretKey};
use iroh_gossip::TopicId;
use serde_json::json;
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tokio::{
    io::{self, AsyncBufReadExt, BufReader},
    sync::{RwLock, mpsc},
};

use fsd_core::core::{ComponentInput, CoreEvent, FSDCore, PeerPresence, RoomRole};

const FIXED_TOPIC_BYTES: [u8; 32] = [42u8; 32];
const NODE_A_KEY: [u8; 32] = [1u8; 32];
const NODE_B_KEY: [u8; 32] = [2u8; 32];

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let role_arg = args.get(1).map(|s| s.as_str()).unwrap_or("a");
    let is_b = role_arg.eq_ignore_ascii_case("b");

    let (my_key, other_key, core_dir, display_name, color) = if is_b {
        (
            NODE_B_KEY,
            NODE_A_KEY,
            PathBuf::from("./tmp_core_b"),
            "Node_B",
            "#10B981",
        )
    } else {
        (
            NODE_A_KEY,
            NODE_B_KEY,
            PathBuf::from("./tmp_core_a"),
            "Node_A",
            "#4F46E5",
        )
    };
    std::fs::create_dir_all(&core_dir)?;

    let fsd = FSDCore::init(Some(my_key), core_dir.clone()).await?;
    let my_peer_id = fsd.endpoint.id();
    let other_peer_id: EndpointId = SecretKey::from_bytes(&other_key).public();
    let topic_id = TopicId::from_bytes(FIXED_TOPIC_BYTES);

    println!("==========================================");
    println!("[ROLE]       {} (P2P đối xứng)", display_name);
    println!("[MY ID]      {}", my_peer_id);
    println!("[PEER ID]    {}", other_peer_id);
    println!("[CORE DIR]   {:?}", core_dir);
    println!("[TOPIC_ID]   {}", hex_encode(topic_id.as_bytes()));
    println!("==========================================");

    // Lưu tạm vị trí con trỏ chuột & danh sách các peer đang online trong phòng
    let cursors: Arc<RwLock<HashMap<String, (f64, f64)>>> = Arc::new(RwLock::new(HashMap::new()));
    let cursors_for_ev = cursors.clone();

    let peers_in_room: Arc<RwLock<HashMap<String, Option<PeerPresence>>>> =
        Arc::new(RwLock::new(HashMap::new()));
    let peers_for_ev = peers_in_room.clone();

    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<CoreEvent>();
    let event_tx_for_cmd = event_tx.clone();
    let rooms_for_ev = fsd.active_rooms.clone();

    tokio::spawn(async move {
        while let Some(ev) = event_rx.recv().await {
            match ev {
                CoreEvent::PeerJoined { peer_id, .. } => {
                    peers_for_ev
                        .write()
                        .await
                        .entry(peer_id.to_string())
                        .or_insert(None);
                    println!("\n[EVENT] Đã nối với bạn: {}", peer_id);
                }
                CoreEvent::PeerLeft { peer_id, .. } => {
                    peers_for_ev.write().await.remove(&peer_id.to_string());
                    println!("\n[EVENT] Mất kết nối với bạn: {}", peer_id);
                }
                CoreEvent::PresenceUpdated { presence, .. } => {
                    peers_for_ev
                        .write()
                        .await
                        .insert(presence.peer_id.clone(), Some(presence.clone()));
                    println!(
                        "\n[PRESENCE] {} ({}) - màu {}",
                        presence.display_name, presence.peer_id, presence.color
                    );
                }
                CoreEvent::CursorMoved { cursor, .. } => {
                    cursors_for_ev
                        .write()
                        .await
                        .insert(cursor.peer_id.clone(), (cursor.x, cursor.y));
                    println!(
                        "\n[CURSOR <- {}] x={:.1}, y={:.1}",
                        cursor.peer_id, cursor.x, cursor.y
                    );
                }
                CoreEvent::RoleChanged {
                    peer_id, new_role, ..
                } => {
                    println!("\n[ROLE CHANGED] {} -> {:?}", peer_id, new_role);
                }
                CoreEvent::AssetReady { hash, .. } => {
                    println!("\n[ASSET READY] Đã tải xong blob: {}", hash);
                }
                CoreEvent::AssetError { hash, message, .. } => {
                    eprintln!("\n[ASSET ERROR] {} -> {}", hash, message);
                }
                CoreEvent::DeltaApplied { topic_id, from } => {
                    let rooms = rooms_for_ev.read().await;
                    if let Some(session) = rooms.get(&topic_id) {
                        println!(
                            "\n[SYNC <- {}] Sheets: {:?}",
                            from,
                            session.doc.get_map("sheets").get_deep_value()
                        );
                    }
                }
                CoreEvent::SyncError { message, .. } => {
                    eprintln!("\n[SYNC ERROR] {}", message);
                }
                CoreEvent::ConflictsDetected {
                    topic_id,
                    conflicts,
                } => {
                    println!(
                        "\n[CONFLICT] topic={} count={}",
                        topic_id,
                        conflicts.len()
                    );
                }
                CoreEvent::ConflictsResolved {
                    topic_id,
                    remaining,
                    resolved_count,
                    resolver_name,
                    concurrent,
                    ..
                } => {
                    println!(
                        "\n[CONFLICT RESOLVED] topic={} resolved={} remaining={} by={} concurrent={}",
                        topic_id,
                        resolved_count,
                        remaining.len(),
                        resolver_name,
                        concurrent
                    );
                }
                CoreEvent::RoomRecovered {
                    topic_id,
                    source,
                    wal_frames_replayed,
                    wal_truncated,
                    quarantined_files,
                } => {
                    eprintln!(
                        "\n[RECOVERED] topic={} source={} wal_frames={} truncated={} quarantined={}",
                        topic_id,
                        source,
                        wal_frames_replayed,
                        wal_truncated,
                        quarantined_files.len()
                    );
                }
                CoreEvent::RoomClosed { topic_id, reason } => {
                    println!(
                        "\n[ROOM CLOSED] topic={} reason={}",
                        topic_id,
                        reason.as_deref().unwrap_or("none")
                    );
                }
            }
        }
    });

    let my_presence = PeerPresence {
        peer_id: my_peer_id.to_string(),
        display_name: display_name.to_string(),
        color: color.to_string(),
        in_editor: true,
    };

    // open_room tự nạp snapshot cũ từ core_dir/room(s)/<topic_id>.fsd nếu có
    fsd.open_room(topic_id, None, vec![other_peer_id], my_presence, event_tx)
        .await?;

    // Để test phân quyền nhanh: nếu là Node_A và chưa có ai trong permissions -> tự đặt A là Owner
    if !is_b {
        let rooms = fsd.active_rooms.read().await;
        if let Some(session) = rooms.get(&topic_id) {
            let perms = session.doc.get_map("permissions");
            if perms.get(&my_peer_id.to_string()).is_none() {
                perms.insert(&my_peer_id.to_string(), RoomRole::Owner.as_str())?;
                session.doc.commit();
                println!("[ROLE] Node_A được gán làm Owner (test).");
            }
        }
    }

    println!("[READY] Các lệnh:");
    println!("  sheet <sheet_id>                        - Tạo sheet mới");
    println!("  add <sheet_id> <id> <x> <y> <color>     - Thêm component vào sheet");
    println!("  mov <sheet_id> <id> <idx>               - Đổi z-index trong sheet");
    println!("  cur <x> <y>                             - Bắn tọa độ chuột");
    println!("  role <editor|readonly>                  - (Owner) đổi quyền của node kia");
    println!("  invite                                  - (Owner) tạo mã mời JSON");
    println!("  img <duong_dan_file>                    - Thêm ảnh từ file (iroh-blobs)");
    println!("  imgb <chuoi_text_gia_bytes>             - Thêm ảnh giả từ bytes");
    println!("  get <hash>                              - Kiểm tra/kéo ảnh từ bạn về");
    println!("  rm <hash>                               - Gỡ tag xóa ảnh cục bộ");
    println!("  addimg <sheet_id> <id> <duong_dan_file> - Thêm ảnh vào blobs + component");
    println!("  check <hash>                            - Kiểm tra file ảnh trong FsStore");
    println!("  peers                                   - In danh sách các peer đang trong phòng");
    println!("  show                                    - In ROLE, peers, sheets, perms, cursors");
    println!("  quit                                    - Thoát & ép lưu snapshot .fsd");

    let mut stdin = BufReader::new(io::stdin()).lines();
    while let Some(line) = stdin.next_line().await? {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "sheet" if parts.len() >= 2 => {
                let sheet_id = parts[1];
                fsd.add_sheet(&topic_id, sheet_id).await?;
                println!("[LOCAL -> MESH] Đã tạo sheet '{}'.", sheet_id);
            }
            "add" if parts.len() >= 6 => {
                let sheet_id = parts[1];
                let id = parts[2].to_string();
                let x: f64 = parts[3].parse().unwrap_or(0.0);
                let y: f64 = parts[4].parse().unwrap_or(0.0);
                let color = parts[5];

                fsd.add_component(
                    &topic_id,
                    sheet_id,
                    ComponentInput {
                        id,
                        props: json!({ "x": x, "y": y, "color": color }),
                    },
                )
                .await?;
                println!(
                    "[LOCAL -> MESH] Đã add component vào sheet '{}' & broadcast.",
                    sheet_id
                );
            }
            "mov" if parts.len() >= 4 => {
                let sheet_id = parts[1];
                let comp_id = parts[2];
                let new_index: usize = parts[3].parse().unwrap_or(0);
                match fsd.move_layer(&topic_id, sheet_id, comp_id, new_index).await {
                    Ok(_) => println!(
                        "[LOCAL -> MESH] Đã move_layer({}, {}) -> {}.",
                        sheet_id, comp_id, new_index
                    ),
                    Err(e) => eprintln!("[MOV ERROR] {}", e),
                }
            }
            "cur" if parts.len() >= 3 => {
                let x: f64 = parts[1].parse().unwrap_or(0.0);
                let y: f64 = parts[2].parse().unwrap_or(0.0);
                fsd.update_cursor(&topic_id, x, y).await?;
            }
            "role" if parts.len() >= 2 => {
                let new_role = RoomRole::from_str(parts[1]);
                match fsd
                    .set_peer_role(&topic_id, &other_peer_id.to_string(), new_role)
                    .await
                {
                    Ok(_) => println!(
                        "[ROLE] Đã đổi quyền của {} -> {:?}",
                        other_peer_id, new_role
                    ),
                    Err(e) => eprintln!("[ROLE ERROR] {}", e),
                }
            }
            "invite" => match fsd.create_invite_code(&topic_id).await {
                Ok(code) => println!("[INVITE CODE] {}", code),
                Err(e) => eprintln!("[INVITE ERROR] {}", e),
            },
            "img" if parts.len() >= 2 => {
                let path = parts[1];
                match fsd.add_asset_file(path).await {
                    Ok(hash) => println!("[ASSET] Đã thêm file '{}' -> hash: {}", path, hash),
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "imgb" if parts.len() >= 2 => {
                let bytes = parts[1..].join(" ").into_bytes();
                match fsd.add_asset_bytes(bytes).await {
                    Ok(hash) => println!("[ASSET] Đã thêm bytes -> hash: {}", hash),
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "get" if parts.len() >= 2 => {
                let hash = parts[1];
                match fsd
                    .ensure_asset(
                        &topic_id,
                        hash,
                        vec![other_peer_id],
                        event_tx_for_cmd.clone(),
                    )
                    .await
                {
                    Ok(true) => println!("[ASSET] Đã có sẵn trong máy rồi: {}", hash),
                    Ok(false) => println!(
                        "[ASSET] Chưa có, đang kéo từ {} qua iroh-blobs...",
                        other_peer_id
                    ),
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "rm" if parts.len() >= 2 => {
                let hash = parts[1];
                match fsd.remove_asset(hash).await {
                    Ok(_) => println!("[ASSET] Đã gỡ tag xóa asset: {}", hash),
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "addimg" if parts.len() >= 4 => {
                let sheet_id = parts[1];
                let id = parts[2].to_string();
                let path = parts[3];
                match fsd.add_asset_file(path).await {
                    Ok(hash) => {
                        fsd.add_component(
                            &topic_id,
                            sheet_id,
                            ComponentInput {
                                id,
                                props: json!({
                                    "x": 100.0,
                                    "y": 100.0,
                                    "asset_hash": hash
                                }),
                            },
                        )
                        .await?;
                        println!(
                            "[LOCAL -> MESH] Đã thêm component ảnh vào sheet '{}' với hash: {}",
                            sheet_id, hash
                        );
                    }
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "check" if parts.len() >= 2 => {
                let hash = parts[1];
                match fsd.get_asset_bytes(hash).await {
                    Ok(Some(bytes)) => {
                        println!("[ASSET] ĐÃ CÓ trong máy ({} bytes): {}", bytes.len(), hash);
                    }
                    Ok(None) => {
                        println!("[ASSET] CHƯA CÓ trong máy: {}", hash);
                    }
                    Err(e) => eprintln!("[ASSET ERROR] {}", e),
                }
            }
            "peers" => {
                let peers_map = peers_in_room.read().await;
                let rooms = fsd.active_rooms.read().await;
                println!("=== PEERS TRONG PHÒNG ({} peer khác) ===", peers_map.len());
                println!("  [ME] {} ({})", display_name, my_peer_id);
                for (id, presence_opt) in peers_map.iter() {
                    let role_str = rooms
                        .get(&topic_id)
                        .map(|s| format!("{:?}", FSDCore::get_peer_role_from_doc(&s.doc, id)))
                        .unwrap_or_else(|| "Unknown".to_string());

                    match presence_opt {
                        Some(p) => println!(
                            "  - {} ({}) | màu {} | role: {}",
                            p.display_name, id, p.color, role_str
                        ),
                        None => println!("  - (chưa có presence) ({}) | role: {}", id, role_str),
                    }
                }
            }
            "show" => {
                let rooms = fsd.active_rooms.read().await;
                if let Some(session) = rooms.get(&topic_id) {
                    let cur_map = cursors.read().await;
                    let peers_map = peers_in_room.read().await;
                    let my_role =
                        FSDCore::get_peer_role_from_doc(&session.doc, &my_peer_id.to_string());
                    println!("[MY ROLE] {:?}", my_role);
                    println!("[ONLINE PEERS] {} peer khác: {:?}", peers_map.len(), peers_map.keys().collect::<Vec<_>>());
                    println!(
                        "[SHEETS] {:?}",
                        session.doc.get_map("sheets").get_deep_value()
                    );
                    println!(
                        "[PERMS] {:?}",
                        session.doc.get_map("permissions").get_deep_value()
                    );
                    println!("[CURSORS] {:?}", *cur_map);
                }
            }
            "quit" => break,
            _ => println!("Lệnh không hợp lệ."),
        }
    }

    // close_room tự hủy lịch auto-save và ghi đè file .fsd xuống ổ cứng
    fsd.close_room(&topic_id).await;
    fsd.router.shutdown().await?;

    Ok(())
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}