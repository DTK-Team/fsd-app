use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use fsd_contract::BoardDocument;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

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

impl  std::error::Error for ArchiveError {}

impl From<std::io::Error> for ArchiveError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

// Chuẩn hóa `assert_ref` từ document thành entry hợp lệ bên trong ZIP (`assets/<tên_tệp>`)
// 
// Chặn path traversal (`..`), đường dẫn tuyệt dối và chuản háo dấu `\` sáng `/`.
pub fn normalize_asset_entry(raw_ref: &str) -> Result<String, ArchiveError> {
    let normalized = raw_ref.trim().replace("\\", "/");
    if normalized.is_empty(){
        return Err(ArchiveError::InvalidPath("asset_ref không được rỗng".into()));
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
            _ => return Err(ArchiveError::InvalidPath(format!("Đường dẫn asset không an toàn: {raw_ref}"))),
        }
    }
    let relative_segments = segments
        .strip_prefix(["assets"].as_slice())
        .unwrap_or(segments.as_slice());
    if relative_segments.is_empty() {
        return Err(ArchiveError::InvalidPath("Thiếu tên tệp asset".into()));
    }
    Ok(format!("assets/{}", relative_segments.join("/")))
}

// Gom toàn bộ entry asset đang được tham chiếu ở root document và mọi tab
// 
// Dùng `BTreeSet` để khử trùng lặp và giữ thứ tự ghi Zip ổn định (dễ diff/kiểm thử)
pub fn collect_referenced_assets(doc: &BoardDocument) -> Result<BTreeSet<String>,ArchiveError> {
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

// Ghi gói `.fsd` (ZIP) theo cơ chế ghi file tạm rồi `rename` đè đích.
// 
// Nếu lỗi xảy ra trước khi `rename` hoàn tất, tệp tạm được dọn để tránh rác đĩa.
pub fn write_fsd_zip_atomic<F>(
    dest_path: &Path,
    manifest_json: &str,
    document_json: &str,
    referenced_assets:  &BTreeSet<String>,
    mut load_asset_bytes: F
) -> Result<(),ArchiveError> where  F: FnMut(&str) -> Result<Vec<u8>,ArchiveError>{
    let parent_dir = dest_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| ArchiveError::InvalidPath("Thư mục đích không hợp lệ".into()))?;

    fs::create_dir_all(parent_dir)?;

    let target_name = dest_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("board.fsd");

    // Gắn PID để giảm xugn đột khi 2 tiến trình xuất cùng đích hoặc crash xu còn sót file tạm.
    let temp_path: PathBuf = parent_dir.join(format!(".{target_name}.{}.tmp",std::process::id()));

    let write_result = write_zip_entries(&temp_path,manifest_json,document_json,referenced_assets, &mut load_asset_bytes).and_then(|()| fs::rename(&temp_path, dest_path).map_err(ArchiveError::from));

    if write_result.is_err(){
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


fn write_zip_entries<F>(
    temp_path: &Path,
    manifest_json: &str,
    document_json: &str,
    referenced_assets:  &BTreeSet<String>,
    load_asset_bytes: &mut F,
) -> Result<(), ArchiveError> where F: FnMut(&str) -> Result<Vec<u8>,ArchiveError> {
    let file = File::create(temp_path)?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    append_zip_entry(&mut archive, options, "manifest.json", manifest_json.as_bytes())?;
    append_zip_entry(&mut archive, options, "document.json", document_json.as_bytes())?;

    for entry in referenced_assets {
        let bytes = load_asset_bytes(entry)?;
        append_zip_entry(&mut archive,options, entry, &bytes)?;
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
    bytes:&[u8]
) -> Result<(), ArchiveError> {
    archive
        .start_file(entry_name,options)
        .map_err(|err| ArchiveError::Zip(err.to_string()))?;
    archive.write_all(bytes)?;
    Ok(())
}