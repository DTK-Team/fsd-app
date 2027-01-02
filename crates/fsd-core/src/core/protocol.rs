use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use iroh::{EndpointId, SecretKey, Signature};
use iroh_gossip::TopicId;
use serde::{Deserialize, Serialize};

use crate::core::types::{CursorUpdate, PeerPresence};

pub const MSG_DELTA: u8 = 1;
pub const MSG_SYNC_REQ: u8 = 2;
pub const MSG_SYNC_RES: u8 = 3;
pub const MSG_PRESENCE: u8 = 4;
pub const MSG_CURSOR: u8 = 5;
pub const MSG_ROOM_CLOSED: u8 = 6;

const PRESENCE_SIGN_DOMAIN: &[u8] = b"fsd-presence-v1";
const CURSOR_SIGN_DOMAIN: &[u8] = b"fsd-cursor-v1";
const ROOM_CLOSED_SIGN_DOMAIN: &[u8] = b"fsd-room-closed-v1";

static PRESENCE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize)]
struct PresenceWire<'a> {
    #[serde(flatten)]
    presence: &'a PeerPresence,
    // Tránh iroh-gossip (Plumtree) loại bỏ gói Presence giống hệt nhau trong 90 giây theo blake3 hash
    seq: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sig: Option<String>,
}

#[derive(Serialize)]
struct CursorWire<'a> {
    #[serde(flatten)]
    cursor: &'a CursorUpdate,
    #[serde(skip_serializing_if = "Option::is_none")]
    sig: Option<String>,
}

