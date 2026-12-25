use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use loro::{ExportMode, LoroDoc};

static SAVE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_loro_tmp_path(path: &Path) -> PathBuf {
    let pid = std::process::id();
    let seq = SAVE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("snapshot");
    path.with_file_name(format!("{stem}.{pid}.{seq}.loro.tmp"))
}

/// Xuất toàn bộ snapshot của LoroDoc và ghi đè an toàn xuống ổ cứng
pub async fn save_doc_to_disk(doc: &LoroDoc, path: &Path) -> anyhow::Result<()> {
    // 1. Xuất toàn bộ snapshot hiện tại (lấy hết dữ liệu phòng, layers, components, perms)
    let bytes: Vec<u8> = doc.export(ExportMode::Snapshot)?;

    // 2. Ghi ra file tạm duy nhất cho mỗi lượt ghi rồi rename đè sang file chính
    // (tránh race ENOENT/corrupt khi auto-save, set_peer_role và shutdown chạy đồng thời)
    let tmp_path: PathBuf = unique_loro_tmp_path(path);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }

    if let Err(err) = tokio::fs::write(&tmp_path, &bytes).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err.into());
    }
    if let Err(err) = tokio::fs::rename(&tmp_path, path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err.into());
    }

    Ok(())
}

