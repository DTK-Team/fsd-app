use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use loro::{ExportMode, LoroDoc};

use crate::utils::wal::{remove_wal_file, wal_path_for};

static SAVE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
static PATH_WRITE_LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();

/// Nguồn dữ liệu thực tế đã dùng khi nạp `LoroDoc` từ ổ cứng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadSource {
    /// Đọc thành công từ file snapshot chính.
    Primary,
    /// File chính lỗi/thiếu -> đã khôi phục từ file `.bak`.
    Backup,
    /// Chưa có snapshot, `.bak` hay `.wal` trên đĩa (board/phòng mới).
    Empty,
}

/// Kết quả nạp `LoroDoc` kèm thông tin phục hồi để UI hiển thị cảnh báo.
#[derive(Debug)]
pub struct RecoveredLoroDoc {
    pub doc: LoroDoc,
    pub source: LoadSource,
    pub wal_frames_replayed: usize,
    pub wal_truncated: bool,
    pub quarantined_paths: Vec<PathBuf>,
    pub needs_compaction: bool,
}

fn path_lock(path: &Path) -> Arc<Mutex<()>> {
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let map = PATH_WRITE_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

fn unique_tmp_path(path: &Path) -> PathBuf {
    let pid = std::process::id();
    let seq = SAVE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("snapshot");
    path.with_file_name(format!("{stem}.{pid}.{seq}.loro.tmp"))
}

/// Tạo đường dẫn backup dự phòng `.bak` đi kèm file chính (vd: `topic.fsd` -> `topic.fsd.bak`).
pub fn backup_path_for(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| format!("{}.bak", n.to_string_lossy()))
        .unwrap_or_else(|| "snapshot.bak".to_string());
    path.with_file_name(name)
}

/// Đồng bộ metadata của thư mục cha xuống ổ cứng sau khi `rename` hoặc tạo/xóa file.
#[cfg(unix)]
pub fn sync_dir(dir: &Path) -> anyhow::Result<()> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    let handle = File::open(dir)?;
    handle.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
pub fn sync_dir(_dir: &Path) -> anyhow::Result<()> {
    Ok(())
}

/// Di chuyển file hỏng sang `<ten>.corrupt-<unix_ms>` để bảo toàn bằng chứng debug và tránh ghi đè.
pub fn quarantine_corrupt_file(path: &Path) -> anyhow::Result<Option<PathBuf>> {
    if !path.is_file() {
        return Ok(None);
    }
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let seq = SAVE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .map(|n| format!("{}.corrupt-{ts_ms}-{seq}", n.to_string_lossy()))
        .unwrap_or_else(|| format!("corrupt-{ts_ms}-{seq}"));
    let dest = path.with_file_name(name);
    fs::rename(path, &dest)?;
    if let Some(parent) = path.parent() {
        let _ = sync_dir(parent);
    }
    Ok(Some(dest))
}

fn write_bytes_atomic_durable_unlocked(
    path: &Path,
    bytes: &[u8],
    mode_0600: bool,
) -> anyhow::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent_dir) = parent {
        fs::create_dir_all(parent_dir)?;
    }
    let tmp_path = unique_tmp_path(path);
    let write_res = (|| -> anyhow::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        #[cfg(unix)]
        if mode_0600 {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
        }
        #[cfg(not(unix))]
        let _ = mode_0600;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, path)?;
        if let Some(parent_dir) = parent {
            sync_dir(parent_dir)?;
        }
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

/// Ghi file an toàn bền vững: khóa theo path -> file `.tmp` duy nhất -> `sync_all` -> `rename` -> `sync_dir`.
pub fn write_bytes_atomic_durable(
    path: &Path,
    bytes: &[u8],
    mode_0600: bool,
) -> anyhow::Result<()> {
    let lock = path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    write_bytes_atomic_durable_unlocked(path, bytes, mode_0600)
}

/// Ghi file an toàn kèm sao lưu `.bak` chỉ khi file cũ đọc được và vượt qua hàm `validate_existing`.
pub fn write_bytes_atomic_with_backup<F>(
    path: &Path,
    bytes: &[u8],
    mode_0600: bool,
    validate_existing: F,
) -> anyhow::Result<()>
where
    F: FnOnce(&[u8]) -> bool,
{
    let lock = path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());

    if path.is_file()
        && let Ok(existing) = fs::read(path)
        && !existing.is_empty()
        && validate_existing(&existing)
    {
        let bak_path = backup_path_for(path);
        write_bytes_atomic_durable_unlocked(&bak_path, &existing, mode_0600)?;
    }

    write_bytes_atomic_durable_unlocked(path, bytes, mode_0600)
}

