#![allow(clippy::module_inception)]

mod core;
pub mod merge_conflict;
mod protocol;
mod types;

pub use core::{FSDCore, RoomDocumentState, RoomTabState};
pub use merge_conflict::{
    apply_conflict_resolutions, collect_tab_ids, detect_all_conflicts, detect_node_conflicts,
    display_node_name, extract_nodes_map_at_frontiers, extract_nodes_map_from_doc,
    extract_three_way_nodes, flatten_node_fields, json_values_equal, make_conflict_id,
    ConflictKind, ConflictResolution, ConflictResolutionEntry, NodeConflict,
};
pub use types::{ComponentInput, CoreEvent, PeerPresence, RoomInvite, RoomRole};