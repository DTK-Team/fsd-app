#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use fsd_contract::{BoardDocument, BoardMeta, ContractError, parse_document, parse_manifest};
use zip::read::ZipFile;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug)]
pub enum ArchiveError {
    InvalidPath(String),
    Io(String),
    Zip(String),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPath(msg) | Self::Io(msg) | Self::Zip(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

impl From<std::io::Error> for ArchiveError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

// Chuan hoa `asset_ref` tu document thanh entry hop le ben trong ZIP (`assets/<ten_tep>`).
// Chan path traversal (`..`), duong dan tuyet doi va chuan hoa dau `\` sang `/`.
pub fn normalize_asset_entry(raw_ref: &str) -> Result<String, ArchiveError> {
    let normalized = raw_ref.trim().replace('\\', "/");
    if normalized.is_empty() {
        return Err(ArchiveError::InvalidPath(
            "asset_ref khong duoc rong".into(),
        ));
    }

    let mut segments = Vec::new();
    // Trong normalize_asset_entry
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_string_lossy();
                if !text.is_empty() && text != "." {
                    segments.push(text.into_owned());
                }
            }
            _ => {
                return Err(ArchiveError::InvalidPath(format!(
                    "Duong dan asset khong an toan: {raw_ref}"
                )));
            }
        }
    }

    let relative_segments: &[String] = match segments.first().map(String::as_str) {
        Some("assets") => &segments[1..],
        _ => segments.as_slice(),
    };
    if relative_segments.is_empty() {
        return Err(ArchiveError::InvalidPath("Thieu ten tep asset".into()));
    }
    Ok(format!("assets/{}", relative_segments.join("/")))
}

// Gom toan bo entry asset dang duoc tham chieu o root document va moi tab.
pub fn collect_referenced_assets(doc: &BoardDocument) -> Result<BTreeSet<String>, ArchiveError> {
    let mut entries = BTreeSet::new();

    for node in &doc.nodes {
        record_node_asset(&mut entries, node.asset_ref.as_deref())?;
    }

    if let Some(tabs) = &doc.tabs {
        for tab in tabs {
            for node in &tab.nodes {
                record_node_asset(&mut entries, node.asset_ref.as_deref())?;
            }
        }
    }

    Ok(entries)
}

// Ghi goi `.fsd` (ZIP) theo co che ghi file tam roi `rename` de dich.
pub fn write_fsd_zip_atomic<F>(
    dest_path: &Path,
    manifest_json: &str,
    document_json: &str,
    referenced_assets: &BTreeSet<String>,
    load_asset_bytes: F,
) -> Result<(), ArchiveError>
where
    F: FnMut(&str) -> Result<Vec<u8>, ArchiveError>,
{
    write_fsd_zip_atomic_with_snapshots(
        dest_path,
        manifest_json,
        document_json,
        referenced_assets,
        &BTreeMap::new(),
        load_asset_bytes,
    )
}

// Ghi goi `.fsd` (ZIP) kem cac tep payload snapshot (`snapshots/<id>.json`).
pub fn write_fsd_zip_atomic_with_snapshots<F>(
    dest_path: &Path,
    manifest_json: &str,
    document_json: &str,
    referenced_assets: &BTreeSet<String>,
    snapshot_files: &BTreeMap<String, Vec<u8>>,
    mut load_asset_bytes: F,
) -> Result<(), ArchiveError>
where
    F: FnMut(&str) -> Result<Vec<u8>, ArchiveError>,
{
    let parent_dir = dest_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| ArchiveError::InvalidPath("Thu muc dich khong hop le".into()))?;

    fs::create_dir_all(parent_dir)?;

    let target_name = dest_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("board.fsd");

    static TEMP_ZIP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = TEMP_ZIP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_path: PathBuf =
        parent_dir.join(format!(".{target_name}.{}.{seq}.tmp", std::process::id()));

    let write_result = write_zip_entries(
        &temp_path,
        manifest_json,
        document_json,
        referenced_assets,
        snapshot_files,
        &mut load_asset_bytes,
    )
    .and_then(|()| fs::rename(&temp_path, dest_path).map_err(ArchiveError::from));

    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