fn is_valid_loro_snapshot(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let probe = LoroDoc::new();
    probe.import(bytes).is_ok()
}

/// Xóa snapshot chính cùng toàn bộ sidecar (`.bak`, `.wal`, và `.loro.tmp` còn sót).
pub fn remove_doc_sidecars(path: &Path) {
    let lock = path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());

    let bak_path = backup_path_for(path);
    let wal_path = wal_path_for(path);
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(&bak_path);
    let _ = remove_wal_file(&wal_path);
    if let Some(stem) = path.file_name().and_then(|n| n.to_str()) {
        let _ = fs::remove_file(path.with_file_name(format!("{stem}.conflicts.json")));
    }

    let legacy_tmp = path.with_extension("loro.tmp");
    let _ = fs::remove_file(legacy_tmp);

    if let (Some(parent), Some(stem)) = (
        path.parent(),
        path.file_name().and_then(|n| n.to_str()),
    ) && let Ok(entries) = fs::read_dir(parent)
    {
        let prefix = format!("{stem}.");
        for entry in entries.flatten() {
            let candidate = entry.path();
            if let Some(name) = candidate.file_name().and_then(|n| n.to_str())
                && name.starts_with(&prefix)
                && name.ends_with(".tmp")
            {
                let _ = fs::remove_file(&candidate);
            }
        }
    }
}

/// Bản đồng bộ của `save_doc_to_disk` (dùng trong `spawn_blocking` hoặc lúc shutdown).
pub fn save_doc_to_disk_sync(doc: &LoroDoc, path: &Path) -> anyhow::Result<()> {
    let bytes: Vec<u8> = doc.export(ExportMode::Snapshot)?;
    write_bytes_atomic_with_backup(path, &bytes, false, is_valid_loro_snapshot)?;
    let wal_path = wal_path_for(path);
    if wal_path.exists() {
        remove_wal_file(&wal_path)?;
        if let Some(parent) = wal_path.parent() {
            let _ = sync_dir(parent);
        }
    }
    Ok(())
}

/// Xuất toàn bộ snapshot của `LoroDoc`, sao lưu bản cũ hợp lệ sang `.bak`, ghi bền vững và xóa `.wal`.
pub async fn save_doc_to_disk(doc: &LoroDoc, path: &Path) -> anyhow::Result<()> {
    let doc_clone = doc.clone();
    let path_clone = path.to_path_buf();
    tokio::task::spawn_blocking(move || save_doc_to_disk_sync(&doc_clone, &path_clone))
        .await
        .map_err(|err| anyhow::anyhow!("save_doc_to_disk join error: {err}"))?
}

fn try_import_snapshot_file(path: &Path) -> anyhow::Result<LoroDoc> {
    let bytes = fs::read(path)?;
    if bytes.is_empty() {
        anyhow::bail!("snapshot file is empty: {}", path.display());
    }
    let doc = LoroDoc::new();
    doc.import(&bytes)?;
    Ok(doc)
}

