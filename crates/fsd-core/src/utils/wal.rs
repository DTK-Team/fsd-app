use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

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

/// **[BẠN TỰ CODE — DRA-11 Mốc 1a]**
///
/// Ghi nối tiếp 1 frame delta vào cuối file `.wal` và ép `sync_all()` ngay lập tức (spec 2A).
///
/// ### Định dạng nhị phân bắt buộc (Little-Endian)
/// `[WAL_MAGIC: 4B][WAL_VERSION: 1B][payload_len: u32 LE][crc32: u32 LE][payload: payload_len B]`
///
/// ### Yêu cầu chi tiết
/// 1. Nếu `payload.is_empty()` thì trả `Ok(0)` (không ghi frame rỗng).
/// 2. Ép kiểu độ dài sang `u32` và từ chối nếu vượt quá `MAX_WAL_FRAME_BYTES`.
/// 3. Tính `crc = crc32_ieee(payload)`.
/// 4. Đảm bảo thư mục cha tồn tại (`fs::create_dir_all`), kiểm tra `let existed = wal_path.exists()`.
/// 5. Mở file ở chế độ `create(true).append(true)` (trên Unix đặt quyền `0o600` nếu tạo mới).
/// 6. Ghi đủ header (`WAL_HEADER_LEN` byte) + `payload` bằng `write_all`.
/// 7. Gọi `file.sync_all()?` để bảo đảm dữ liệu xuống đĩa trước khi IPC trả `Ok`.
/// 8. Nếu `!existed`, gọi `crate::utils::save::sync_dir(parent)?` để bền vững mục thư mục.
/// 9. Trả về tổng số byte đã ghi (`(WAL_HEADER_LEN + payload.len()) as u64`).
///
/// Lưu ý: không dùng `.unwrap()` / `.expect()` / `panic!()`.
pub fn append_wal_frame_sync(_wal_path: &Path, _payload: &[u8]) -> anyhow::Result<u64> {
    todo!("DRA-11: User implementation — append framed WAL record with CRC32 IEEE + sync_all")
}

/// **[BẠN TỰ CODE — DRA-11 Mốc 1b]**
///
/// Đọc tuần tự toàn bộ các frame hợp lệ từ `wal_path` và import vào `doc`.
///
/// ### Yêu cầu chi tiết
/// 1. Nếu `!wal_path.is_file()` thì trả `Ok(WalReplayReport::default())`.
/// 2. Mở file đọc (dùng `std::io::BufReader`), kiểm tra tổng kích thước `file_len`.
///    Nếu `file_len == 0` thì trả `Ok(WalReplayReport::default())`.
/// 3. Lặp theo vị trí `offset`:
///    - Nếu `offset == file_len`: hết file sạch -> thoát vòng lặp (`truncated = false`).
///    - Nếu `file_len - offset < WAL_HEADER_LEN as u64`: frame cuối bị cắt cụt -> đặt `truncated = true`, thoát vòng lặp.
///    - Đọc đúng `WAL_HEADER_LEN` byte header; tách `magic`, `version`, `payload_len` (u32 LE), `stored_crc` (u32 LE).
///    - Nếu `magic != WAL_MAGIC || version != WAL_VERSION`: đặt `truncated = true`, thoát vòng lặp.
///    - Nếu `payload_len == 0 || payload_len > MAX_WAL_FRAME_BYTES`: đặt `truncated = true`, thoát vòng lặp (CHẶN cấp phát RAM lớn!).
///    - Nếu `u64::from(payload_len) > file_len - offset - WAL_HEADER_LEN as u64`: payload bị cắt cụt -> đặt `truncated = true`, thoát vòng lặp.
///    - Cấp phát `vec![0u8; payload_len as usize]` và `read_exact`.
///    - Nếu `crc32_ieee(&payload) != stored_crc`: payload bị lật bit -> đặt `truncated = true`, thoát vòng lặp.
///    - Gọi `doc.import(&payload)`: nếu `Err(_)` -> đặt `truncated = true`, thoát vòng lặp.
///    - Nếu thành công: `offset += WAL_HEADER_LEN as u64 + u64::from(payload_len)`, `report.valid_bytes = offset`, `report.frames_replayed += 1`.
/// 4. Trả về `Ok(report)` — tuyệt đối giữ nguyên mọi frame hợp lệ đã đọc được trước chỗ hỏng.
///
/// Lưu ý: không dùng `.unwrap()` / `.expect()` / `panic!()`.
pub fn replay_wal_frames(_wal_path: &Path, _doc: &LoroDoc) -> anyhow::Result<WalReplayReport> {
    todo!("DRA-11: User implementation — replay framed WAL records with CRC32 & OOM guard")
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