#[derive(Serialize)]
struct RoomClosedWire<'a> {
    owner_peer_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
    sig: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DecodedPresence {
    #[serde(flatten)]
    pub presence: PeerPresence,
    #[serde(default)]
    pub seq: Option<String>,
    #[serde(default)]
    pub sig: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DecodedCursor {
    #[serde(flatten)]
    pub cursor: CursorUpdate,
    #[serde(default)]
    pub sig: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DecodedRoomClosed {
    pub owner_peer_id: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub sig: Option<String>,
}

pub enum Packet {
    Delta(Vec<u8>),
    SyncReq(Vec<u8>),
    SyncRes(Vec<u8>),
    Presence(DecodedPresence),
    Cursor(DecodedCursor),
    RoomClosed(DecodedRoomClosed),
}

fn push_len_prefixed_str(buf: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_opt_str(buf: &mut Vec<u8>, value: Option<&str>) {
    match value {
        Some(s) => {
            buf.push(1);
            push_len_prefixed_str(buf, s);
        }
        None => buf.push(0),
    }
}

fn normalized_f64_bits(value: f64) -> [u8; 8] {
    if value == 0.0 {
        0.0f64.to_bits().to_le_bytes()
    } else {
        value.to_bits().to_le_bytes()
    }
}

fn presence_signing_bytes(topic_id: &TopicId, presence: &PeerPresence, seq: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(PRESENCE_SIGN_DOMAIN);
    buf.extend_from_slice(topic_id.as_bytes());
    push_len_prefixed_str(&mut buf, &presence.peer_id);
    push_len_prefixed_str(&mut buf, &presence.display_name);
    push_len_prefixed_str(&mut buf, &presence.color);
    buf.push(u8::from(presence.in_editor));
    push_len_prefixed_str(&mut buf, seq);
    buf
}

fn cursor_signing_bytes(topic_id: &TopicId, cursor: &CursorUpdate) -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(CURSOR_SIGN_DOMAIN);
    buf.extend_from_slice(topic_id.as_bytes());
    push_len_prefixed_str(&mut buf, &cursor.peer_id);
    buf.extend_from_slice(&normalized_f64_bits(cursor.x));
    buf.extend_from_slice(&normalized_f64_bits(cursor.y));
    push_opt_str(&mut buf, cursor.sheet_id.as_deref());
    buf.push(match cursor.is_ai {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
    push_opt_str(&mut buf, cursor.peer_name.as_deref());
    buf.extend_from_slice(&(cursor.selected_ids.len() as u32).to_le_bytes());
    for id in &cursor.selected_ids {
        push_len_prefixed_str(&mut buf, id);
    }
    buf.extend_from_slice(&cursor.seq.to_le_bytes());
    buf
}

fn encode_sig_hex(sig: &Signature) -> String {
    let bytes = sig.to_bytes();
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn decode_sig_hex(hex: &str) -> Result<Signature> {
    let trimmed = hex.trim();
    if trimmed.len() != Signature::LENGTH * 2 {
        bail!("invalid signature hex length: {}", trimmed.len());
    }
    let mut bytes = [0u8; Signature::LENGTH];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&trimmed[i * 2..i * 2 + 2], 16)
            .context("invalid signature hex byte")?;
    }
    Ok(Signature::from_bytes(&bytes))
}

impl DecodedPresence {
    /// Xác thực chữ ký Ed25519 của gói Presence:
    /// - `Ok(Some(author))` nếu có chữ ký hợp lệ khớp `presence.peer_id` và `topic_id`.
    /// - `Ok(None)` nếu gói cũ không có chữ ký.
    /// - `Err(_)` nếu chữ ký sai hoặc `peer_id` không hợp lệ.
    pub fn verify_author(&self, topic_id: &TopicId) -> Result<Option<EndpointId>> {
        let Some(ref sig_hex) = self.sig else {
            return Ok(None);
        };
        let seq = self
            .seq
            .as_deref()
            .filter(|s| !s.is_empty())
            .context("signed presence missing seq")?;
        let author =
            EndpointId::from_str(self.presence.peer_id.trim()).context("invalid presence peer_id")?;
        let sig = decode_sig_hex(sig_hex)?;
        let transcript = presence_signing_bytes(topic_id, &self.presence, seq);
        author
            .verify(&transcript, &sig)
            .context("invalid presence signature")?;
        Ok(Some(author))
    }

    /// Phân tích chuỗi `seq` dạng `"{ts_nanos}-{counter}"` để bỏ qua gói Presence cũ/trùng khi relay.
    pub fn parsed_seq(&self) -> Option<(u128, u64)> {
        let (ts, num) = self.seq.as_deref()?.split_once('-')?;
        Some((ts.parse().ok()?, num.parse().ok()?))
    }
}

impl DecodedCursor {
    /// Xác thực chữ ký Ed25519 của gói Cursor tương tự `DecodedPresence`.
    pub fn verify_author(&self, topic_id: &TopicId) -> Result<Option<EndpointId>> {
        let Some(ref sig_hex) = self.sig else {
            return Ok(None);
        };
        let author =
            EndpointId::from_str(self.cursor.peer_id.trim()).context("invalid cursor peer_id")?;
        let sig = decode_sig_hex(sig_hex)?;
        let transcript = cursor_signing_bytes(topic_id, &self.cursor);
        author
            .verify(&transcript, &sig)
            .context("invalid cursor signature")?;
        Ok(Some(author))
    }
}

fn next_presence_seq() -> String {
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq_num = PRESENCE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{now_nanos}-{seq_num}")
}

pub fn encode_signed_cursor(
    topic_id: &TopicId,
    secret_key: &SecretKey,
    cursor: &CursorUpdate,
) -> Result<Bytes> {
    let sig = secret_key.sign(&cursor_signing_bytes(topic_id, cursor));
    let wire = CursorWire {
        cursor,
        sig: Some(encode_sig_hex(&sig)),
    };
    let json = serde_json::to_vec(&wire).context("serialize signed CursorUpdate failed")?;
    Ok(encode_raw(MSG_CURSOR, &json))
}

pub fn encode_raw(tag: u8, payload: &[u8]) -> Bytes {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(tag);
    buf.extend_from_slice(payload);
    Bytes::from(buf)
}

#[cfg(test)]
pub fn encode_presence(presence: &PeerPresence) -> Result<Bytes> {
    let wire = PresenceWire {
        presence,
        seq: next_presence_seq(),
        sig: None,
    };
    let json = serde_json::to_vec(&wire).context("serialize PeerPresence failed")?;
    Ok(encode_raw(MSG_PRESENCE, &json))
}

pub fn encode_signed_presence(
    topic_id: &TopicId,
    secret_key: &SecretKey,
    presence: &PeerPresence,
) -> Result<Bytes> {
    let seq = next_presence_seq();
    let sig = secret_key.sign(&presence_signing_bytes(topic_id, presence, &seq));
    let wire = PresenceWire {
        presence,
        seq,
        sig: Some(encode_sig_hex(&sig)),
    };
    let json = serde_json::to_vec(&wire).context("serialize signed PeerPresence failed")?;
    Ok(encode_raw(MSG_PRESENCE, &json))
}

fn room_closed_signing_bytes(
    topic_id: &TopicId,
    owner_peer_id: &str,
    reason: Option<&str>,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(ROOM_CLOSED_SIGN_DOMAIN);
    buf.extend_from_slice(topic_id.as_bytes());
    push_len_prefixed_str(&mut buf, owner_peer_id);
    push_opt_str(&mut buf, reason);
    buf
}

impl DecodedRoomClosed {
    /// Bắt buộc có chữ ký Ed25519 hợp lệ khớp `owner_peer_id` và `topic_id` để chống giả mạo đóng phòng.
    pub fn verify_owner(&self, topic_id: &TopicId) -> Result<EndpointId> {
        let sig_hex = self
            .sig
            .as_deref()
            .filter(|s| !s.is_empty())
            .context("room closed packet missing signature")?;
        let owner = EndpointId::from_str(self.owner_peer_id.trim())
            .context("invalid room closed owner_peer_id")?;
        let sig = decode_sig_hex(sig_hex)?;
        let transcript =
            room_closed_signing_bytes(topic_id, &self.owner_peer_id, self.reason.as_deref());
        owner
            .verify(&transcript, &sig)
            .context("invalid room closed signature")?;
        Ok(owner)
    }
}

pub fn encode_signed_room_closed(
    topic_id: &TopicId,
    secret_key: &SecretKey,
    owner_peer_id: &str,
    reason: Option<&str>,
) -> Result<Bytes> {
    let sig = secret_key.sign(&room_closed_signing_bytes(topic_id, owner_peer_id, reason));
    let wire = RoomClosedWire {
        owner_peer_id,
        reason,
        sig: encode_sig_hex(&sig),
    };
    let json = serde_json::to_vec(&wire).context("serialize signed RoomClosed failed")?;
    Ok(encode_raw(MSG_ROOM_CLOSED, &json))
}

pub fn decode_packet(raw: &[u8]) -> Result<Packet> {
    let (&tag, payload) = raw.split_first().context("empty gossip packet")?;
    match tag {
        MSG_DELTA => Ok(Packet::Delta(payload.to_vec())),
        MSG_SYNC_REQ => Ok(Packet::SyncReq(payload.to_vec())),
        MSG_SYNC_RES => Ok(Packet::SyncRes(payload.to_vec())),
        MSG_PRESENCE => {
            let presence =
                serde_json::from_slice(payload).context("deserialize PeerPresence failed")?;
            Ok(Packet::Presence(presence))
        }
        MSG_CURSOR => {
            let cursor =
                serde_json::from_slice(payload).context("deserialize CursorUpdate failed")?;
            Ok(Packet::Cursor(cursor))
        }
        MSG_ROOM_CLOSED => {
            let closed =
                serde_json::from_slice(payload).context("deserialize RoomClosed failed")?;
            Ok(Packet::RoomClosed(closed))
        }
        other => bail!("unknown packet tag: {}", other),
    }
}
