use std::fmt;
use std::path::{Path, PathBuf};

use fsd_contract::ExportPngFile;
use fsd_core::utils::save::write_bytes_atomic_durable;

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const FORBIDDEN_FILENAME_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    EmptyFilename,
    InvalidPath,
    InvalidPngBytes,
    MissingParentDir,
    InvalidFolder,
    EmptyBatch,
    Io(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFilename => write!(f, "PNG filename cannot be empty."),
            Self::InvalidPath => write!(f, "PNG filename contains invalid path characters."),
            Self::InvalidPngBytes => write!(f, "Invalid PNG image data."),
            Self::MissingParentDir => write!(f, "Destination folder does not exist."),
            Self::InvalidFolder => write!(f, "Selected export folder does not exist."),
            Self::EmptyBatch => write!(f, "No PNG files to save."),
            Self::Io(detail) => write!(f, "Failed to write PNG file: {detail}"),
        }
    }
}

impl std::error::Error for ExportError {}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    WINDOWS_RESERVED_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

fn sanitize_png_filename(raw: &str) -> Result<String, ExportError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ExportError::EmptyFilename);
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(ExportError::InvalidPath);
    }
    let cleaned: String = trimmed
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| {
            if FORBIDDEN_FILENAME_CHARS.contains(&ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let base_trimmed = cleaned.trim().trim_end_matches('.');
    if base_trimmed.is_empty() || base_trimmed == "." || base_trimmed == ".." {
        return Err(ExportError::InvalidPath);
    }

    let has_png_ext = base_trimmed
        .as_bytes()
        .len()
        .checked_sub(4)
        .is_some_and(|idx| base_trimmed.as_bytes()[idx..].eq_ignore_ascii_case(b".png"));
    let stem = if has_png_ext {
        base_trimmed[..base_trimmed.len() - 4].trim_end_matches('.')
    } else {
        base_trimmed
    };
    if stem.is_empty() {
        return Err(ExportError::InvalidPath);
    }
    let safe_stem = if is_windows_reserved_name(stem) {
        format!("{stem}_")
    } else {
        stem.to_string()
    };
    Ok(format!("{safe_stem}.png"))
}

fn ensure_png_extension(mut path: PathBuf) -> PathBuf {
    let has_png = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if !has_png {
        let mut os = path.into_os_string();
        os.push(".png");
        path = PathBuf::from(os);
    }
    path
}

fn validate_png_bytes(bytes: &[u8]) -> Result<(), ExportError> {
    if bytes.len() < PNG_MAGIC.len() || bytes[..PNG_MAGIC.len()] != PNG_MAGIC {
        return Err(ExportError::InvalidPngBytes);
    }
    Ok(())
}

pub fn save_png_file_sync(dest_path: &Path, bytes: &[u8]) -> Result<String, ExportError> {
    validate_png_bytes(bytes)?;
    let final_path = ensure_png_extension(dest_path.to_path_buf());
    if let Some(parent) = final_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(ExportError::MissingParentDir);
        }
    }
    write_bytes_atomic_durable(&final_path, bytes, false)
        .map_err(|err| ExportError::Io(err.to_string()))?;
    Ok(final_path.to_string_lossy().into_owned())
}

pub fn save_png_batch_sync(
    folder_path: &Path,
    files: &[ExportPngFile],
) -> Result<Vec<String>, ExportError> {
    if !folder_path.is_dir() {
        return Err(ExportError::InvalidFolder);
    }
    if files.is_empty() {
        return Err(ExportError::EmptyBatch);
    }

    let mut prepared: Vec<(PathBuf, &[u8])> = Vec::with_capacity(files.len());
    for file in files {
        validate_png_bytes(&file.bytes)?;
        let safe_name = sanitize_png_filename(&file.filename)?;
        prepared.push((folder_path.join(safe_name), &file.bytes));
    }

    let mut saved = Vec::with_capacity(prepared.len());
    for (dest, bytes) in prepared {
        write_bytes_atomic_durable(&dest, bytes, false)
            .map_err(|err| ExportError::Io(err.to_string()))?;
        saved.push(dest.to_string_lossy().into_owned());
    }
    Ok(saved)
}

