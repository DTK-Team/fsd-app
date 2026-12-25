use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use serde::Serialize;

use crate::core::types::{CursorUpdate, PeerPresence};

pub const MSG_DELTA: u8 = 1;
pub const MSG_SYNC_REQ: u8 = 2;
pub const MSG_SYNC_RES: u8 = 3;
pub const MSG_PRESENCE: u8 = 4;
pub const MSG_CURSOR: u8 = 5;

static PRESENCE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize)]
struct PresenceWire<'a> {
    #[serde(flatten)]
    presence: &'a PeerPresence,
    // Tránh iroh-gossip (Plumtree) loại bỏ gói Presence giống hệt nhau trong 90 giây theo blake3 hash
    seq: String,
}

pub enum Packet {
    Delta(Vec<u8>),
    SyncReq(Vec<u8>),
    SyncRes(Vec<u8>),
    Presence(PeerPresence),
    Cursor(CursorUpdate),
}

pub fn encode_cursor(cursor: &CursorUpdate) -> Result<Bytes> {
    let json = serde_json::to_vec(cursor).context("serialize CursorUpdate failed")?;
    Ok(encode_raw(MSG_CURSOR, &json))
}

pub fn encode_raw(tag: u8, payload: &[u8]) -> Bytes {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(tag);
    buf.extend_from_slice(payload);
    Bytes::from(buf)
}

pub fn encode_presence(presence: &PeerPresence) -> Result<Bytes> {
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq_num = PRESENCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let wire = PresenceWire {
        presence,
        seq: format!("{now_nanos}-{seq_num}"),
    };
    let json = serde_json::to_vec(&wire).context("serialize PeerPresence failed")?;
    Ok(encode_raw(MSG_PRESENCE, &json))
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
        other => bail!("unknown packet tag: {}", other),
    }
}
