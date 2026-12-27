use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::io::{BufReader, Read, Write};

use loro::LoroDoc;

/// Magic bytes nhận diện frame WAL hợp lệ của FSD.
pub const WAL_MAGIC: [u8; 4] = *b"FWAL";

/// Phiên bản định dạng nhị phân WAL hiện tại.
pub const WAL_VERSION: u8 = 1;

/// Độ dài header cố định: `magic(4) + version(1) + payload_len(u32 LE, 4) + crc32(u32 LE, 4)`.
pub const WAL_HEADER_LEN: usize = 4 + 1 + 4 + 4;

/// Giới hạn kích thước 1 frame WAL (16 MiB) để chống OOM/DoS khi header bị lỗi/giả mạo.
pub const MAX_WAL_FRAME_BYTES: u32 = 16 * 1024 * 1024;

/// Ngưỡng dung lượng WAL để tự động compact ra snapshot chính (spec 2A: 512 KiB).
pub const WAL_COMPACT_MAX_BYTES: u64 = 512 * 1024;

/// Ngưỡng số frame WAL để tự động compact ra snapshot chính (spec 2A: 200 frame).
pub const WAL_COMPACT_MAX_FRAMES: usize = 200;

/// Báo cáo kết quả phát lại WAL khi mở lại phòng/board.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalReplayReport {
    /// Số frame hợp lệ đã import thành công vào `LoroDoc`.
    pub frames_replayed: usize,
    /// Số byte hợp lệ tính từ đầu file WAL (dùng để truncate phần đuôi hỏng).
    pub valid_bytes: u64,
    /// `true` nếu gặp EOF giữa chừng, sai magic/version, vượt ngưỡng, sai CRC32 hoặc lỗi import.
    pub truncated: bool,
}

/// Tạo đường dẫn file WAL đi kèm snapshot chính (vd: `topic.fsd` -> `topic.fsd.wal`).
pub fn wal_path_for(snapshot_path: &Path) -> PathBuf {
    let file_name = snapshot_path
        .file_name()
        .map(|name| format!("{}.wal", name.to_string_lossy()))
        .unwrap_or_else(|| "document.loro.wal".to_string());
    snapshot_path.with_file_name(file_name)
}

/// Tính checksum CRC32 IEEE 802.3 (đa thức đảo `0xEDB8_8320`) bằng Rust thuần.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Kiểm tra xem WAL đã vượt ngưỡng cần compact ra snapshot chính hay chưa (spec 2A).
pub fn should_compact_wal(wal_path: &Path, frames_since_compact: usize) -> bool {
    if frames_since_compact >= WAL_COMPACT_MAX_FRAMES {
        return true;
    }
    fs::metadata(wal_path)
        .map(|meta| meta.len() >= WAL_COMPACT_MAX_BYTES)
        .unwrap_or(false)
}

/// Xóa file WAL sau khi snapshot chính đã được ghi bền vững (`write -> sync_all -> rename -> sync_dir`).
pub fn remove_wal_file(wal_path: &Path) -> anyhow::Result<()> {
    match fs::remove_file(wal_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Cắt bỏ phần đuôi hỏng của file WAL về đúng `valid_bytes` và `sync_all`.
pub fn truncate_wal_to_valid_prefix(wal_path: &Path, valid_bytes: u64) -> anyhow::Result<()> {
    if !wal_path.is_file() {
        return Ok(());
    }
    let file = OpenOptions::new().write(true).open(wal_path)?;
    file.set_len(valid_bytes)?;
    file.sync_all()?;
    Ok(())
}

/// Ghi nối tiếp 1 frame delta vào cuối file `.wal` và ép `sync_all()` ngay lập tức (spec 2A).
pub fn append_wal_frame_sync(wal_path: &Path, payload: &[u8]) -> anyhow::Result<u64> {
    if payload.is_empty(){ return Ok(0);}

    // Chặn frame vượt 16 Mib để đồng bộ với giới hạn chống OOM khi replay.
    let payload_len = u32::try_from(payload.len())
        .ok()
        .filter(|&len| len <= MAX_WAL_FRAME_BYTES)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "WAL frame vượt giới hạn {} bytes (nhận {} bytes)",
                MAX_WAL_FRAME_BYTES,
                payload.len()
            )
        })?;

    let crc = crc32_ieee(payload);
    let mut header = [0u8; WAL_HEADER_LEN];
    header[0..4].copy_from_slice(&WAL_MAGIC);
    header[4] = WAL_VERSION;
    header[5..9].copy_from_slice(&payload_len.to_le_bytes());
    header[9..13].copy_from_slice(&crc.to_le_bytes());

    let parent_dir = wal_path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent_dir {
        fs::create_dir_all(parent)?;
    }

    let existed = wal_path.exists();
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    if !existed{
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(wal_path)?;
    file.write_all(&header)?;
    file.write_all(payload)?;
    file.sync_all()?;

    // Chỉ cần fsync thư mục cha khi vừa tạo file WAL mới để bền vững directory entry
    if !existed {
        if let Some(parent) = parent_dir{
            crate::utils::save::sync_dir(parent)?;
        }
    }

    Ok((WAL_HEADER_LEN + payload.len()) as u64)
}

