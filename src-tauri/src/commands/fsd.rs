use std::path::PathBuf;

use fsd_contract::ContractError;
use fsd_core::utils::fsd_archive::{
    collect_referenced_assets, write_fsd_zip_atomic, ArchiveError,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::utils::{acl::manifest, config::CapabilityEntry::Reference};

// Lỗi IPC trả về cho Frontend khi xuất `.fsd` thất bại.
#[derive(Debug,Clone,Serialize,Deserialize, Type)]
#[serde(rename_all= "camelCase", tag = "kind")]
pub enum ExportFsdError {
    Contract(ContractError),
    Io {message: String},
}

impl From<ArchiveError> for ExportFsdError {
    fn from(err: ArchiveError) -> Self {
        Self::Io {
            message: err.to_string(),
        }
    }
}

// Xuất board hiện tại ra tệp `.fsd` (ZIP) trên luồng blocking để không chặn UI/async runtime.
#[tauri::command]
#[specta::specta]
pub async fn export_fsd_archive(
    state: tauri::State<'_, AppState>,
    board_id: String,
    dest_path: PathBuf
) -> Result<(), ExportFsdError> {
    let bundle = state
        .build_fsd_bundle(&board_id)
        .await
        .map_err(|err| ExportFsdError::Io { message: err.to_string() })?;

    let reference_assets = collect_referenced_assets(&bundle.document)?;
    let manifest_json = serialize_pretty(&bundle.meta)?;
    let document_json = serialize_pretty(&bundle.document)?;

    // File I/O và nén ZIP chạy trong spawn_blocking để giữ nhịp phản hồi của Tauri.
    tauri::async_runtime::spawn_blocking(move ||{
        write_fsd_zip_atomic(
            &dest_path,&manifest_json,&document_json,&reference_assets,
            |entry| {
                bundle
                    .read_asset_bytes(entry)
                    .map_err(|err| ArchiveError::Io(err.to_string()))
            },
        )
    }).await
    .map_err(|err| ExportFsdError::Io { message: err.to_string() })??;
        
    Ok(())
}

fn serialize_pretty<T: Serialize> (value: &T) -> Result<String, ExportFsdError>
{
    serde_json::to_string_pretty(value).map_err(|err| ExportFsdError::Io { 
        message: err.to_string(), 
    })
}