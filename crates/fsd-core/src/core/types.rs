use iroh::EndpointId;
use iroh_gossip::TopicId;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerPresence {
    pub peer_id: String,
    pub display_name: String,
    pub color: String,
    #[serde(default = "default_true")]
    pub in_editor: bool,
}

use serde_json::Value as JsonValue;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentInput {
    pub id: String,
    pub props: JsonValue, // Ví dụ: { "type": "rect", "x": 100, "y": 200, "color": "#fff" }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorUpdate {
    pub peer_id: String,
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_ai: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_name: Option<String>,
    /// Khối người này đang chọn; người khác không được thao tác trên chúng.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected_ids: Vec<String>,
    /// Số thứ tự tăng dần để phía nhận bỏ qua gói con trỏ cũ đến trễ (chống giật lùi).
    #[serde(default)]
    pub seq: u64,
}

#[derive(Debug, Clone)]
pub enum CoreEvent {
    PeerJoined {
        topic_id: TopicId,
        peer_id: EndpointId,
    },
    PeerLeft {
        topic_id: TopicId,
        peer_id: EndpointId,
    },
    PresenceUpdated {
        topic_id: TopicId,
        presence: PeerPresence,
    },
    DeltaApplied {
        topic_id: TopicId,
        from: EndpointId,
    },
    SyncError {
        topic_id: TopicId,
        message: String,
    },
    CursorMoved {
        topic_id: TopicId,
        cursor: CursorUpdate,
    },
    AssetReady {
        topic_id: TopicId,
        hash: String,
    },
    AssetError {
        topic_id: TopicId,
        hash: String,
        message: String,
    },
    RoleChanged {
        topic_id: TopicId,
        peer_id: String,
        new_role: RoomRole,
    },
    ConflictsDetected {
        topic_id: TopicId,
        conflicts: Vec<fsd_contract::NodeConflict>,
    },
    ConflictsResolved {
        topic_id: TopicId,
        remaining: Vec<fsd_contract::NodeConflict>,
        resolved_count: usize,
        resolved_by: String,
        resolver_name: String,
        concurrent: bool,
    },
    RoomRecovered {
        topic_id: TopicId,
        source: String,
        wal_frames_replayed: usize,
        wal_truncated: bool,
        quarantined_files: Vec<String>,
    },
    RoomClosed {
        topic_id: TopicId,
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomRole {
    Owner,
    Editor,
    ReadOnly,
    Kicked
}

impl RoomRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoomRole::Owner => "owner",
            RoomRole::Editor => "editor",
            RoomRole::ReadOnly => "readonly",
            RoomRole::Kicked => "kicked",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "owner" => RoomRole::Owner,
            "editor" => RoomRole::Editor,
            "kicked" | "banned" => RoomRole::Kicked,
            _ => RoomRole::ReadOnly, // Mặc định luôn là ReadOnly
        }
    }

    pub fn can_edit(&self) -> bool {
        matches!(self, RoomRole::Owner | RoomRole::Editor)
    }

    pub fn is_kicked(&self) -> bool {
        matches!(self, RoomRole::Kicked)
    }
}

pub const INVITE_PREFIX: &str = "fsd-invite:";
const INVITE_VERSION: u8 = 1;
const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInvite {
    pub topic_id: TopicId,
    pub bootstrap_peers: Vec<EndpointId>,
}

impl RoomInvite {
    /// Mã hóa gọn `RoomInvite` thành chuỗi `fsd-invite:<base64url>` không padding.
    pub fn encode_compact(&self) -> anyhow::Result<String> {
        let peer_count = u8::try_from(self.bootstrap_peers.len())
            .map_err(|_| anyhow::anyhow!("too many bootstrap peers (max 255)"))?;
        let mut bytes = Vec::with_capacity(2 + 32 + self.bootstrap_peers.len() * 32);
        bytes.push(INVITE_VERSION);
        bytes.push(peer_count);
        bytes.extend_from_slice(self.topic_id.as_bytes());
        for peer in &self.bootstrap_peers {
            bytes.extend_from_slice(peer.as_bytes());
        }
        Ok(format!("{INVITE_PREFIX}{}", base64url_encode(&bytes)))
    }

