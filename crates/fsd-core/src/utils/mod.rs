pub mod fsd_archive;
pub mod logger;
mod save;

pub use logger::{
    current_log_file_path, init_file_logger, log_error, log_info, log_warn, LogLevel,
    RotatingFileLogger, DEFAULT_LOG_FILE_NAME, DEFAULT_MAX_BACKUP_FILES, DEFAULT_MAX_LOG_BYTES,
};
pub use save::save_doc_to_disk;