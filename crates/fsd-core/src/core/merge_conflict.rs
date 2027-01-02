use std::collections::{BTreeMap, BTreeSet};

pub use fsd_contract::{
    ConflictKind, ConflictResolution, ConflictResolutionEntry, NodeConflict,
};
use loro::{EncodedBlobMode, Frontiers, LoroDoc, LoroMap, LoroValue};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};

/// Root `LoroMap` key storing atomic JSON resolution stamps per `conflict_id`.
/// Synchronizing resolution stamps inside `LoroDoc` ensures every peer automatically
/// closes its conflict modal (including on `AutoMergeAll`) and suppresses ping-pong
/// conflicts when two editors resolve simultaneously.
pub const CONFLICT_RESOLUTIONS_MAP: &str = "_conflict_resolutions";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictResolutionStamp {
    pub resolved_by: String,
    pub resolver_name: String,
    pub resolved_at: u64,
    pub nonce: u64,
    pub mode: String,
}

#[derive(Debug, Default)]
pub struct ConflictAnalysis {
    /// True conflicts to present to an editor (excludes simultaneous-resolve ping-pong).
    pub conflicts: Vec<NodeConflict>,
    /// Conflict IDs where both local and remote wrote a fresh resolution stamp since
    /// the common ancestor (true simultaneous resolve race).
    pub concurrent_resolved_ids: BTreeSet<String>,
}

/// Read all resolution stamps from `LoroMap("_conflict_resolutions")` as raw JSON strings.
pub fn read_resolution_stamps(doc: &LoroDoc) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let LoroValue::Map(entries) = doc.get_map(CONFLICT_RESOLUTIONS_MAP).get_value() {
        for (key, value) in entries.iter() {
            if let LoroValue::String(s) = value {
                out.insert(key.clone(), s.as_str().to_string());
            }
        }
    }
    out
}

/// Parse a raw JSON resolution stamp written by `write_conflict_resolution_stamps`.
pub fn parse_resolution_stamp(raw: &str) -> Option<ConflictResolutionStamp> {
    serde_json::from_str::<ConflictResolutionStamp>(raw).ok()
}

/// Write atomic JSON resolution stamps into `LoroMap("_conflict_resolutions")` and commit.
/// Returns the number of stamps written.
pub fn write_conflict_resolution_stamps(
    doc: &LoroDoc,
    conflict_ids: &[String],
    stamp: &ConflictResolutionStamp,
) -> anyhow::Result<usize> {
    if conflict_ids.is_empty() {
        return Ok(0);
    }
    let raw = serde_json::to_string(stamp)?;
    let map = doc.get_map(CONFLICT_RESOLUTIONS_MAP);
    for id in conflict_ids {
        map.insert(id, raw.as_str())?;
    }
    doc.commit();
    Ok(conflict_ids.len())
}

/// Tạo mã định danh conflict ổn định, deterministic.
pub fn make_conflict_id(tab_id: Option<&str>, node_id: &str, field: &str) -> String {
    let scope = tab_id.unwrap_or("root");
    format!("{scope}:{node_id}:{field}")
}

/// Lấy tên hiển thị thân thiện cho node trên UI Diff View.
pub fn display_node_name(node: &JsonValue, node_id: &str) -> String {
    node.get("name")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| node_id.to_string())
}

/// Đọc toàn bộ `ShapeNode` JSON trong `LoroMap("nodes")` (hoặc `tabs[tab_id].nodes`).
pub fn extract_nodes_map_from_doc(
    doc: &LoroDoc,
    tab_id: Option<&str>,
) -> BTreeMap<String, JsonValue> {
    let deep_value = match tab_id {
        None => doc.get_map("nodes").get_deep_value(),
        Some(tid) => {
            let tabs = doc.get_map("tabs");
            let Some(tab_map) = tabs
                .get(tid)
                .and_then(|v| v.into_container().ok())
                .and_then(|c| c.into_map().ok())
            else {
                return BTreeMap::new();
            };
            let Some(nodes_map) = tab_map
                .get("nodes")
                .and_then(|v| v.into_container().ok())
                .and_then(|c| c.into_map().ok())
            else {
                return BTreeMap::new();
            };
            nodes_map.get_deep_value()
        }
    };

    let Ok(JsonValue::Object(obj)) = serde_json::to_value(deep_value) else {
        return BTreeMap::new();
    };
    obj.into_iter()
        .filter(|(_, value)| value.is_object())
        .collect()
}

/// Đọc map node tại 1 mốc `Frontiers` mà không làm thay đổi trạng thái hiện tại của `doc`.
pub fn extract_nodes_map_at_frontiers(
    doc: &LoroDoc,
    frontiers: &Frontiers,
    tab_id: Option<&str>,
) -> anyhow::Result<BTreeMap<String, JsonValue>> {
    if frontiers.is_empty() {
        return Ok(BTreeMap::new());
    }
    let forked = doc.fork_at(frontiers)?;
    Ok(extract_nodes_map_from_doc(&forked, tab_id))
}

