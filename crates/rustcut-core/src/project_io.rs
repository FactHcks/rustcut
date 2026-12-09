use std::fs;
use std::path::Path;
use thiserror::Error;

use crate::timeline::Project;

const MSGPACK_MAGIC: &[u8; 8] = b"RCUTMPK1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFormat {
    Json,
    MessagePack,
}

#[derive(Debug, Error)]
pub enum ProjectIoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("MessagePack encode error: {0}")]
    MsgPackEncode(#[from] rmp_serde::encode::Error),
    #[error("MessagePack decode error: {0}")]
    MsgPackDecode(#[from] rmp_serde::decode::Error),
}

pub fn save_project(
    project: &Project,
    path: impl AsRef<Path>,
    format: ProjectFormat,
) -> Result<(), ProjectIoError> {
    match format {
        ProjectFormat::Json => {
            let bytes = serde_json::to_vec_pretty(project)?;
            fs::write(path, bytes)?;
        }
        ProjectFormat::MessagePack => {
            let mut buf = Vec::with_capacity(1024);
            buf.extend_from_slice(MSGPACK_MAGIC);
            let payload = rmp_serde::to_vec_named(project)?;
            buf.extend_from_slice(&payload);
            fs::write(path, buf)?;
        }
    }
    Ok(())
}

/// Loads a `.rustcut` project automatically detecting MessagePack vs JSON format.
pub fn load_project(path: impl AsRef<Path>) -> Result<Project, ProjectIoError> {
    let bytes = fs::read(path)?;
    load_project_from_bytes(&bytes)
}

pub fn load_project_from_bytes(bytes: &[u8]) -> Result<Project, ProjectIoError> {
    if bytes.starts_with(MSGPACK_MAGIC) {
        let project = rmp_serde::from_slice(&bytes[MSGPACK_MAGIC.len()..])?;
        Ok(project)
    } else {
        let project = serde_json::from_slice(bytes)?;
        Ok(project)
    }
}