fn record_node_asset(
    entries: &mut BTreeSet<String>,
    asset_ref: Option<&str>,
) -> Result<(), ArchiveError> {
    if let Some(raw_ref) = asset_ref {
        entries.insert(normalize_asset_entry(raw_ref)?);
    }
    Ok(())
}

fn is_safe_snapshot_archive_entry(entry: &str) -> bool {
    let Some(file_name) = entry.strip_prefix("snapshots/") else {
        return false;
    };
    !file_name.is_empty()
        && file_name.ends_with(".json")
        && !file_name.contains('/')
        && !file_name.contains('\\')
        && !file_name.contains("..")
}

fn write_zip_entries<F>(
    temp_path: &Path,
    manifest_json: &str,
    document_json: &str,
    referenced_assets: &BTreeSet<String>,
    snapshot_files: &BTreeMap<String, Vec<u8>>,
    load_asset_bytes: &mut F,
) -> Result<(), ArchiveError>
where
    F: FnMut(&str) -> Result<Vec<u8>, ArchiveError>,
{
    let file = File::create(temp_path)?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    append_zip_entry(
        &mut archive,
        options,
        "manifest.json",
        manifest_json.as_bytes(),
    )?;
    append_zip_entry(
        &mut archive,
        options,
        "document.json",
        document_json.as_bytes(),
    )?;

    for entry in referenced_assets {
        let bytes = load_asset_bytes(entry)?;
        append_zip_entry(&mut archive, options, entry, &bytes)?;
    }

    for (entry, bytes) in snapshot_files {
        if !is_safe_snapshot_archive_entry(entry) {
            return Err(ArchiveError::InvalidPath(format!(
                "Duong dan snapshot khong an toan: {entry}"
            )));
        }
        append_zip_entry(&mut archive, options, entry, bytes)?;
    }

    archive
        .finish()
        .map_err(|err| ArchiveError::Zip(err.to_string()))?;
    Ok(())
}

fn append_zip_entry(
    archive: &mut ZipWriter<File>,
    options: SimpleFileOptions,
    entry_name: &str,
    bytes: &[u8],
) -> Result<(), ArchiveError> {
    archive
        .start_file(entry_name, options)
        .map_err(|err| ArchiveError::Zip(err.to_string()))?;
    archive.write_all(bytes)?;
    Ok(())
}

// Gioi han tong dung luong giai nen (256 MB) de chan zip bomb.
pub const MAX_UNCOMPRESSED_ZIP_BYTES: u64 = 256 * 1024 * 1024;
// Gioi han kich thuoc tung entry (64 MB).
pub const MAX_SINGLE_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

// Ket qua doc goi `.fsd`.
#[derive(Debug)]
pub struct ExtractedFsdPackage {
    pub meta: BoardMeta,
    pub document: BoardDocument,
    pub staged_assets: BTreeMap<String, PathBuf>,
    pub staged_snapshots: BTreeMap<String, PathBuf>,
    pub missing_assets: Vec<String>,
    pub staging_dir: PathBuf,
}