/// Nạp `LoroDoc` theo chuỗi khôi phục chuẩn spec 3A:
/// `snapshot chính + WAL` -> (lỗi thì quarantine `.corrupt-*`) -> `.bak + WAL`.
///
/// Nếu cả file chính và `.bak` đều tồn tại nhưng hỏng hết, hàm trả `Err(...)` rõ ràng
/// (tuyệt đối không trả `LoroDoc` rỗng để đè mất dữ liệu của người dùng).
pub fn load_loro_doc_with_recovery(snapshot_path: &Path) -> anyhow::Result<RecoveredLoroDoc> {
    let bak_path = backup_path_for(snapshot_path);
    let wal_path = wal_path_for(snapshot_path);
    let mut quarantined_paths = Vec::new();
    let mut had_corrupt_snapshot = false;

    let (doc, source) = if snapshot_path.is_file() {
        match try_import_snapshot_file(snapshot_path) {
            Ok(doc) => (doc, LoadSource::Primary),
            Err(primary_err) => {
                had_corrupt_snapshot = true;
                crate::utils::log_warn(&format!(
                    "[recovery] snapshot chính lỗi ({}): {primary_err}; chuyển sang cách ly và đọc .bak",
                    snapshot_path.display()
                ));
                if let Some(q) = quarantine_corrupt_file(snapshot_path)? {
                    quarantined_paths.push(q);
                }
                if bak_path.is_file() {
                    match try_import_snapshot_file(&bak_path) {
                        Ok(bak_doc) => (bak_doc, LoadSource::Backup),
                        Err(bak_err) => {
                            if let Some(q) = quarantine_corrupt_file(&bak_path)? {
                                quarantined_paths.push(q);
                            }
                            anyhow::bail!(
                                "Cả snapshot chính ({primary_err}) lẫn bản dự phòng .bak ({bak_err}) đều bị hỏng"
                            );
                        }
                    }
                } else {
                    anyhow::bail!("Snapshot chính bị hỏng ({primary_err}) và không có bản dự phòng .bak");
                }
            }
        }
    } else if bak_path.is_file() {
        match try_import_snapshot_file(&bak_path) {
            Ok(bak_doc) => (bak_doc, LoadSource::Backup),
            Err(bak_err) => {
                if let Some(q) = quarantine_corrupt_file(&bak_path)? {
                    quarantined_paths.push(q);
                }
                anyhow::bail!("Không thấy snapshot chính và bản dự phòng .bak cũng bị hỏng ({bak_err})");
            }
        }
    } else {
        (LoroDoc::new(), LoadSource::Empty)
    };

    let wal_report = if wal_path.is_file() {
        crate::utils::wal::replay_wal_frames(&wal_path, &doc)?
    } else {
        crate::utils::wal::WalReplayReport::default()
    };

    let needs_compaction = had_corrupt_snapshot
        || source == LoadSource::Backup
        || wal_report.frames_replayed > 0
        || wal_report.truncated;

    Ok(RecoveredLoroDoc {
        doc,
        source,
        wal_frames_replayed: wal_report.frames_replayed,
        wal_truncated: wal_report.truncated,
        quarantined_paths,
        needs_compaction,
    })
}