#[tauri::command]
pub async fn pick_save_png_path(
    app: tauri::AppHandle,
    default_name: String,
    dialog_title: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let file_name = sanitize_png_filename(&default_name).unwrap_or_else(|_| "export.png".to_string());
    let title = dialog_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Export PNG");
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("PNG Image", &["png"])
        .set_file_name(&file_name)
        .save_file(move |picked| {
            let _ = tx.send(picked);
        });

    let picked = rx.await.map_err(|err| err.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .into_path()
        .map_err(|err| ExportError::Io(err.to_string()).to_string())?;
    let final_path = ensure_png_extension(path);
    Ok(Some(final_path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_export_folder(
    app: tauri::AppHandle,
    dialog_title: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let title = dialog_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Select PNG export folder");
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .pick_folder(move |picked| {
            let _ = tx.send(picked);
        });

    let picked = rx.await.map_err(|err| err.to_string())?;
    let Some(folder_path) = picked else {
        return Ok(None);
    };
    let path = folder_path
        .into_path()
        .map_err(|err| ExportError::Io(err.to_string()).to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn save_png_file(dest_path: String, bytes: Vec<u8>) -> Result<String, String> {
    save_png_file_sync(Path::new(&dest_path), &bytes).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn save_png_batch(
    folder_path: String,
    files: Vec<ExportPngFile>,
) -> Result<Vec<String>, String> {
    save_png_batch_sync(Path::new(&folder_path), &files).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-export-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_png_bytes() -> Vec<u8> {
        let mut data = PNG_MAGIC.to_vec();
        data.extend_from_slice(&[0, 0, 0, 0]);
        data
    }

    #[test]
    fn save_png_file_writes_valid_png_and_rejects_invalid_bytes() {
        let dir = temp_dir("single");
        let target = dir.join("screen");
        let saved = save_png_file_sync(&target, &fake_png_bytes()).unwrap();
        assert!(saved.ends_with("screen.png"));
        assert_eq!(fs::read(&saved).unwrap(), fake_png_bytes());

        let err = save_png_file_sync(&dir.join("bad.png"), b"not-a-png").unwrap_err();
        assert_eq!(err, ExportError::InvalidPngBytes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_png_batch_writes_multiple_files_blocks_traversal_and_handles_reserved_names() {
        let dir = temp_dir("batch");
        let files = vec![
            ExportPngFile {
                filename: "Login..v2.png".to_string(),
                bytes: fake_png_bytes(),
            },
            ExportPngFile {
                filename: "CON.png".to_string(),
                bytes: fake_png_bytes(),
            },
        ];
        let saved = save_png_batch_sync(&dir, &files).unwrap();
        assert_eq!(saved.len(), 2);
        assert!(dir.join("Login..v2.png").is_file());
        assert!(dir.join("CON_.png").is_file());

        let bad = vec![ExportPngFile {
            filename: "../escape.png".to_string(),
            bytes: fake_png_bytes(),
        }];
        assert_eq!(
            save_png_batch_sync(&dir, &bad).unwrap_err(),
            ExportError::InvalidPath
        );

        // Tên tiếng Việt nhiều byte tại vị trí len - 4 không được panic
        let utf8_files = vec![
            ExportPngFile {
                filename: "Tiếng".to_string(),
                bytes: fake_png_bytes(),
            },
            ExportPngFile {
                filename: "Bản vẽ 1".to_string(),
                bytes: fake_png_bytes(),
            },
            ExportPngFile {
                filename: "Tiếng...".to_string(),
                bytes: fake_png_bytes(),
            },
            ExportPngFile {
                filename: "Bản vẽ 1.PNG".to_string(),
                bytes: fake_png_bytes(),
            },
        ];
        let utf8_saved = save_png_batch_sync(&dir, &utf8_files).unwrap();
        assert_eq!(utf8_saved.len(), 4);
        assert!(dir.join("Tiếng.png").is_file());
        assert!(dir.join("Bản vẽ 1.png").is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}
