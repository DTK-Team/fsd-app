use fsd_contract::{
    parse_document, parse_manifest, BoardCommand, BoardDelta, BoardDocument, BoardMeta,
    BoardSnapshot, CursorPoint, DocumentSnapshot, DraggingGhost, EphemeralPayload, ShapeKind,
    ShapeNode, ShapePropsPatch, ShapeStyle, ShapeTransform, INVALID_FSD_MESSAGE,
};

fn sample_style() -> ShapeStyle {
    ShapeStyle {
        fill: Some("#ffffff".to_string()),
        stroke: Some("#1e293b".to_string()),
        stroke_width: 1.5,
        border_radius: 8.0,
        font_size: 14.0,
        color: Some("#0f172a".to_string()),
        opacity: 0.95,
        ..ShapeStyle::default()
    }
}

fn sample_node(id: &str, kind: ShapeKind, z_index: i32) -> ShapeNode {
    ShapeNode {
        id: id.to_string(),
        kind,
        x: 100.0,
        y: 200.0,
        width: 320.0,
        height: 48.0,
        rotation: 0.0,
        z_index,
        style: sample_style(),
        locked: false,
        visible: true,
        group_id: Some("grp-header".to_string()),
        name: format!("Layer {id}"),
        text: match kind {
            ShapeKind::Text | ShapeKind::Button | ShapeKind::Input | ShapeKind::Navbar => {
                Some("Sample text".to_string())
            }
            _ => None,
        },
        asset_ref: match kind {
            ShapeKind::Image => Some("assets/hero.png".to_string()),
            _ => None,
        },
    }
}

#[test]
fn roundtrip_all_v1_shape_kinds_losslessly() {
    let nodes = vec![
        sample_node("n1", ShapeKind::Frame, 0),
        sample_node("n2", ShapeKind::Rect, 1),
        sample_node("n3", ShapeKind::Text, 2),
        sample_node("n4", ShapeKind::Button, 3),
        sample_node("n5", ShapeKind::Input, 4),
        sample_node("n6", ShapeKind::Image, 5),
        sample_node("n7", ShapeKind::Navbar, 6),
        sample_node("n8", ShapeKind::Ellipse, 7),
        sample_node("n9", ShapeKind::Triangle, 8),
        sample_node("n10", ShapeKind::Diamond, 9),
        sample_node("n11", ShapeKind::Hexagon, 10),
        sample_node("n12", ShapeKind::Star, 11),
        sample_node("n13", ShapeKind::Note, 12),
    ];

    let doc = BoardDocument {
        nodes,
        snapshots: vec![DocumentSnapshot {
            id: "snap-1".to_string(),
            created_at: "2026-12-16T10:00:00Z".to_string(),
            label: Some("Initial wireframe".to_string()),
        }],
        tabs: None,
        active_tab_id: None,
    };

    let json = serde_json::to_string(&doc).expect("serialize BoardDocument");
    let parsed = parse_document(&json).expect("parse BoardDocument");

    assert_eq!(parsed, doc);
    assert_eq!(parsed.nodes.len(), 13);
    assert_eq!(
        parsed.nodes[5].asset_ref.as_deref(),
        Some("assets/hero.png")
    );
    assert_eq!(parsed.nodes[0].group_id.as_deref(), Some("grp-header"));
}

#[test]
fn valid_manifest_parses_successfully() {
    let raw = r#"{
        "id": "board-01",
        "title": "Login Wireframe",
        "schemaVersion": 1,
        "appVersion": "0.1.0",
        "createdAt": "2026-12-16T09:00:00Z",
        "updatedAt": "2026-12-16T10:30:00Z"
    }"#;

    let meta = parse_manifest(raw).expect("valid manifest should parse");
    assert_eq!(meta.id, "board-01");
    assert_eq!(meta.schema_version, 1);
}

#[test]
fn manifest_missing_schema_version_returns_expected_error() {
    let raw = r#"{
        "id": "board-01",
        "title": "Login Wireframe",
        "appVersion": "0.1.0",
        "createdAt": "2026-12-16T09:00:00Z",
        "updatedAt": "2026-12-16T10:30:00Z"
    }"#;

    let err = parse_manifest(raw).expect_err("missing schemaVersion must fail");
    assert_eq!(err.code, "INVALID_FSD_MANIFEST");
    assert_eq!(err.message, INVALID_FSD_MESSAGE);
}

#[test]
fn manifest_with_invalid_json_or_zero_version_is_rejected() {
    let malformed = parse_manifest("{not-valid-json").expect_err("malformed json must fail");
    assert_eq!(malformed.code, "INVALID_FSD_MANIFEST");
    assert_eq!(malformed.message, INVALID_FSD_MESSAGE);

    let zero_ver = r#"{
        "id": "board-01",
        "title": "Login Wireframe",
        "schemaVersion": 0,
        "appVersion": "0.1.0",
        "createdAt": "2026-12-16T09:00:00Z",
        "updatedAt": "2026-12-16T10:30:00Z"
    }"#;
    let err = parse_manifest(zero_ver).expect_err("schemaVersion 0 must fail");
    assert_eq!(err.code, "INVALID_FSD_MANIFEST");
    assert_eq!(err.message, INVALID_FSD_MESSAGE);
}