// Loi khi mo/nhap `.fsd`.
#[derive(Debug)]
pub enum ImportError {
    Contract(ContractError),
    Security(String),
    Io(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Contract(err) => write!(f, "{err}"),
            Self::Security(msg) | Self::Io(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<ContractError> for ImportError {
    fn from(err: ContractError) -> Self {
        Self::Contract(err)
    }
}

// Doc va giai nen `.fsd` vao thu muc staging tam; tu xoa staging neu loi.
pub fn extract_fsd_zip_staged(
    archive_path: &Path,
    storage_root: &Path,
) -> Result<ExtractedFsdPackage, ImportError> {
    let file = File::open(archive_path).map_err(|err| ImportError::Io(err.to_string()))?;
    let mut archive =
        ZipArchive::new(file).map_err(|err| ImportError::Security(err.to_string()))?;

    let staging_dir = create_staging_dir(storage_root)?;
    let extract_result = extract_entries_to_staging(&mut archive, &staging_dir);

    match extract_result {
        Ok(package) => Ok(package),
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            Err(err)
        }
    }
}

fn create_staging_dir(storage_root: &Path) -> Result<PathBuf, ImportError> {
    let staging_root = storage_root.join(".fsd-staging");
    fs::create_dir_all(&staging_root).map_err(|err| ImportError::Io(err.to_string()))?;
    let dir = staging_root.join(format!("import-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|err| ImportError::Io(err.to_string()))?;
    Ok(dir)
}

fn extract_entries_to_staging(
    archive: &mut ZipArchive<File>,
    staging_dir: &Path,
) -> Result<ExtractedFsdPackage, ImportError> {
    let mut total_bytes: u64 = 0;
    let mut manifest_raw: Option<String> = None;
    let mut document_raw: Option<String> = None;
    let mut staged_assets = BTreeMap::new();
    let mut staged_snapshots = BTreeMap::new();

    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| ImportError::Security(err.to_string()))?;

        if entry
            .unix_mode()
            .is_some_and(|mode| (mode & 0o170000) == 0o120000)
        {
            return Err(ImportError::Security(format!(
                "Tu choi symlink trong goi .fsd: {}",
                entry.name()
            )));
        }

        let safe_name = normalize_archive_entry_name(entry.name())?;
        let bytes = read_entry_bounded(entry, &mut total_bytes)?;

        match safe_name.as_str() {
            "manifest.json" => {
                manifest_raw = Some(String::from_utf8(bytes).map_err(|_| {
                    ImportError::Contract(ContractError::invalid_document("UTF-8"))
                })?);
            }
            "document.json" => {
                document_raw = Some(String::from_utf8(bytes).map_err(|_| {
                    ImportError::Contract(ContractError::invalid_document("UTF-8"))
                })?);
            }
            _ if safe_name.starts_with("assets/") => {
                let target_path = staging_dir.join(&safe_name);
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent).map_err(|err| ImportError::Io(err.to_string()))?;
                }
                fs::write(&target_path, &bytes).map_err(|err| ImportError::Io(err.to_string()))?;
                staged_assets.insert(safe_name, target_path);
            }
            _ if is_safe_snapshot_archive_entry(&safe_name) => {
                let target_path = staging_dir.join(&safe_name);
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent).map_err(|err| ImportError::Io(err.to_string()))?;
                }
                fs::write(&target_path, &bytes).map_err(|err| ImportError::Io(err.to_string()))?;
                staged_snapshots.insert(safe_name, target_path);
            }
            _ => {}
        }
    }

    let manifest_json = manifest_raw.ok_or_else(|| {
        ImportError::Contract(ContractError::invalid_manifest("Thieu manifest.json"))
    })?;
    let document_json = document_raw.ok_or_else(|| {
        ImportError::Contract(ContractError::invalid_document("Thieu document.json"))
    })?;

    let meta = parse_manifest(&manifest_json)?;
    let document = parse_document(&document_json)?;

    let referenced = collect_referenced_assets(&document)
        .map_err(|err| ImportError::Security(err.to_string()))?;
    let missing_assets = compute_missing_assets(&referenced, &staged_assets);

    Ok(ExtractedFsdPackage {
        meta,
        document,
        staged_assets,
        staged_snapshots,
        missing_assets,
        staging_dir: staging_dir.to_path_buf(),
    })
}

fn normalize_archive_entry_name(raw_name: &str) -> Result<String, ImportError> {
    let normalized = raw_name.trim().replace('\\', "/");
    if normalized.is_empty() {
        return Err(ImportError::Security("Entry ZIP rong".into()));
    }

    let mut parts = Vec::new();
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_string_lossy();
                if !text.is_empty() && text != "." {
                    parts.push(text.into_owned());
                }
            }
            _ => {
                return Err(ImportError::Security(format!(
                    "Entry ZIP khong an toan: {raw_name}"
                )));
            }
        }
    }

    if parts.is_empty() {
        return Err(ImportError::Security("Entry ZIP thieu ten".into()));
    }
    Ok(parts.join("/"))
}

