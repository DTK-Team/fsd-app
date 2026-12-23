use std::path::PathBuf;

use loro::{ExportMode, LoroDoc};

/// Xuất toàn bộ snapshot của LoroDoc và ghi đè an toàn xuống ổ cứng
pub async fn save_doc_to_disk(doc: &LoroDoc, path: &PathBuf) -> anyhow::Result<()> {
    // 1. Xuất toàn bộ snapshot hiện tại (lấy hết dữ liệu phòng, layers, components, perms)
    let bytes: Vec<u8> = doc.export(ExportMode::Snapshot)?;

    // 2. Ghi ra file tạm trước rồi rename đè sang file chính (tránh mất dữ liệu nếu tắt máy ngang)
    let tmp_path: PathBuf = path.with_extension("loro.tmp");
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    tokio::fs::write(&tmp_path, &bytes).await?;
    tokio::fs::rename(&tmp_path, path).await?;

    Ok(())
}