#[test]
fn document_rejects_invalid_metrics() {
    let mut node = sample_node("bad", ShapeKind::Rect, 0);
    node.style.opacity = 1.5;
    let doc = BoardDocument {
        nodes: vec![node],
        snapshots: vec![],
        tabs: None,
        active_tab_id: None,
    };
    let json = serde_json::to_string(&doc).unwrap();
    let err = parse_document(&json).expect_err("opacity > 1 must fail");
    assert_eq!(err.code, "INVALID_FSD_DOCUMENT");
}

#[test]
fn roundtrip_board_snapshot_commands_deltas_and_ephemeral() {
    let snapshot = BoardSnapshot {
        meta: BoardMeta {
            id: "b1".to_string(),
            title: "Home".to_string(),
            schema_version: 1,
            app_version: "0.1.0".to_string(),
            created_at: "2026-12-16T09:00:00Z".to_string(),
            updated_at: "2026-12-16T09:05:00Z".to_string(),
        },
        nodes: vec![sample_node("n1", ShapeKind::Rect, 0)],
        snapshots: vec![],
        tabs: None,
        active_tab_id: None,
    };
    let snap_json = serde_json::to_string(&snapshot).unwrap();
    let snap_back: BoardSnapshot = serde_json::from_str(&snap_json).unwrap();
    assert_eq!(snap_back, snapshot);

    let commands = vec![
        BoardCommand::CreateShape {
            node: sample_node("n1", ShapeKind::Button, 1),
        },
        BoardCommand::CommitTransform {
            transforms: vec![ShapeTransform {
                id: "n1".to_string(),
                x: 150.0,
                y: 250.0,
                width: 200.0,
                height: 44.0,
                rotation: 15.0,
                name: None,
                text: None,
            }],
        },
        BoardCommand::UpdateProps {
            id: "n1".to_string(),
            patch: ShapePropsPatch {
                locked: Some(true),
                text: Some(Some("Submit".to_string())),
                ..Default::default()
            },
        },
        BoardCommand::DeleteShapes {
            ids: vec!["n2".to_string()],
        },
        BoardCommand::ReorderLayer {
            id: "n1".to_string(),
            z_index: 10,
        },
        BoardCommand::Group {
            ids: vec!["n1".to_string(), "n3".to_string()],
            group_id: None,
        },
        BoardCommand::Ungroup {
            group_id: "grp-1".to_string(),
        },
    ];
    let cmd_json = serde_json::to_string(&commands).unwrap();
    let cmd_back: Vec<BoardCommand> = serde_json::from_str(&cmd_json).unwrap();
    assert_eq!(cmd_back, commands);

    let delta = BoardDelta {
        added: vec![sample_node("n8", ShapeKind::Text, 7)],
        updated: vec![],
        removed_ids: vec!["n2".to_string()],
    };
    let delta_json = serde_json::to_string(&delta).unwrap();
    let delta_back: BoardDelta = serde_json::from_str(&delta_json).unwrap();
    assert_eq!(delta_back, delta);

    let ephemeral = EphemeralPayload {
        peer_id: "peer-abc".to_string(),
        peer_name: "Minh Khoa".to_string(),
        cursor: Some(CursorPoint { x: 420.5, y: 180.0 }),
        selected_ids: vec!["n1".to_string()],
        dragging_ghost: Some(vec![DraggingGhost {
            id: "n1".to_string(),
            x: 160.0,
            y: 260.0,
            width: None,
            height: None,
            rotation: Some(0.0),
        }]),
    };
    let eph_json = serde_json::to_string(&ephemeral).unwrap();
    let eph_back: EphemeralPayload = serde_json::from_str(&eph_json).unwrap();
    assert_eq!(eph_back, ephemeral);
}

#[test]
fn update_props_distinguishes_omitted_from_explicit_null_and_rejects_unknown_fields() {
    let cmd_json = r#"{
        "type": "UpdateProps",
        "id": "n1",
        "patch": {
            "style": { "opacity": 0.5, "fill": null },
            "text": null
        }
    }"#;
    let cmd: BoardCommand = serde_json::from_str(cmd_json).expect("UpdateProps should parse");
    match cmd {
        BoardCommand::UpdateProps { patch, .. } => {
            assert_eq!(patch.text, Some(None));
            assert_eq!(patch.asset_ref, None);
            let style = patch.style.expect("style patch present");
            assert_eq!(style.opacity, Some(0.5));
            assert_eq!(style.fill, Some(None));
            assert_eq!(style.stroke, None);
        }
        other => panic!("unexpected variant: {other:?}"),
    }

    assert!(parse_document(r#"{"nodes": []}"#).is_err());

    let unknown_manifest = r#"{
        "id": "board-01",
        "title": "Login",
        "schemaVersion": 1,
        "appVersion": "0.1.0",
        "createdAt": "2026-12-16T09:00:00Z",
        "updatedAt": "2026-12-16T10:30:00Z",
        "extra": 123
    }"#;
    assert_eq!(
        parse_manifest(unknown_manifest).unwrap_err().code,
        "INVALID_FSD_MANIFEST"
    );
}
