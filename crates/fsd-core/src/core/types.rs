use iroh::EndpointId;
use iroh_gossip::TopicId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerPresence {
    pub peer_id: String,
    pub display_name: String,
    pub color: String,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomRole {
    Owner,
    Editor,
    ReadOnly,
}

impl RoomRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoomRole::Owner => "owner",
            RoomRole::Editor => "editor",
            RoomRole::ReadOnly => "readonly",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "owner" => RoomRole::Owner,
            "editor" => RoomRole::Editor,
            _ => RoomRole::ReadOnly, // Mặc định luôn là ReadOnly
        }
    }

    pub fn can_edit(&self) -> bool {
        matches!(self, RoomRole::Owner | RoomRole::Editor)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInvite {
    pub topic_id: TopicId,
    pub bootstrap_peers: Vec<EndpointId>,
}