use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::signing::SignaturePolicy;
use crate::storage::write_atomic;
use crate::studio::sha256_hex;
use crate::supply_chain::{
    VerifiedThemePackage, verify_and_unpack_signed_theme_archive, verify_sha256_digest,
};

pub const DEFAULT_CHUNK_SIZE_BYTES: u64 = 2 * 1024 * 1024;
pub const MIN_CHUNK_SIZE_BYTES: u64 = 4 * 1024;
pub const DEFAULT_DOWNLOAD_CONCURRENCY: usize = 4;
pub const MAX_DOWNLOAD_CONCURRENCY: usize = 8;
pub const DEFAULT_DOWNLOAD_RETRIES: u32 = 3;

const STREAM_BUF_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkSpec {
    pub index: usize,
    pub start: u64,
    pub end_inclusive: u64,
}

impl ChunkSpec {
    #[must_use]
    pub fn len(&self) -> u64 {
        self.end_inclusive
            .saturating_sub(self.start)
            .saturating_add(1)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.end_inclusive < self.start
    }

    #[must_use]
    pub fn range_header(&self) -> String {
        format!("bytes={}-{}", self.start, self.end_inclusive)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkPlan {
    pub total_bytes: u64,
    pub chunk_size: u64,
    pub chunks: Vec<ChunkSpec>,
}

impl ChunkPlan {
    pub fn build(total_bytes: u64, chunk_size: u64, max_bytes: u64) -> Result<Self, CoreError> {
        if total_bytes == 0 {
            return Err(CoreError::DownloadFailed(
                "remote content length is zero".to_owned(),
            ));
        }
        if total_bytes > max_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "remote archive size {total_bytes} exceeds quota of {max_bytes} bytes"
            )));
        }
        if chunk_size < MIN_CHUNK_SIZE_BYTES {
            return Err(CoreError::DownloadFailed(format!(
                "chunk size {chunk_size} is below minimum {MIN_CHUNK_SIZE_BYTES} bytes"
            )));
        }

        let mut chunks = Vec::new();
        let mut offset = 0u64;
        let mut index = 0usize;
        while offset < total_bytes {
            let remaining = total_bytes.saturating_sub(offset);
            let span = remaining.min(chunk_size);
            let end_inclusive = offset.saturating_add(span).saturating_sub(1);
            chunks.push(ChunkSpec {
                index,
                start: offset,
                end_inclusive,
            });
            offset = offset.saturating_add(span);
            index = index.saturating_add(1);
        }

        Ok(Self {
            total_bytes,
            chunk_size,
            chunks,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkProgressRecord {
    pub index: usize,
    pub start: u64,
    pub end_inclusive: u64,
    pub blake3_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadResumeState {
    pub url: String,
    pub total_bytes: u64,
    pub chunk_size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_blake3: Option<String>,
    pub completed: BTreeMap<usize, ChunkProgressRecord>,
}

impl DownloadResumeState {
    #[must_use]
    pub fn fresh(url: &str, plan: &ChunkPlan, expected_blake3: Option<&str>) -> Self {
        Self {
            url: url.to_owned(),
            total_bytes: plan.total_bytes,
            chunk_size: plan.chunk_size,
            expected_blake3: expected_blake3.map(str::to_ascii_lowercase),
            completed: BTreeMap::new(),
        }
    }

    pub fn load_or_init(
        meta_path: &Path,
        part_path: &Path,
        url: &str,
        plan: &ChunkPlan,
        expected_blake3: Option<&str>,
    ) -> Result<Self, CoreError> {
        let fresh = Self::fresh(url, plan, expected_blake3);
        let Ok(raw) = fs::read_to_string(meta_path) else {
            return Ok(fresh);
        };
        let Ok(mut persisted) = serde_json::from_str::<Self>(&raw) else {
            return Ok(fresh);
        };
        let Ok(part_meta) = fs::metadata(part_path) else {
            return Ok(fresh);
        };
        if persisted.url != url
            || persisted.total_bytes != plan.total_bytes
            || persisted.chunk_size != plan.chunk_size
            || part_meta.len() != plan.total_bytes
        {
            return Ok(fresh);
        }
        if let Some(expected) = expected_blake3
            && persisted.expected_blake3.as_deref() != Some(expected.to_ascii_lowercase().as_str())
        {
            return Ok(fresh);
        }

        let verified = verify_existing_chunks(part_path, &persisted.completed)?;
        persisted.completed = verified;
        Ok(persisted)
    }

    #[must_use]
    pub fn pending_chunks(&self, plan: &ChunkPlan) -> Vec<ChunkSpec> {
        plan.chunks
            .iter()
            .filter(|chunk| !self.completed.contains_key(&chunk.index))
            .cloned()
            .collect()
    }

    pub fn record_chunk(&mut self, spec: &ChunkSpec, bytes: &[u8]) {
        let digest = blake3::hash(bytes).to_hex().to_string();
        self.completed.insert(
            spec.index,
            ChunkProgressRecord {
                index: spec.index,
                start: spec.start,
                end_inclusive: spec.end_inclusive,
                blake3_hex: digest,
            },
        );
    }

    pub fn save_atomic(&self, meta_path: &Path) -> Result<(), CoreError> {
        let rendered = serde_json::to_vec_pretty(self)
            .map_err(|err| CoreError::DownloadFailed(format!("serialize resume state: {err}")))?;
        write_atomic(meta_path, &rendered)
    }
}

#[must_use]
pub fn part_file_path(dest_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.part", dest_path.display()))
}

#[must_use]
pub fn meta_file_path(dest_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.part.meta.json", dest_path.display()))
}

#[must_use]
pub fn retry_backoff_ms(attempt: u32) -> u64 {
    let shift = attempt.min(5);
    let factor = 1u64.checked_shl(shift).unwrap_or(32);
    150u64.saturating_mul(factor).min(3_000)
}

pub fn preallocate_part_file(part_path: &Path, total_bytes: u64) -> Result<(), CoreError> {
    if let Some(parent) = part_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| CoreError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(part_path)
        .map_err(|source| CoreError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
    file.set_len(total_bytes).map_err(|source| CoreError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    Ok(())
}

pub fn write_chunk_at(part_path: &Path, offset: u64, data: &[u8]) -> Result<(), CoreError> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(part_path)
        .map_err(|source| CoreError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|source| CoreError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
    file.write_all(data).map_err(|source| CoreError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    file.flush().map_err(|source| CoreError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[must_use]
pub fn blake3_bytes_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

pub fn blake3_file_hex(path: &Path) -> Result<String, CoreError> {
    let mut file = File::open(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; STREAM_BUF_BYTES];
    loop {
        let read_len = file.read(&mut buf).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        if read_len == 0 {
            break;
        }
        hasher.update(&buf[..read_len]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

pub fn verify_blake3_digest(actual_hex: &str, expected_hex: &str) -> Result<(), CoreError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    let actual = actual_hex.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(CoreError::Blake3Mismatch { expected, actual });
    }
    Ok(())
}

pub struct DownloadedArchiveVerification<'a> {
    pub part_path: &'a Path,
    pub meta_path: &'a Path,
    pub final_path: &'a Path,
    pub expected_blake3: Option<&'a str>,
    pub expected_sha256: Option<&'a str>,
    pub signature_policy: SignaturePolicy<'a>,
}

pub struct VerifiedDownloadedArchive {
    pub blake3_hex: String,
    pub sha256_hex: String,
    pub bytes_len: u64,
    pub package: VerifiedThemePackage,
}

pub fn finalize_and_verify_downloaded_archive(
    options: &DownloadedArchiveVerification<'_>,
) -> Result<VerifiedDownloadedArchive, CoreError> {
    let actual_blake3 = blake3_file_hex(options.part_path)?;
    if let Some(expected_b3) = options.expected_blake3 {
        verify_blake3_digest(&actual_blake3, expected_b3)?;
    }

    let archive_bytes = fs::read(options.part_path).map_err(|source| CoreError::Io {
        path: options.part_path.to_path_buf(),
        source,
    })?;
    let actual_sha256 = sha256_hex(&archive_bytes);
    if let Some(expected_sha) = options.expected_sha256 {
        verify_sha256_digest(&archive_bytes, expected_sha)?;
    }

    let package = verify_and_unpack_signed_theme_archive(
        &archive_bytes,
        &actual_sha256,
        options.signature_policy,
    )?;

    if let Some(parent) = options.final_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| CoreError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    fs::rename(options.part_path, options.final_path).map_err(|source| CoreError::Io {
        path: options.final_path.to_path_buf(),
        source,
    })?;
    let _ = fs::remove_file(options.meta_path);

    Ok(VerifiedDownloadedArchive {
        blake3_hex: actual_blake3,
        sha256_hex: actual_sha256,
        bytes_len: archive_bytes.len() as u64,
        package,
    })
}

fn verify_existing_chunks(
    part_path: &Path,
    records: &BTreeMap<usize, ChunkProgressRecord>,
) -> Result<BTreeMap<usize, ChunkProgressRecord>, CoreError> {
    let mut file = File::open(part_path).map_err(|source| CoreError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    let mut verified = BTreeMap::new();
    for (idx, record) in records {
        let len = record
            .end_inclusive
            .saturating_sub(record.start)
            .saturating_add(1) as usize;
        let mut buf = vec![0u8; len];
        if file.seek(SeekFrom::Start(record.start)).is_err() {
            continue;
        }
        if file.read_exact(&mut buf).is_err() {
            continue;
        }
        let actual = blake3::hash(&buf).to_hex().to_string();
        if actual == record.blake3_hex {
            verified.insert(*idx, record.clone());
        }
    }
    Ok(verified)
}