fn read_entry_bounded(
    entry: ZipFile<'_, File>,
    total_bytes: &mut u64,
) -> Result<Vec<u8>, ImportError> {
    if entry.size() > MAX_SINGLE_ENTRY_BYTES {
        return Err(ImportError::Security(format!(
            "Entry {} vuot gioi han {} bytes",
            entry.name(),
            MAX_SINGLE_ENTRY_BYTES
        )));
    }

    let mut buf = Vec::new();
    let mut limited = entry.take(MAX_SINGLE_ENTRY_BYTES + 1);
    limited
        .read_to_end(&mut buf)
        .map_err(|err| ImportError::Io(err.to_string()))?;

    if buf.len() as u64 > MAX_SINGLE_ENTRY_BYTES {
        return Err(ImportError::Security(format!(
            "Entry vuot gioi han giai nen {MAX_SINGLE_ENTRY_BYTES} bytes"
        )));
    }

    *total_bytes = total_bytes.saturating_add(buf.len() as u64);
    if *total_bytes > MAX_UNCOMPRESSED_ZIP_BYTES {
        return Err(ImportError::Security(format!(
            "Tong dung luong ZIP vuot gioi han {MAX_UNCOMPRESSED_ZIP_BYTES} bytes"
        )));
    }

    Ok(buf)
}