    /// Giải mã chuỗi `fsd-invite:<base64url>` hoặc JSON `RoomInvite` cũ để tương thích ngược.
    pub fn decode(input: &str) -> anyhow::Result<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            anyhow::bail!("invite code is empty");
        }
        if let Some(encoded) = trimmed.strip_prefix(INVITE_PREFIX) {
            let bytes = base64url_decode(encoded)?;
            if bytes.len() < 34 {
                anyhow::bail!("invalid invite code length");
            }
            if bytes[0] != INVITE_VERSION {
                anyhow::bail!("unsupported invite code version: {}", bytes[0]);
            }
            let peer_count = bytes[1] as usize;
            let expected_len = 34usize
                .checked_add(
                    peer_count
                        .checked_mul(32)
                        .ok_or_else(|| anyhow::anyhow!("invalid bootstrap peer count"))?,
                )
                .ok_or_else(|| anyhow::anyhow!("invalid invite code length"))?;
            if bytes.len() != expected_len {
                anyhow::bail!("invalid invite code length");
            }
            let topic_bytes: [u8; 32] = bytes[2..34]
                .try_into()
                .map_err(|_| anyhow::anyhow!("invalid topic id bytes"))?;
            let mut bootstrap_peers = Vec::with_capacity(peer_count);
            for i in 0..peer_count {
                let start = 34 + i * 32;
                let peer_bytes: [u8; 32] = bytes[start..start + 32]
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("invalid peer id bytes"))?;
                bootstrap_peers.push(
                    EndpointId::from_bytes(&peer_bytes)
                        .map_err(|e| anyhow::anyhow!("invalid bootstrap peer id: {e}"))?,
                );
            }
            return Ok(Self {
                topic_id: TopicId::from_bytes(topic_bytes),
                bootstrap_peers,
            });
        }
        serde_json::from_str::<Self>(trimmed).map_err(|e| anyhow::anyhow!("invalid invite code: {e}"))
    }
}

fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(BASE64URL_ALPHABET[(n & 0x3f) as usize] as char);
        }
    }
    out
}

fn base64url_val(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
        b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn base64url_decode(input: &str) -> anyhow::Result<Vec<u8>> {
    let clean = input.trim_end_matches('=').as_bytes();
    if clean.len() % 4 == 1 {
        anyhow::bail!("invalid base64url length");
    }
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    for chunk in clean.chunks(4) {
        let v0 = base64url_val(chunk[0]).ok_or_else(|| anyhow::anyhow!("invalid base64url char"))?;
        let v1 = base64url_val(chunk[1]).ok_or_else(|| anyhow::anyhow!("invalid base64url char"))?;
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if chunk.len() > 2 {
            let v2 =
                base64url_val(chunk[2]).ok_or_else(|| anyhow::anyhow!("invalid base64url char"))?;
            out.push((((v1 & 0x0f) << 4) | (v2 >> 2)) as u8);
            if chunk.len() > 3 {
                let v3 = base64url_val(chunk[3])
                    .ok_or_else(|| anyhow::anyhow!("invalid base64url char"))?;
                out.push((((v2 & 0x03) << 6) | v3) as u8);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod invite_tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn roundtrip_compact_and_legacy_json_invite() {
        let topic_bytes: [u8; 32] = [
            251, 254, 167, 65, 9, 216, 77, 177, 79, 248, 71, 82, 149, 51, 188, 69, 90, 31, 201,
            41, 200, 5, 25, 248, 73, 122, 61, 208, 102, 152, 141, 62,
        ];
        let peer = EndpointId::from_str(
            "36b9314345754f34b82be18d94e7d68e874528057c55ae2dcc353b9bbb960a2f",
        )
        .expect("valid endpoint id");
        let invite = RoomInvite {
            topic_id: TopicId::from_bytes(topic_bytes),
            bootstrap_peers: vec![peer],
        };

        let compact = invite.encode_compact().expect("encode compact");
        assert!(compact.starts_with(INVITE_PREFIX));
        assert_eq!(compact.len(), INVITE_PREFIX.len() + 88);

        let decoded_compact = RoomInvite::decode(&compact).expect("decode compact");
        assert_eq!(decoded_compact.topic_id, invite.topic_id);
        assert_eq!(decoded_compact.bootstrap_peers, invite.bootstrap_peers);

        let legacy_json = serde_json::to_string(&invite).expect("serialize legacy json");
        let decoded_legacy = RoomInvite::decode(&legacy_json).expect("decode legacy json");
        assert_eq!(decoded_legacy.topic_id, invite.topic_id);
        assert_eq!(decoded_legacy.bootstrap_peers, invite.bootstrap_peers);

        assert!(RoomInvite::decode("").is_err());
        assert!(RoomInvite::decode("fsd-invite:not-valid").is_err());
        assert!(RoomInvite::decode("not-an-invite").is_err());
    }
}