/// Làm phẳng node JSON thành map `dotted.field -> value` (vd: `style.fill -> "#FF0000"`).
/// Bỏ qua `id` vì `id` là khóa chính của node.
pub fn flatten_node_fields(node: &JsonValue) -> BTreeMap<String, JsonValue> {
    fn visit(prefix: &str, value: &JsonValue, out: &mut BTreeMap<String, JsonValue>) {
        match value {
            JsonValue::Object(map) => {
                for (k, v) in map {
                    let key = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    if v.is_object() {
                        visit(&key, v, out);
                    } else {
                        out.insert(key, v.clone());
                    }
                }
            }
            _ => {
                if !prefix.is_empty() {
                    out.insert(prefix.to_string(), value.clone());
                }
            }
        }
    }

    let mut out = BTreeMap::new();
    if let JsonValue::Object(obj) = node {
        for (k, v) in obj {
            if k == "id" {
                continue;
            }
            if v.is_object() {
                visit(k, v, &mut out);
            } else {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// So sánh 2 `JsonValue` ổn định với số (`1` == `1.0`).
pub fn json_values_equal(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(na), JsonValue::Number(nb)) => {
            if let (Some(fa), Some(fb)) = (na.as_f64(), nb.as_f64()) {
                fa == fb
            } else {
                na == nb
            }
        }
        (JsonValue::Array(aa), JsonValue::Array(ab)) => {
            aa.len() == ab.len() && aa.iter().zip(ab.iter()).all(|(x, y)| json_values_equal(x, y))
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

type ThreeWayNodes = (
    BTreeMap<String, JsonValue>,
    BTreeMap<String, JsonValue>,
    BTreeMap<String, JsonValue>,
);

/// Tách 3 bản `(ancestor, local, remote)` trước khi gọi `doc.import(remote_bytes)` trên bản thật.
/// Trả về `Ok(None)` nếu gói `remote_bytes` chỉ là fast-forward (không có chỉnh sửa đồng thời).
pub fn extract_three_way_nodes(
    local_doc: &LoroDoc,
    remote_bytes: &[u8],
    tab_id: Option<&str>,
) -> anyhow::Result<Option<ThreeWayNodes>> {
    let meta = LoroDoc::decode_import_blob_meta(remote_bytes, false)?;
    let local_frontiers = local_doc.oplog_frontiers();
    let local_vv = local_doc.oplog_vv();

    let (ancestor_nodes, remote_nodes) = match meta.mode {
        EncodedBlobMode::Snapshot
        | EncodedBlobMode::OutdatedSnapshot
        | EncodedBlobMode::ShallowSnapshot => {
            let remote_doc = LoroDoc::new();
            remote_doc.import(remote_bytes)?;
            let remote_vv = remote_doc.oplog_vv();
            if local_vv == remote_vv {
                return Ok(None);
            }
            let common_vv = local_vv.intersection(&remote_vv);
            let ancestor_frontiers = local_doc.vv_to_frontiers(&common_vv);
            if ancestor_frontiers == local_frontiers {
                return Ok(None);
            }
            let ancestor = extract_nodes_map_at_frontiers(local_doc, &ancestor_frontiers, tab_id)?;
            let remote = extract_nodes_map_from_doc(&remote_doc, tab_id);
            (ancestor, remote)
        }
        EncodedBlobMode::Updates | EncodedBlobMode::OutdatedRle => {
            let ancestor_frontiers = meta.start_frontiers;
            if ancestor_frontiers == local_frontiers {
                return Ok(None);
            }
            // Nếu local không chứa mốc start_frontiers (thiếu lịch sử / shallow), không đoán bừa conflict.
            let Ok(Some(ancestor_vv)) = local_doc.try_frontiers_to_vv(&ancestor_frontiers) else {
                return Ok(None);
            };
            let _ = ancestor_vv;
            let ancestor = extract_nodes_map_at_frontiers(local_doc, &ancestor_frontiers, tab_id)?;
            let remote_doc = if ancestor_frontiers.is_empty() {
                LoroDoc::new()
            } else {
                local_doc.fork_at(&ancestor_frontiers)?
            };
            remote_doc.import(remote_bytes)?;
            let remote = extract_nodes_map_from_doc(&remote_doc, tab_id);
            (ancestor, remote)
        }
    };

    let local_nodes = extract_nodes_map_from_doc(local_doc, tab_id);
    Ok(Some((ancestor_nodes, local_nodes, remote_nodes)))
}

/// Thu thập toàn bộ danh sách `tab_id` hiện có trong cả `local_doc` lẫn `remote_bytes`.
pub fn collect_tab_ids(local_doc: &LoroDoc, remote_bytes: &[u8]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let collect_from = |doc: &LoroDoc, out: &mut BTreeSet<String>| {
        if let LoroValue::Map(entries) = doc.get_map("tabs").get_value() {
            for key in entries.keys() {
                out.insert(key.clone());
            }
        }
    };
    collect_from(local_doc, &mut ids);
    let staging = local_doc.fork();
    if staging.import(remote_bytes).is_ok() {
        collect_from(&staging, &mut ids);
    }
    ids
}

fn collect_tab_ids_from_doc(doc: &LoroDoc, out: &mut BTreeSet<String>) {
    if let LoroValue::Map(entries) = doc.get_map("tabs").get_value() {
        for key in entries.keys() {
            out.insert(key.clone());
        }
    }
}

/// Single-pass 3-way conflict analysis across root `nodes`, all tabs, and `_conflict_resolutions`.
/// Decodes `remote_bytes` and constructs `ancestor`/`remote` docs at most once
/// instead of forking per tab, exits early on fast-forward or already-merged blobs,
/// and suppresses ping-pong conflicts when two peers resolve the same conflict simultaneously.
pub fn analyze_incoming_conflicts(
    local_doc: &LoroDoc,
    remote_bytes: &[u8],
) -> anyhow::Result<ConflictAnalysis> {
    if remote_bytes.is_empty() {
        return Ok(ConflictAnalysis::default());
    }
    let meta = LoroDoc::decode_import_blob_meta(remote_bytes, false)?;
    let local_frontiers = local_doc.oplog_frontiers();
    let local_vv = local_doc.oplog_vv();

    let (ancestor_doc, remote_doc) = match meta.mode {
        EncodedBlobMode::Snapshot
        | EncodedBlobMode::OutdatedSnapshot
        | EncodedBlobMode::ShallowSnapshot => {
            let remote_doc = LoroDoc::new();
            remote_doc.import(remote_bytes)?;
            let remote_vv = remote_doc.oplog_vv();
            if local_vv == remote_vv {
                return Ok(ConflictAnalysis::default());
            }
            let common_vv = local_vv.intersection(&remote_vv);
            let ancestor_frontiers = local_doc.vv_to_frontiers(&common_vv);
            if ancestor_frontiers == local_frontiers {
                return Ok(ConflictAnalysis::default());
            }
            // Also skip when remote is strictly behind local (already merged).
            let remote_frontiers = remote_doc.oplog_frontiers();
            if ancestor_frontiers == remote_frontiers {
                return Ok(ConflictAnalysis::default());
            }
            let ancestor_doc = if ancestor_frontiers.is_empty() {
                None
            } else {
                Some(local_doc.fork_at(&ancestor_frontiers)?)
            };
            (ancestor_doc, remote_doc)
        }
        EncodedBlobMode::Updates | EncodedBlobMode::OutdatedRle => {
            let ancestor_frontiers = meta.start_frontiers;
            if ancestor_frontiers == local_frontiers {
                return Ok(ConflictAnalysis::default());
            }
            // Skip duplicate/already-applied updates immediately before forking.
            let Ok(Some(ancestor_vv)) = local_doc.try_frontiers_to_vv(&ancestor_frontiers) else {
                return Ok(ConflictAnalysis::default());
            };
            let _ = ancestor_vv;
            let ancestor_doc = if ancestor_frontiers.is_empty() {
                None
            } else {
                Some(local_doc.fork_at(&ancestor_frontiers)?)
            };
            let remote_doc = match &ancestor_doc {
                Some(anc) => anc.fork(),
                None => LoroDoc::new(),
            };
            remote_doc.import(remote_bytes)?;
            // If remote_bytes added nothing beyond ancestor, or local already has it all, skip.
            let remote_vv = remote_doc.oplog_vv();
            if remote_vv.iter().all(|(peer, cnt)| local_vv.get(peer).copied().unwrap_or(0) >= *cnt)
            {
                return Ok(ConflictAnalysis::default());
            }
            (ancestor_doc, remote_doc)
        }
    };

    let ancestor_stamps = ancestor_doc
        .as_ref()
        .map(read_resolution_stamps)
        .unwrap_or_default();
    let local_stamps = read_resolution_stamps(local_doc);
    let remote_stamps = read_resolution_stamps(&remote_doc);

    let mut concurrent_resolved_ids = BTreeSet::new();
    for (id, r_val) in &remote_stamps {
        let a_val = ancestor_stamps.get(id);
        let l_val = local_stamps.get(id);
        if Some(r_val) != a_val && l_val != a_val && l_val.is_some() {
            concurrent_resolved_ids.insert(id.clone());
        }
    }

    let mut all = Vec::new();
    let root_ancestor = ancestor_doc
        .as_ref()
        .map(|d| extract_nodes_map_from_doc(d, None))
        .unwrap_or_default();
    let root_local = extract_nodes_map_from_doc(local_doc, None);
    let root_remote = extract_nodes_map_from_doc(&remote_doc, None);
    all.extend(detect_node_conflicts(&root_ancestor, &root_local, &root_remote, None));

    let mut tab_ids = BTreeSet::new();
    collect_tab_ids_from_doc(local_doc, &mut tab_ids);
    collect_tab_ids_from_doc(&remote_doc, &mut tab_ids);
    for tab_id in tab_ids {
        let tab_ancestor = ancestor_doc
            .as_ref()
            .map(|d| extract_nodes_map_from_doc(d, Some(&tab_id)))
            .unwrap_or_default();
        let tab_local = extract_nodes_map_from_doc(local_doc, Some(&tab_id));
        let tab_remote = extract_nodes_map_from_doc(&remote_doc, Some(&tab_id));
        all.extend(detect_node_conflicts(
            &tab_ancestor,
            &tab_local,
            &tab_remote,
            Some(&tab_id),
        ));
    }

    if !concurrent_resolved_ids.is_empty() {
        all.retain(|c| {
            !concurrent_resolved_ids.contains(&c.id)
                && !concurrent_resolved_ids.contains(&make_conflict_id(
                    c.tab_id.as_deref(),
                    &c.node_id,
                    "*",
                ))
        });
    }

    Ok(ConflictAnalysis {
        conflicts: all,
        concurrent_resolved_ids,
    })
}

/// Single-pass 3-way conflict detection across root `nodes` and all tabs.
pub fn detect_all_conflicts(
    local_doc: &LoroDoc,
    remote_bytes: &[u8],
) -> anyhow::Result<Vec<NodeConflict>> {
    Ok(analyze_incoming_conflicts(local_doc, remote_bytes)?.conflicts)
}

fn opt_json_eq(a: Option<&JsonValue>, b: Option<&JsonValue>) -> bool {
    match (a,b) {
        (Some(va),Some(vb)) => json_values_equal(va, vb),
        (None, None) => true,
        _ => false,
    }
}

/// Phát hiện xung đột 3-way thật ở mức `(node_id, field)` sau common ancestor.
pub fn detect_node_conflicts(
    ancestor: &BTreeMap<String, JsonValue>,
    local: &BTreeMap<String, JsonValue>,
    remote: &BTreeMap<String, JsonValue>,
    tab_id: Option<&str>,
) -> Vec<NodeConflict> {
    // Dùng BTreeSet để kết quả luôn có thứ tự deterministic theo (node_id,field).
    let node_ids: BTreeSet<&str> = ancestor 
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .map(String::as_str)
        .collect();

    let mut conflicts = Vec::new();
    let tab_owned = tab_id.map(str::to_string);

    for node_id in node_ids {
        match (ancestor.get(node_id),local.get(node_id),remote.get(node_id)) {
            // 1. cả hai bên đều còn node -> So sánh từng file đã flatten so với ancestor.
            (anc_opt, Some(l_node), Some(r_node)) => {
                let a_fields = anc_opt.map(flatten_node_fields).unwrap_or_default();
                let l_fields = flatten_node_fields(l_node);
                let r_fields = flatten_node_fields(r_node);

                let field_name: BTreeSet<&str> = a_fields
                    .keys()
                    .chain(l_fields.keys())
                    .chain(r_fields.keys())
                    .map(String::as_str)
                    .collect();

                let node_name = display_node_name(l_node,node_id);
                for field in field_name {
                    let a_val= a_fields.get(field);
                    let l_val = l_fields.get(field);
                    let r_val = r_fields.get(field);

                    let local_changed = !opt_json_eq(a_val, l_val);
                    let remote_changed = !opt_json_eq(a_val, r_val);
                    // Chỉ báo conflic khi cả 2 cùng sửa 1 field sang 2 giá trị khác nhau (tránh báo giả)
                    if local_changed && remote_changed && !opt_json_eq(l_val, r_val){
                        conflicts.push(NodeConflict{
                            id: make_conflict_id(tab_id, node_id, field),
                            node_id: node_id.to_string(),
                            node_name: node_name.clone(),
                            field: field.to_string(),
                            kind:ConflictKind::FieldModified,
                            local_value: l_val.cloned(),
                            remote_value: r_val.cloned(),
                            tab_id:tab_owned.clone()
                        });
                    }
                }
            }

            // 2. local sửa sao ancestor, nhưng remote đã xóa.
            (Some(a_node),Some(l_node),None) if !json_values_equal(a_node, l_node) => {
                conflicts.push(NodeConflict { 
                    id: make_conflict_id(tab_id, node_id, "*"), node_id: node_id.to_string(),
                    node_name: display_node_name(l_node, node_id), field: "*".to_string(),
                    kind: ConflictKind::EditVsDelete,
                    local_value: Some(l_node.clone()),
                    remote_value: None,
                    tab_id: tab_owned.clone()
                });
            }

            (Some(a_node),None,Some(r_node)) if !json_values_equal(a_node, r_node) =>{
                conflicts.push(NodeConflict { 
                    id: make_conflict_id(tab_id, node_id, "*"),
                    node_id: node_id.to_string(),
                    node_name: display_node_name(r_node, node_id),
                    field: "*".to_string(), 
                    kind: ConflictKind::DeleteVsEdit, 
                    local_value: None, 
                    remote_value: Some(r_node.clone()), 
                    tab_id: tab_owned.clone() 
                });
            }
            // Các trường hợp còn lại (1 bên thêm, 2 bên cùng xóa, xóa không kèm sửa) đều tự merge sạch.
            _ => {}
        }
    }
    conflicts
}

fn json_to_loro_value(val: JsonValue) -> LoroValue {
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
            LoroValue::List(arr.into_iter().map(json_to_loro_value).collect::<Vec<_>>().into())
        }
        JsonValue::Object(map) => LoroValue::Map(
            map.into_iter()
                .map(|(k, v)| (k, json_to_loro_value(v)))
                .collect::<std::collections::HashMap<_, _>>()
                .into(),
        ),
    }
}

fn write_object_to_loro_map(target: &LoroMap, obj: &JsonMap<String, JsonValue>) -> anyhow::Result<()> {
    for (k, v) in obj {
        if let JsonValue::Object(child_obj) = v {
            let child_map = target.ensure_mergeable_map(k)?;
            write_object_to_loro_map(&child_map, child_obj)?;
        } else {
            target.insert(k, json_to_loro_value(v.clone()))?;
        }
    }
    Ok(())
}

fn resolve_target_nodes_map(doc: &LoroDoc, tab_id: Option<&str>) -> anyhow::Result<LoroMap> {
    match tab_id {
        None => Ok(doc.get_map("nodes")),
        Some(tid) => {
            let tabs = doc.get_map("tabs");
            let tab_map = tabs.ensure_mergeable_map(tid)?;
            tab_map.ensure_mergeable_map("nodes").map_err(Into::into)
        }
    }
}

fn apply_dotted_field(node_map: &LoroMap, field: &str, value: Option<&JsonValue>) -> anyhow::Result<()> {
    let parts: Vec<&str> = field.split('.').collect();
    let Some((last, parents)) = parts.split_last() else {
        return Ok(());
    };
    let mut current = node_map.clone();
    for segment in parents {
        current = current.ensure_mergeable_map(segment)?;
    }
    match value {
        Some(val) => {
            if let JsonValue::Object(obj) = val {
                let child = current.ensure_mergeable_map(last)?;
                write_object_to_loro_map(&child, obj)?;
            } else {
                current.insert(last, json_to_loro_value(val.clone()))?;
            }
        }
        None => {
            current.delete(last)?;
        }
    }
    Ok(())
}

/// Áp dụng quyết định của người dùng từ Diff View vào `LoroDoc` đã hợp nhất.
///
/// - `AutoMergeAll`: giữ nguyên kết quả hội tụ deterministic của Loro CRDT (không ghi đè).
/// - `KeepLocal` / `KeepRemote`: ghi giá trị tương ứng vào `LoroMap("nodes")` (hoặc `tabs[tab_id].nodes`) rồi `commit()`.
/// - Trả về số conflict thực sự có ghi thay đổi vào `doc`.
pub fn apply_conflict_resolutions(
    doc: &LoroDoc,
    conflicts: &[NodeConflict],
    choices: &[ConflictResolutionEntry],
) -> anyhow::Result<usize> {
    let choice_map: BTreeMap<&str, ConflictResolution> = choices
        .iter()
        .map(|entry| (entry.conflict_id.as_str(), entry.choice))
        .collect();

    let mut applied = 0usize;
    for conflict in conflicts {
        let choice = choice_map
            .get(conflict.id.as_str())
            .copied()
            .unwrap_or(ConflictResolution::AutoMergeAll);
        if choice == ConflictResolution::AutoMergeAll {
            continue;
        }
        let chosen = match choice {
            ConflictResolution::KeepLocal => conflict.local_value.as_ref(),
            ConflictResolution::KeepRemote => conflict.remote_value.as_ref(),
            ConflictResolution::AutoMergeAll => None,
        };
        let nodes_map = resolve_target_nodes_map(doc, conflict.tab_id.as_deref())?;
        match conflict.kind {
            ConflictKind::EditVsDelete | ConflictKind::DeleteVsEdit => match chosen {
                Some(JsonValue::Object(obj)) => {
                    let node_map = nodes_map.ensure_mergeable_map(&conflict.node_id)?;
                    write_object_to_loro_map(&node_map, obj)?;
                    applied += 1;
                }
                None => {
                    nodes_map.delete(&conflict.node_id)?;
                    applied += 1;
                }
                Some(_) => {}
            },
            ConflictKind::FieldModified => {
                let node_map = nodes_map.ensure_mergeable_map(&conflict.node_id)?;
                apply_dotted_field(&node_map, &conflict.field, chosen)?;
                applied += 1;
            }
        }
    }

    if applied > 0 {
        doc.commit();
    }
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loro::ExportMode;
    use serde_json::json;

    fn node_json(id: &str, name: &str, x: f64, text: &str, fill: &str) -> JsonValue {
        json!({
            "id": id,
            "name": name,
            "x": x,
            "y": 0.0,
            "text": text,
            "style": {
                "fill": fill,
                "opacity": 1.0
            }
        })
    }

    fn map_of(nodes: Vec<JsonValue>) -> BTreeMap<String, JsonValue> {
        nodes
            .into_iter()
            .map(|n| (n["id"].as_str().expect("id").to_string(), n))
            .collect()
    }

    #[test]
    fn tc17_different_nodes_and_different_fields_produce_no_conflicts() {
        let base = node_json("n1", "Button", 10.0, "Gửi", "#FFFFFF");
        let ancestor = map_of(vec![base.clone()]);

        let mut local_n1 = base.clone();
        local_n1["x"] = json!(50.0);
        let local_n2 = node_json("n2", "Card", 0.0, "Mới", "#EEEEEE");

        let mut remote_n1 = base;
        remote_n1["text"] = json!("Xác nhận");
        remote_n1["style"]["fill"] = json!("#00FF00");
        let remote_n3 = node_json("n3", "Label", 20.0, "Remote", "#111111");

        let conflicts = detect_node_conflicts(
            &ancestor,
            &map_of(vec![local_n1, local_n2]),
            &map_of(vec![remote_n1, remote_n3]),
            None,
        );
        assert!(conflicts.is_empty(), "expected 0 conflicts, got {conflicts:?}");
    }

    #[test]
    fn tc18_same_field_conflict_and_equal_concurrent_edit_dedup() {
        let base = node_json("n1", "CTA", 10.0, "Cũ", "#FFFFFF");
        let ancestor = map_of(vec![base.clone()]);

        let mut local_n1 = base.clone();
        local_n1["text"] = json!("Mua ngay");
        local_n1["x"] = json!(100.0);
        local_n1["style"]["fill"] = json!("#FF0000");

        let mut remote_n1 = base;
        remote_n1["text"] = json!("Đặt hàng");
        remote_n1["x"] = json!(100); // bằng 100.0 -> không conflict!
        remote_n1["style"]["fill"] = json!("#0000FF");

        let conflicts = detect_node_conflicts(
            &ancestor,
            &map_of(vec![local_n1]),
            &map_of(vec![remote_n1]),
            None,
        );
        assert_eq!(conflicts.len(), 2);
        assert_eq!(conflicts[0].field, "style.fill");
        assert_eq!(conflicts[0].local_value, Some(json!("#FF0000")));
        assert_eq!(conflicts[0].remote_value, Some(json!("#0000FF")));
        assert_eq!(conflicts[1].field, "text");
        assert_eq!(conflicts[1].kind, ConflictKind::FieldModified);
    }

    #[test]
    fn edit_vs_delete_and_delete_vs_edit_are_detected_only_when_modified() {
        let a = node_json("n1", "Box 1", 0.0, "A", "#FFF");
        let b = node_json("n2", "Box 2", 0.0, "B", "#FFF");
        let c = node_json("n3", "Box 3", 0.0, "C", "#FFF");
        let ancestor = map_of(vec![a.clone(), b.clone(), c.clone()]);

        let mut a_edited = a;
        a_edited["text"] = json!("A-local");
        let mut b_edited = b;
        b_edited["text"] = json!("B-remote");

        // Local sửa n1 (remote xóa n1) -> EditVsDelete
        // Local xóa n2 (remote sửa n2) -> DeleteVsEdit
        // Local giữ nguyên n3 (remote xóa n3) -> KHÔNG conflict!
        let local = map_of(vec![a_edited, c]);
        let remote = map_of(vec![b_edited]);

        let conflicts = detect_node_conflicts(&ancestor, &local, &remote, Some("tab-2"));
        assert_eq!(conflicts.len(), 2);
        assert_eq!(conflicts[0].node_id, "n1");
        assert_eq!(conflicts[0].kind, ConflictKind::EditVsDelete);
        assert_eq!(conflicts[0].tab_id.as_deref(), Some("tab-2"));
        assert_eq!(conflicts[1].node_id, "n2");
        assert_eq!(conflicts[1].kind, ConflictKind::DeleteVsEdit);
    }

    #[test]
    fn apply_conflict_resolutions_supports_keep_local_keep_remote_and_auto() {
        let doc = LoroDoc::new();
        let node_map = doc.get_map("nodes").ensure_mergeable_map("n1").expect("map");
        write_object_to_loro_map(
            &node_map,
            node_json("n1", "CTA", 10.0, "Remote", "#0000FF")
                .as_object()
                .expect("obj"),
        )
        .expect("write");
        doc.commit();

        let conflicts = vec![
            NodeConflict {
                id: make_conflict_id(None, "n1", "text"),
                node_id: "n1".to_string(),
                node_name: "CTA".to_string(),
                field: "text".to_string(),
                kind: ConflictKind::FieldModified,
                local_value: Some(json!("Local")),
                remote_value: Some(json!("Remote")),
                tab_id: None,
            },
            NodeConflict {
                id: make_conflict_id(None, "n1", "style.fill"),
                node_id: "n1".to_string(),
                node_name: "CTA".to_string(),
                field: "style.fill".to_string(),
                kind: ConflictKind::FieldModified,
                local_value: Some(json!("#FF0000")),
                remote_value: Some(json!("#0000FF")),
                tab_id: None,
            },
        ];

        let applied = apply_conflict_resolutions(
            &doc,
            &conflicts,
            &[
                ConflictResolutionEntry {
                    conflict_id: conflicts[0].id.clone(),
                    choice: ConflictResolution::KeepLocal,
                },
                ConflictResolutionEntry {
                    conflict_id: conflicts[1].id.clone(),
                    choice: ConflictResolution::KeepRemote,
                },
            ],
        )
        .expect("apply ok");
        assert_eq!(applied, 2);

        let nodes = extract_nodes_map_from_doc(&doc, None);
        assert_eq!(nodes["n1"]["text"], json!("Local"));
        assert_eq!(nodes["n1"]["style"]["fill"], json!("#0000FF"));
    }

    #[test]
    fn extract_three_way_nodes_works_with_divergent_loro_snapshots() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "Init", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        base.commit();

        let peer_a = base.fork();
        peer_a
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .expect("a")
            .insert("text", "Alpha")
            .expect("insert a");
        peer_a.commit();

        let peer_b = base.fork();
        peer_b
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .expect("b")
            .insert("text", "Beta")
            .expect("insert b");
        peer_b.commit();

        let remote_snapshot = peer_b.export(ExportMode::Snapshot).expect("export b");
        let (ancestor, local, remote) = extract_three_way_nodes(&peer_a, &remote_snapshot, None)
            .expect("extract ok")
            .expect("should detect divergence");

        assert_eq!(ancestor["n1"]["text"], json!("Init"));
        assert_eq!(local["n1"]["text"], json!("Alpha"));
        assert_eq!(remote["n1"]["text"], json!("Beta"));
    }

    #[test]
    fn detect_all_conflicts_works_with_divergent_updates_blob_from_sync_res() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "Init", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        base.commit();

        let peer_a = base.fork();
        peer_a
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .expect("a")
            .insert("text", "Alpha")
            .expect("insert a");
        peer_a.commit();

        let peer_b = base.fork();
        peer_b
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .expect("b")
            .insert("text", "Beta")
            .expect("insert b");
        peer_b.commit();

        let peer_a_vv = peer_a.oplog_vv();
        let updates = peer_b
            .export(ExportMode::updates(&peer_a_vv))
            .expect("export updates");

        let conflicts = detect_all_conflicts(&peer_a, &updates).expect("detect ok");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].field, "text");
        assert_eq!(conflicts[0].local_value, Some(json!("Alpha")));
        assert_eq!(conflicts[0].remote_value, Some(json!("Beta")));

        // After importing, re-running on the same blob must return empty (fast path).
        peer_a.import(&updates).expect("import ok");
        assert!(detect_all_conflicts(&peer_a, &updates).unwrap().is_empty());
    }

    #[test]
    fn detect_all_conflicts_handles_multi_step_divergent_updates_blob() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "Init", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        base.commit();

        let peer_a = base.fork();
        let peer_b = base.fork();

        // peer_a makes 2 offline edits
        let na = peer_a.get_map("nodes").ensure_mergeable_map("n1").unwrap();
        na.insert("text", "A1").unwrap();
        peer_a.commit();
        na.insert("text", "A2").unwrap();
        peer_a.commit();

        // peer_b makes 2 offline edits
        let nb = peer_b.get_map("nodes").ensure_mergeable_map("n1").unwrap();
        nb.insert("text", "B1").unwrap();
        peer_b.commit();
        nb.insert("text", "B2").unwrap();
        peer_b.commit();

        let base_vv = base.oplog_vv();
        let updates_from_base = peer_b.export(ExportMode::updates(&base_vv)).unwrap();
        let conflicts = detect_all_conflicts(&peer_a, &updates_from_base).expect("detect ok");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].local_value, Some(json!("A2")));
        assert_eq!(conflicts[0].remote_value, Some(json!("B2")));
    }

    #[test]
    fn resolution_stamp_on_auto_merge_all_produces_delta_for_peer_auto_close() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "Init", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        base.commit();

        let peer_a = base.fork();
        let peer_b = base.fork();
        peer_a
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "A")
            .unwrap();
        peer_a.commit();
        peer_b
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "B")
            .unwrap();
        peer_b.commit();

        // Both peers exchange divergent edits and detect the same conflict
        let a_snap = peer_a.export(ExportMode::Snapshot).unwrap();
        let b_snap = peer_b.export(ExportMode::Snapshot).unwrap();
        let conflicts_a = detect_all_conflicts(&peer_a, &b_snap).unwrap();
        let conflicts_b = detect_all_conflicts(&peer_b, &a_snap).unwrap();
        assert_eq!(conflicts_a.len(), 1);
        assert_eq!(conflicts_b.len(), 1);
        peer_a.import(&b_snap).unwrap();
        peer_b.import(&a_snap).unwrap();

        // Peer A clicks AutoMergeAll -> nodes unchanged, but resolution stamp creates a non-empty delta
        let before_vv = peer_a.oplog_vv();
        let applied = apply_conflict_resolutions(
            &peer_a,
            &conflicts_a,
            &[ConflictResolutionEntry {
                conflict_id: conflicts_a[0].id.clone(),
                choice: ConflictResolution::AutoMergeAll,
            }],
        )
        .unwrap();
        assert_eq!(applied, 0);
        let stamp = ConflictResolutionStamp {
            resolved_by: "peer-a".to_string(),
            resolver_name: "Alice".to_string(),
            resolved_at: 1_700_000_000_000,
            nonce: 1,
            mode: "auto".to_string(),
        };
        write_conflict_resolution_stamps(&peer_a, &[conflicts_a[0].id.clone()], &stamp).unwrap();
        let delta = peer_a.export(ExportMode::updates(&before_vv)).unwrap();
        assert!(!delta.is_empty(), "AutoMergeAll with stamp must emit a delta");

        // Peer B imports delta -> sees newly stamped conflict ID -> modal auto-closes
        let stamps_before = read_resolution_stamps(&peer_b);
        let analysis = analyze_incoming_conflicts(&peer_b, &delta).unwrap();
        assert!(analysis.conflicts.is_empty());
        peer_b.import(&delta).unwrap();
        let stamps_after = read_resolution_stamps(&peer_b);
        let id = &conflicts_b[0].id;
        assert_ne!(stamps_before.get(id), stamps_after.get(id));
        let parsed = parse_resolution_stamp(stamps_after.get(id).unwrap()).unwrap();
        assert_eq!(parsed.resolved_by, "peer-a");
        assert_eq!(parsed.resolver_name, "Alice");
    }

    #[test]
    fn simultaneous_conflicting_resolutions_converge_without_ping_pong() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "Init", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        base.commit();

        let peer_a = base.fork();
        let peer_b = base.fork();
        peer_a
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "Alpha")
            .unwrap();
        peer_a.commit();
        peer_b
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "Beta")
            .unwrap();
        peer_b.commit();

        let a_snap = peer_a.export(ExportMode::Snapshot).unwrap();
        let b_snap = peer_b.export(ExportMode::Snapshot).unwrap();
        let conflicts_a = detect_all_conflicts(&peer_a, &b_snap).unwrap();
        let conflicts_b = detect_all_conflicts(&peer_b, &a_snap).unwrap();
        peer_a.import(&b_snap).unwrap();
        peer_b.import(&a_snap).unwrap();
        let cid = conflicts_a[0].id.clone();

        // Both peers click Resolve at the exact same instant with opposite choices
        let a_vv = peer_a.oplog_vv();
        apply_conflict_resolutions(
            &peer_a,
            &conflicts_a,
            &[ConflictResolutionEntry {
                conflict_id: cid.clone(),
                choice: ConflictResolution::KeepLocal,
            }],
        )
        .unwrap();
        write_conflict_resolution_stamps(
            &peer_a,
            std::slice::from_ref(&cid),
            &ConflictResolutionStamp {
                resolved_by: "peer-a".to_string(),
                resolver_name: "Alice".to_string(),
                resolved_at: 1000,
                nonce: 1,
                mode: "manual".to_string(),
            },
        )
        .unwrap();
        let delta_a = peer_a.export(ExportMode::updates(&a_vv)).unwrap();

        let b_vv = peer_b.oplog_vv();
        apply_conflict_resolutions(
            &peer_b,
            &conflicts_b,
            &[ConflictResolutionEntry {
                conflict_id: cid.clone(),
                choice: ConflictResolution::KeepLocal,
            }],
        )
        .unwrap();
        write_conflict_resolution_stamps(
            &peer_b,
            std::slice::from_ref(&cid),
            &ConflictResolutionStamp {
                resolved_by: "peer-b".to_string(),
                resolver_name: "Bob".to_string(),
                resolved_at: 1001,
                nonce: 2,
                mode: "manual".to_string(),
            },
        )
        .unwrap();
        let delta_b = peer_b.export(ExportMode::updates(&b_vv)).unwrap();

        // Exchange resolution deltas: neither side should open a ping-pong conflict modal
        let analysis_on_a = analyze_incoming_conflicts(&peer_a, &delta_b).unwrap();
        let analysis_on_b = analyze_incoming_conflicts(&peer_b, &delta_a).unwrap();
        assert!(analysis_on_a.conflicts.is_empty());
        assert!(analysis_on_b.conflicts.is_empty());
        assert!(analysis_on_a.concurrent_resolved_ids.contains(&cid));
        assert!(analysis_on_b.concurrent_resolved_ids.contains(&cid));

        peer_a.import(&delta_b).unwrap();
        peer_b.import(&delta_a).unwrap();
        let nodes_a = extract_nodes_map_from_doc(&peer_a, None);
        let nodes_b = extract_nodes_map_from_doc(&peer_b, None);
        assert!(json_values_equal(&nodes_a["n1"], &nodes_b["n1"]));
        assert_eq!(read_resolution_stamps(&peer_a), read_resolution_stamps(&peer_b));
    }

    #[test]
    fn subsequent_conflict_on_same_field_is_still_detected_after_earlier_stamp() {
        let base = LoroDoc::new();
        let n1 = base.get_map("nodes").ensure_mergeable_map("n1").expect("n1");
        write_object_to_loro_map(
            &n1,
            node_json("n1", "Btn", 0.0, "ResolvedV1", "#FFF")
                .as_object()
                .expect("obj"),
        )
        .expect("write base");
        write_conflict_resolution_stamps(
            &base,
            &[make_conflict_id(None, "n1", "text")],
            &ConflictResolutionStamp {
                resolved_by: "peer-a".to_string(),
                resolver_name: "Alice".to_string(),
                resolved_at: 1000,
                nonce: 1,
                mode: "manual".to_string(),
            },
        )
        .unwrap();

        let peer_a = base.fork();
        let peer_b = base.fork();
        peer_a
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "V2-A")
            .unwrap();
        peer_a.commit();
        peer_b
            .get_map("nodes")
            .ensure_mergeable_map("n1")
            .unwrap()
            .insert("text", "V2-B")
            .unwrap();
        peer_b.commit();

        let b_snap = peer_b.export(ExportMode::Snapshot).unwrap();
        let analysis = analyze_incoming_conflicts(&peer_a, &b_snap).unwrap();
        assert_eq!(analysis.conflicts.len(), 1);
        assert!(analysis.concurrent_resolved_ids.is_empty());
        assert_eq!(analysis.conflicts[0].local_value, Some(json!("V2-A")));
        assert_eq!(analysis.conflicts[0].remote_value, Some(json!("V2-B")));
    }
}