/// Đọc tuần tự toàn bộ các frame hợp lệ từ `wal_path` và import vào `doc`.
pub fn replay_wal_frames(wal_path: &Path, doc: &LoroDoc) -> anyhow::Result<WalReplayReport> {
    if !wal_path.is_file(){
        return Ok(WalReplayReport::default());
    }

    let file = fs::File::open(wal_path)?;
    let file_len = file.metadata()?.len();
    if file_len == 0 {
        return Ok(WalReplayReport::default());
    }

    let mut reader = BufReader::new(file);
    let mut report = WalReplayReport::default();
    let mut offset:u64 = 0;

    while offset < file_len {
        let remaining = file_len - offset;
        if remaining < WAL_HEADER_LEN as u64 {
            report.truncated = true;
            break;
        }

        let mut header = [0u8; WAL_HEADER_LEN];
        if reader.read_exact(&mut header).is_err() {
            report.truncated = true;
            break;
        }

        let magic = &header[0..4];
        let version = header[4];
        let payload_len = u32::from_le_bytes([header[5],header[6],header[7],header[8]]);
        let stored_crc = u32::from_le_bytes([header[9],header[10],header[11],header[12]]);

        let header_invalid = magic != WAL_MAGIC || version != WAL_VERSION || payload_len == 0 || payload_len > MAX_WAL_FRAME_BYTES;
        // Chặn OOM trước khi cấp phát Vec dựa trên payload_len trong header bị lỗi/giả mạo.
        let payload_truncated = u64::from(payload_len) > remaining - WAL_HEADER_LEN as u64;
        if header_invalid || payload_truncated {
            report.truncated = true;
            break;
        }

        let mut payload = vec![0u8; payload_len as usize];
        if reader.read_exact(&mut payload).is_err() {
            report.truncated = true;
            break;
        }

        if crc32_ieee(&payload) != stored_crc || doc.import(&payload).is_err() {
            report.truncated = true;
            break;
        }

        offset += WAL_HEADER_LEN as u64 + u64::from(payload_len);
        report.valid_bytes = offset;
        report.frames_replayed += 1;
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loro::ExportMode;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_wal_path(label: &str) -> (PathBuf, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fsd-wal-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp wal dir");
        let wal = dir.join("room.fsd.wal");
        (dir, wal)
    }

    fn export_step_delta(doc: &LoroDoc, key: &str, value: &str) -> Vec<u8> {
        let before = doc.oplog_vv();
        doc.get_map("nodes").insert(key, value).expect("insert");
        doc.commit();
        doc.export(ExportMode::updates(&before))
            .expect("export delta")
    }

    #[test]
    fn crc32_ieee_matches_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn wal_path_for_keeps_fsd_extension() {
        let path = PathBuf::from("/tmp/rooms/abc123.fsd");
        assert_eq!(wal_path_for(&path), PathBuf::from("/tmp/rooms/abc123.fsd.wal"));
    }

    #[test]
    fn should_compact_wal_respects_frame_and_byte_thresholds() {
        let (dir, wal) = temp_wal_path("compact-threshold");
        assert!(!should_compact_wal(&wal, 0));
        assert!(should_compact_wal(&wal, WAL_COMPACT_MAX_FRAMES));
        fs::write(&wal, vec![0u8; WAL_COMPACT_MAX_BYTES as usize]).expect("write big wal");
        assert!(should_compact_wal(&wal, 1));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_append_and_replay_five_frames_round_trip() {
        let (dir, wal) = temp_wal_path("roundtrip");
        let writer = LoroDoc::new();
        for i in 0..5 {
            let delta = export_step_delta(&writer, &format!("n{i}"), &format!("val-{i}"));
            let written = append_wal_frame_sync(&wal, &delta).expect("append frame");
            assert_eq!(written, (WAL_HEADER_LEN + delta.len()) as u64);
        }

        let reader = LoroDoc::new();
        let report = replay_wal_frames(&wal, &reader).expect("replay wal");
        assert_eq!(report.frames_replayed, 5);
        assert!(!report.truncated);
        assert!(report.valid_bytes > 0);
        for i in 0..5 {
            let val = reader
                .get_map("nodes")
                .get(&format!("n{i}"))
                .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).cloned());
            assert_eq!(
                val.as_ref().map(|s| s.as_str()),
                Some(format!("val-{i}").as_str())
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_replay_missing_or_empty_file_is_clean() {
        let (dir, wal) = temp_wal_path("empty");
        let doc = LoroDoc::new();
        let missing = replay_wal_frames(&wal, &doc).expect("missing wal ok");
        assert_eq!(missing, WalReplayReport::default());

        fs::write(&wal, []).expect("create empty wal");
        let empty = replay_wal_frames(&wal, &doc).expect("empty wal ok");
        assert_eq!(empty, WalReplayReport::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_replay_preserves_valid_prefix_when_tail_is_truncated() {
        let (dir, wal) = temp_wal_path("truncated");
        let writer = LoroDoc::new();
        let d1 = export_step_delta(&writer, "a", "1");
        let d2 = export_step_delta(&writer, "b", "2");
        let n1 = append_wal_frame_sync(&wal, &d1).expect("append 1");
        let _n2 = append_wal_frame_sync(&wal, &d2).expect("append 2");

        // Mô phỏng mất điện khi đang ghi dở frame 2.
        let file = OpenOptions::new().write(true).open(&wal).expect("open wal");
        file.set_len(n1 + 5).expect("truncate mid-frame");

        let reader = LoroDoc::new();
        let report = replay_wal_frames(&wal, &reader).expect("replay partial");
        assert_eq!(report.frames_replayed, 1);
        assert!(report.truncated);
        assert_eq!(report.valid_bytes, n1);
        assert!(reader.get_map("nodes").get("a").is_some());
        assert!(reader.get_map("nodes").get("b").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_replay_rejects_corrupt_crc_and_bad_magic() {
        let (dir, wal) = temp_wal_path("bitflip");
        let writer = LoroDoc::new();
        let d1 = export_step_delta(&writer, "ok", "yes");
        let d2 = export_step_delta(&writer, "bad", "no");
        let n1 = append_wal_frame_sync(&wal, &d1).expect("append 1");
        append_wal_frame_sync(&wal, &d2).expect("append 2");

        let mut raw = fs::read(&wal).expect("read wal");
        let last = raw.len() - 1;
        raw[last] ^= 0xFF;
        fs::write(&wal, &raw).expect("corrupt last byte");

        let reader = LoroDoc::new();
        let report = replay_wal_frames(&wal, &reader).expect("replay rejects bad crc");
        assert_eq!(report.frames_replayed, 1);
        assert!(report.truncated);
        assert_eq!(report.valid_bytes, n1);

        // Ghi sai magic ngay đầu file.
        fs::write(&wal, b"BADM\x01\x01\x00\x00\x00\x00\x00\x00\x00x").expect("write bad magic");
        let reader2 = LoroDoc::new();
        let report2 = replay_wal_frames(&wal, &reader2).expect("bad magic handled");
        assert_eq!(report2.frames_replayed, 0);
        assert!(report2.truncated);
        assert_eq!(report2.valid_bytes, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_replay_blocks_oom_payload_length_attack() {
        let (dir, wal) = temp_wal_path("oom");
        let mut file = fs::File::create(&wal).expect("create evil wal");
        file.write_all(&WAL_MAGIC).expect("magic");
        file.write_all(&[WAL_VERSION]).expect("version");
        file.write_all(&u32::MAX.to_le_bytes()).expect("huge len");
        file.write_all(&0u32.to_le_bytes()).expect("fake crc");
        drop(file);

        let reader = LoroDoc::new();
        let report = replay_wal_frames(&wal, &reader).expect("oom frame blocked");
        assert_eq!(report.frames_replayed, 0);
        assert!(report.truncated);
        assert_eq!(report.valid_bytes, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wal_append_rejects_empty_and_oversized_payload() {
        let (dir, wal) = temp_wal_path("bounds");
        assert_eq!(append_wal_frame_sync(&wal, &[]).expect("empty ok"), 0);
        assert!(!wal.exists());

        let oversized = vec![1u8; MAX_WAL_FRAME_BYTES as usize + 1];
        assert!(append_wal_frame_sync(&wal, &oversized).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