fn compute_missing_assets(
    referenced: &BTreeSet<String>,
    staged_assets: &BTreeMap<String, PathBuf>,
) -> Vec<String> {
    referenced
        .iter()
        .filter(|entry| !staged_assets.contains_key(*entry))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fsd_contract::{CURRENT_SCHEMA_VERSION, ShapeKind, ShapeNode, ShapeStyle};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fsd-archive-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn sample_doc(asset_ref: Option<&str>) -> BoardDocument {
        BoardDocument {
            nodes: vec![ShapeNode {
                id: "node-1".into(),
                kind: ShapeKind::Image,
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
                rotation: 0.0,
                z_index: 0,
                style: ShapeStyle {
                    stroke_width: 0.0,
                    border_radius: 0.0,
                    font_size: 14.0,
                    opacity: 1.0,
                    ..ShapeStyle::default()
                },
                locked: false,
                visible: true,
                group_id: None,
                name: "img".into(),
                text: None,
                asset_ref: asset_ref.map(str::to_string),
            }],
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        }
    }

    fn sample_meta() -> BoardMeta {
        BoardMeta {
            id: "board-1".into(),
            title: "Board 1".into(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".into(),
            created_at: "2026-12-24T00:00:00Z".into(),
            updated_at: "2026-12-24T00:00:00Z".into(),
        }
    }

    #[test]
    fn normalize_asset_entry_blocks_traversal_and_normalizes_prefix() {
        assert_eq!(
            normalize_asset_entry("logo.png").unwrap(),
            "assets/logo.png"
        );
        assert_eq!(
            normalize_asset_entry("assets\\icons/arrow.svg").unwrap(),
            "assets/icons/arrow.svg"
        );
        assert!(normalize_asset_entry("../secret.txt").is_err());
        assert!(normalize_asset_entry("/etc/passwd").is_err());
    }

    #[test]
    fn write_and_extract_fsd_round_trip_with_missing_asset_detection() {
        let dir = temp_dir("roundtrip");
        let archive_path = dir.join("sample.fsd");
        let doc = sample_doc(Some("assets/hero.png"));
        let meta = sample_meta();
        let referenced = collect_referenced_assets(&doc).unwrap();

        write_fsd_zip_atomic(
            &archive_path,
            &serde_json::to_string_pretty(&meta).unwrap(),
            &serde_json::to_string_pretty(&doc).unwrap(),
            &referenced,
            |_| Ok(vec![1, 2, 3, 4]),
        )
        .unwrap();

        let extracted = extract_fsd_zip_staged(&archive_path, &dir).unwrap();
        assert_eq!(extracted.meta.id, "board-1");
        assert!(extracted.missing_assets.is_empty());
        assert!(extracted.staged_assets.contains_key("assets/hero.png"));

        let doc_missing = sample_doc(Some("assets/missing.png"));
        let archive_missing = dir.join("missing.fsd");
        write_fsd_zip_atomic(
            &archive_missing,
            &serde_json::to_string_pretty(&meta).unwrap(),
            &serde_json::to_string_pretty(&doc_missing).unwrap(),
            &BTreeSet::new(),
            |_| unreachable!(),
        )
        .unwrap();

        let extracted_missing = extract_fsd_zip_staged(&archive_missing, &dir).unwrap();
        assert_eq!(extracted_missing.missing_assets, vec!["assets/missing.png"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_rejects_zip_slip_entry_and_cleans_staging() {
        let dir = temp_dir("zipslip");
        let archive_path = dir.join("evil.fsd");
        let file = File::create(&archive_path).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        zip.start_file("../outside.txt", opts).unwrap();
        zip.write_all(b"pwn").unwrap();
        zip.finish().unwrap();

        let err = extract_fsd_zip_staged(&archive_path, &dir).unwrap_err();
        assert!(matches!(err, ImportError::Security(_)));
        assert!(
            !dir.join(".fsd-staging")
                .join(format!("import-{}", std::process::id()))
                .exists()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_rejects_missing_or_unsupported_schema_version() {
        let dir = temp_dir("schema");

        // Thiếu manifest.json
        let no_manifest = dir.join("no-manifest.fsd");
        let file = File::create(&no_manifest).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        zip.start_file("document.json", opts).unwrap();
        zip.write_all(b"{\"nodes\":[],\"snapshots\":[]}").unwrap();
        zip.finish().unwrap();
        let err = extract_fsd_zip_staged(&no_manifest, &dir).unwrap_err();
        assert!(matches!(err, ImportError::Contract(_)));

        // schemaVersion mới hơn không hỗ trợ
        let future_archive = dir.join("future.fsd");
        let mut meta = sample_meta();
        meta.schema_version = CURRENT_SCHEMA_VERSION + 1;
        write_fsd_zip_atomic(
            &future_archive,
            &serde_json::to_string_pretty(&meta).unwrap(),
            &serde_json::to_string_pretty(&sample_doc(None)).unwrap(),
            &BTreeSet::new(),
            |_| unreachable!(),
        )
        .unwrap();
        let err = extract_fsd_zip_staged(&future_archive, &dir).unwrap_err();
        assert!(matches!(err, ImportError::Contract(_)));

        // File ZIP hỏng
        let corrupt = dir.join("corrupt.fsd");
        fs::write(&corrupt, b"not a zip archive").unwrap();
        let err = extract_fsd_zip_staged(&corrupt, &dir).unwrap_err();
        assert!(matches!(err, ImportError::Security(_)));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_and_extract_fsd_preserves_snapshot_payloads() {
        let dir = temp_dir("snapshots-roundtrip");
        let archive_path = dir.join("with-snaps.fsd");
        let meta = sample_meta();
        let mut doc = sample_doc(None);
        doc.snapshots.push(fsd_contract::DocumentSnapshot {
            id: "snap-100".to_string(),
            created_at: "2026-12-27T01:00:00Z".to_string(),
            label: Some("Mốc 1".to_string()),
        });

        let payload_bytes = br#"{"nodes":[],"isAuto":false}"#.to_vec();
        let mut snap_files = BTreeMap::new();
        snap_files.insert("snapshots/snap-100.json".to_string(), payload_bytes.clone());

        write_fsd_zip_atomic_with_snapshots(
            &archive_path,
            &serde_json::to_string_pretty(&meta).unwrap(),
            &serde_json::to_string_pretty(&doc).unwrap(),
            &BTreeSet::new(),
            &snap_files,
            |_| unreachable!(),
        )
        .unwrap();

        let extracted = extract_fsd_zip_staged(&archive_path, &dir).unwrap();
        assert_eq!(extracted.document.snapshots.len(), 1);
        let staged_path = extracted
            .staged_snapshots
            .get("snapshots/snap-100.json")
            .expect("snapshot payload should be staged");
        assert_eq!(fs::read(staged_path).unwrap(), payload_bytes);

        // Unsafe snapshot path must be rejected on write
        let mut bad_files = BTreeMap::new();
        bad_files.insert("snapshots/../evil.json".to_string(), b"{}".to_vec());
        let err = write_fsd_zip_atomic_with_snapshots(
            &dir.join("bad.fsd"),
            &serde_json::to_string_pretty(&meta).unwrap(),
            &serde_json::to_string_pretty(&doc).unwrap(),
            &BTreeSet::new(),
            &bad_files,
            |_| unreachable!(),
        )
        .unwrap_err();
        assert!(matches!(err, ArchiveError::InvalidPath(_)));

        let _ = fs::remove_dir_all(&dir);
    }
}
