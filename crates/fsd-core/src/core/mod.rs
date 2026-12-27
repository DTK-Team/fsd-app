#![allow(clippy::module_inception)]

mod core;
pub mod merge_conflict;
mod protocol;
mod types;

pub use core::{FSDCore, RoomDocumentState, RoomSnapshotRecord, RoomTabState};
pub use merge_conflict::{
    CONFLICT_RESOLUTIONS_MAP, ConflictAnalysis, ConflictKind, ConflictResolution,
    ConflictResolutionEntry, ConflictResolutionStamp, NodeConflict, analyze_incoming_conflicts,
    apply_conflict_resolutions, collect_tab_ids, detect_all_conflicts, detect_node_conflicts,
    display_node_name, extract_nodes_map_at_frontiers, extract_nodes_map_from_doc,
    extract_three_way_nodes, flatten_node_fields, json_values_equal, make_conflict_id,
    parse_resolution_stamp, read_resolution_stamps, write_conflict_resolution_stamps,
};
pub use types::{ComponentInput, CoreEvent, CursorUpdate, PeerPresence, RoomInvite, RoomRole};