/// Khôi phục thư mục `assets/` nếu app crash đúng giữa lúc swap (`assets.bak` còn, `assets` mất).
pub fn recover_interrupted_asset_swap(board_assets_dir: &Path) -> anyhow::Result<bool> {
    let backup_dir = board_assets_dir.with_extension("bak");
    if backup_dir.is_dir() && !board_assets_dir.exists() {
        fs::rename(&backup_dir, board_assets_dir)?;
        if let Some(parent) = board_assets_dir.parent() {
            let _ = sync_dir(parent);
        }
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fsd-save-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn doc_with_value(key: &str, val: &str) -> LoroDoc {
        let doc = LoroDoc::new();
        doc.get_map("nodes").insert(key, val).expect("insert");
        doc.commit();
        doc
    }

    #[tokio::test]
    async fn save_doc_creates_backup_of_previous_valid_snapshot_and_clears_wal() {
        let dir = temp_dir("backup");
        let path = dir.join("topic.fsd");
        let bak = backup_path_for(&path);
        let wal = wal_path_for(&path);

        let v1 = doc_with_value("n1", "v1");
        save_doc_to_disk(&v1, &path).await.expect("save v1");
        assert!(path.is_file());
        assert!(!bak.exists());

        fs::write(&wal, b"dummy-wal-bytes").expect("create dummy wal");
        let v2 = doc_with_value("n1", "v2");
        save_doc_to_disk(&v2, &path).await.expect("save v2");

        assert!(bak.is_file(), ".bak should preserve v1");
        assert!(!wal.exists(), ".wal should be removed after durable snapshot");

        let restored_bak = try_import_snapshot_file(&bak).expect("bak valid");
        let bak_val = restored_bak
            .get_map("nodes")
            .get("n1")
            .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).cloned());
        assert_eq!(bak_val.as_ref().map(|s| s.as_str()), Some("v1"));

        let restored_main = try_import_snapshot_file(&path).expect("main valid");
        let main_val = restored_main
            .get_map("nodes")
            .get("n1")
            .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).cloned());
        assert_eq!(main_val.as_ref().map(|s| s.as_str()), Some("v2"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_is_never_overwritten_by_corrupt_primary_file() {
        let dir = temp_dir("no-corrupt-bak");
        let path = dir.join("topic.fsd");
        let bak = backup_path_for(&path);

        let v1 = doc_with_value("n1", "safe");
        save_doc_to_disk_sync(&v1, &path).expect("save v1");
        let v2 = doc_with_value("n1", "safe-v2");
        save_doc_to_disk_sync(&v2, &path).expect("save v2");
        let good_bak_bytes = fs::read(&bak).expect("read good bak");

        // Ghi rác vào file chính rồi lưu lại bản lành mới -> .bak phải giữ bản lành cũ.
        fs::write(&path, b"corrupted garbage").expect("corrupt main");
        let v3 = doc_with_value("n1", "safe-v3");
        save_doc_to_disk_sync(&v3, &path).expect("save v3");

        assert_eq!(fs::read(&bak).expect("read bak after"), good_bak_bytes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quarantine_corrupt_file_moves_file_and_keeps_content() {
        let dir = temp_dir("quarantine");
        let path = dir.join("broken.fsd");
        fs::write(&path, b"bad-data").expect("write broken");

        let moved = quarantine_corrupt_file(&path)
            .expect("quarantine ok")
            .expect("moved path");
        assert!(!path.exists());
        assert!(moved.is_file());
        assert_eq!(fs::read(&moved).expect("read moved"), b"bad-data");
        assert!(
            moved
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("broken.fsd.corrupt-"))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_doc_sidecars_cleans_primary_bak_wal_and_tmp() {
        let dir = temp_dir("sidecars");
        let path = dir.join("topic.fsd");
        let bak = backup_path_for(&path);
        let wal = wal_path_for(&path);
        let tmp = dir.join("topic.fsd.123.1.loro.tmp");

        fs::write(&path, b"main").expect("main");
        fs::write(&bak, b"bak").expect("bak");
        fs::write(&wal, b"wal").expect("wal");
        fs::write(&tmp, b"tmp").expect("tmp");

        remove_doc_sidecars(&path);
        assert!(!path.exists());
        assert!(!bak.exists());
        assert!(!wal.exists());
        assert!(!tmp.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recover_interrupted_asset_swap_restores_backup_dir() {
        let dir = temp_dir("asset-swap");
        let assets = dir.join("assets");
        let bak = assets.with_extension("bak");
        fs::create_dir_all(&bak).expect("create assets.bak");
        fs::write(bak.join("hero.png"), b"png-bytes").expect("write asset");

        let recovered = recover_interrupted_asset_swap(&assets).expect("recover ok");
        assert!(recovered);
        assert!(assets.is_dir());
        assert!(!bak.exists());
        assert_eq!(fs::read(assets.join("hero.png")).expect("read asset"), b"png-bytes");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_recovery_rejects_when_both_primary_and_backup_are_corrupt() {
        let dir = temp_dir("double-corrupt");
        let path = dir.join("topic.fsd");
        let bak = backup_path_for(&path);
        fs::write(&path, b"garbage-main").expect("write bad main");
        fs::write(&bak, b"garbage-bak").expect("write bad bak");

        let err = load_loro_doc_with_recovery(&path).unwrap_err();
        assert!(err.to_string().contains("hỏng"));
        assert!(!path.exists());
        assert!(!bak.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_recovery_falls_back_to_backup_when_primary_is_empty() {
        let dir = temp_dir("empty-primary-bak");
        let path = dir.join("topic.fsd");
        let bak = backup_path_for(&path);
        let good = doc_with_value("n1", "from-bak");
        save_doc_to_disk_sync(&good, &bak).expect("write good bak");
        fs::write(&path, []).expect("write 0-byte primary");

        let recovered = load_loro_doc_with_recovery(&path).expect("recover from bak");
        assert_eq!(recovered.source, LoadSource::Backup);
        assert!(recovered.needs_compaction);
        assert_eq!(recovered.quarantined_paths.len(), 1);
        let val = recovered
            .doc
            .get_map("nodes")
            .get("n1")
            .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).cloned());
        assert_eq!(val.as_ref().map(|s| s.as_str()), Some("from-bak"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn concurrent_atomic_saves_leave_no_tmp_files_and_valid_snapshot() {
        let dir = temp_dir("concurrent");
        let path = dir.join("topic.fsd");
        let mut handles = Vec::new();
        for i in 0..16 {
            let p = path.clone();
            handles.push(tokio::spawn(async move {
                let doc = doc_with_value("k", &format!("v-{i}"));
                save_doc_to_disk(&doc, &p).await
            }));
        }
        for h in handles {
            h.await.expect("join").expect("save ok");
        }
        assert!(try_import_snapshot_file(&path).is_ok());
        let leftover_tmps = fs::read_dir(&dir)
            .expect("read dir")
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.ends_with(".tmp"))
            })
            .count();
        assert_eq!(leftover_tmps, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
