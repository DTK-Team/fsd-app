use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_LOG_FILE_NAME: &str = "app.log";
pub const DEFAULT_MAX_LOG_BYTES: u64 = 5 * 1024 * 1024; // 5 MiB / file
pub const DEFAULT_MAX_BACKUP_FILES: usize = 3; // app.log + .1..=.3 (~20 MiB tối đa)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Debug)]
pub struct RotatingFileLogger {
    path: PathBuf,
    max_bytes: u64,
    max_backups: usize,
}

impl RotatingFileLogger {
    pub fn new(path: PathBuf, max_bytes: u64, max_backups: usize) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        Ok(Self {
            path,
            max_bytes: max_bytes.max(1),
            max_backups,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write_line(&self, level: LogLevel, message: &str) -> io::Result<()> {
        let entry = format_log_entry(SystemTime::now(), level, message);
        let entry_bytes = entry.as_bytes();

        let current_len = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if current_len > 0 && current_len.saturating_add(entry_bytes.len() as u64) > self.max_bytes {
            self.rotate()?;
        }

        let mut file: File = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(entry_bytes)?;
        file.flush()
    }

    fn backup_path(&self, index: usize) -> PathBuf {
        let file_name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| DEFAULT_LOG_FILE_NAME.to_string());
        self.path.with_file_name(format!("{file_name}.{index}"))
    }

    fn rotate(&self) -> io::Result<()> {
        if self.max_backups == 0 {
            if self.path.exists() {
                let _ = File::create(&self.path)?;
            }
            return Ok(());
        }

        let oldest = self.backup_path(self.max_backups);
        if oldest.exists() {
            let _ = fs::remove_file(&oldest);
        }

        for index in (1..self.max_backups).rev() {
            let src = self.backup_path(index);
            if src.exists() {
                let dst = self.backup_path(index + 1);
                let _ = fs::remove_file(&dst);
                fs::rename(&src, &dst)?;
            }
        }

        if self.path.exists() {
            let first_backup = self.backup_path(1);
            let _ = fs::remove_file(&first_backup);
            fs::rename(&self.path, &first_backup)?;
        }

        Ok(())
    }
}

static GLOBAL_LOGGER: OnceLock<Mutex<Option<RotatingFileLogger>>> = OnceLock::new();

fn global_slot() -> &'static Mutex<Option<RotatingFileLogger>> {
    GLOBAL_LOGGER.get_or_init(|| Mutex::new(None))
}

/// Khởi tạo logger xoay vòng theo kích thước tại `<log_dir>/app.log`.
pub fn init_file_logger(
    log_dir: &Path,
    max_bytes: u64,
    max_backups: usize,
) -> io::Result<PathBuf> {
    let log_path = log_dir.join(DEFAULT_LOG_FILE_NAME);
    let logger = RotatingFileLogger::new(log_path.clone(), max_bytes, max_backups)?;
    let mut guard = global_slot().lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(logger);
    Ok(log_path)
}

pub fn current_log_file_path() -> Option<PathBuf> {
    let guard = global_slot().lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map(|logger| logger.path().to_path_buf())
}

pub fn log_info(message: &str) {
    log_message(LogLevel::Info, message);
}

pub fn log_warn(message: &str) {
    log_message(LogLevel::Warn, message);
}

pub fn log_error(message: &str) {
    log_message(LogLevel::Error, message);
}

fn log_message(level: LogLevel, message: &str) {
    let guard = global_slot().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(logger) = guard.as_ref() {
        if let Err(err) = logger.write_line(level, message) {
            eprintln!("[logger] ghi log thất bại ({err}): {message}");
        }
        return;
    }
    drop(guard);

    match level {
        LogLevel::Info => println!("{message}"),
        LogLevel::Warn | LogLevel::Error => eprintln!("{message}"),
    }
}

fn format_log_entry(now: SystemTime, level: LogLevel, message: &str) -> String {
    let timestamp = format_utc_rfc3339_millis(now);
    let single_line = message.replace('\r', "").replace('\n', "\\n");
    format!("{timestamp} [{}] {single_line}\n", level.as_str())
}

fn format_utc_rfc3339_millis(now: SystemTime) -> String {
    let duration = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = duration.as_secs();
    let millis = duration.subsec_millis();

    let days = (total_secs / 86_400) as i64;
    let secs_of_day = total_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

// Thuật toán chuyển đổi ngày từ Unix epoch sang lịch Gregory (Howard Hinnant).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_log_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("fsd-logger-test-{label}-{nanos}"))
    }

    #[test]
    fn formats_utc_timestamp_and_sanitizes_multiline() {
        let ts = UNIX_EPOCH + Duration::from_millis(1_735_144_778_123);
        let entry = format_log_entry(ts, LogLevel::Info, "line1\nline2\r\nline3");
        assert!(entry.starts_with("2024-12-25T16:39:38.123Z [INFO] "));
        assert!(entry.ends_with("line1\\nline2\\nline3\n"));
        assert_eq!(entry.matches('\n').count(), 1);
    }

    #[test]
    fn rotates_files_and_caps_backup_count() {
        let dir = temp_log_dir("rotate");
        let path = dir.join("app.log");
        let logger = RotatingFileLogger::new(path.clone(), 160, 2).expect("create logger");

        for i in 0..12 {
            logger
                .write_line(LogLevel::Info, &format!("[AUTO-SAVE] entry number {i:02} payload"))
                .expect("write log line");
        }

        assert!(path.is_file());
        assert!(logger.backup_path(1).is_file());
        assert!(logger.backup_path(2).is_file());
        assert!(!logger.backup_path(3).exists());

        let active_len = fs::metadata(&path).expect("metadata").len();
        assert!(active_len <= 160, "active log exceeded max_bytes: {active_len}");

        let backup1_content = fs::read_to_string(logger.backup_path(1)).expect("read .1");
        assert!(!backup1_content.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_backups_truncates_instead_of_creating_rotated_files() {
        let dir = temp_log_dir("zero-backup");
        let path = dir.join("app.log");
        let logger = RotatingFileLogger::new(path.clone(), 120, 0).expect("create logger");

        for i in 0..6 {
            logger
                .write_line(LogLevel::Warn, &format!("warning record {i:02} xxxxxxxxx"))
                .expect("write log line");
        }

        assert!(path.is_file());
        assert!(!logger.backup_path(1).exists());
        let content = fs::read_to_string(&path).expect("read active log");
        assert!(content.contains("warning record 05"));
        assert!(!content.contains("warning record 00"));

        let _ = fs::remove_dir_all(&dir);
    }
}
