//! Resumable, size-capped HTTP fetch with streaming SHA-256 hashing.
//!
//! Resume contract: a `.part` file next to the final archive name holds the
//! bytes received so far. On the next attempt the downloader asks the server
//! for `Range: bytes=<len>-`; a `206` response is appended, a `200` response
//! (no range support) restarts from zero — both are safe, only the checksum
//! verdict decides whether the bytes are trusted.

use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{DownloaderError, Result};
use crate::progress::{Phase, ProgressEvent, ProgressSink};

/// Progress is emitted at most this often (bytes-based; avoids event spam).
const PROGRESS_GRANULARITY: u64 = 256 * 1024;
/// Read chunk size while streaming the response body.
const CHUNK: usize = 64 * 1024;

/// Outcome of a completed download.
pub struct FetchedArchive {
    /// Path of the fully downloaded file (the `.part` path — the caller
    /// verifies the checksum before renaming it).
    pub path: std::path::PathBuf,
    /// SHA-256 of the bytes on disk (lowercase hex) — the caller compares
    /// this against the manifest value.
    pub sha256: String,
    pub bytes: u64,
    /// True when an existing `.part` file was continued (for tests/UX).
    pub resumed: bool,
}

/// Download `url` into `part_path`, resuming an existing `.part` file when
/// `resume` is set. `max_bytes` is a hard cap (server-disclosed lengths are
/// checked before the transfer starts, streamed bytes during it).
pub async fn download_file(
    client: &reqwest::Client,
    url: &str,
    part_path: &Path,
    max_bytes: u64,
    resume: bool,
    ctx: (&str, &str), // (runtime, version) for progress events
    progress: &ProgressSink,
) -> Result<FetchedArchive> {
    let (runtime, version) = ctx;
    let mut hasher = Sha256::new();
    let mut resumed = false;
    let mut file_len_before = 0u64;

    if resume {
        if let Ok(meta) = tokio::fs::metadata(part_path).await {
            file_len_before = meta.len();
            hasher.update(&read_prefix(part_path, file_len_before).await?);
            resumed = file_len_before > 0;
        }
    } else {
        let _ = tokio::fs::remove_file(part_path).await;
    }

    let mut request = client.get(url).header("Accept", "*/*");
    if file_len_before > 0 {
        request = request.header("Range", format!("bytes={file_len_before}-"));
    }
    let response = request
        .send()
        .await
        .map_err(|source| DownloaderError::Http {
            url: url.to_string(),
            source: Box::new(source),
        })?;

    let status = response.status();
    if !(status.is_success() || status == reqwest::StatusCode::PARTIAL_CONTENT) {
        return Err(DownloaderError::HttpStatus {
            status: status.as_u16(),
            url: url.to_string(),
        });
    }
    let appending = status == reqwest::StatusCode::PARTIAL_CONTENT;
    if !appending && file_len_before > 0 {
        // Server ignored the Range header and restarted from scratch: the
        // `.part` content is about to be replaced, so the hash prefix and
        // offset reset.
        hasher = Sha256::new();
        file_len_before = 0;
        resumed = false;
    }

    if let Some(len) = response.content_length() {
        if file_len_before + len > max_bytes {
            return Err(DownloaderError::SizeLimitExceeded {
                url: url.to_string(),
                limit: max_bytes,
            });
        }
    }

    let total = response.content_length().map(|len| file_len_before + len);
    let mut bytes_done = file_len_before;
    let mut last_emitted = bytes_done;
    let mut file = if appending && file_len_before > 0 {
        open_append(part_path).await?
    } else {
        open_truncate(part_path).await?
    };

    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|source| DownloaderError::Http {
            url: url.to_string(),
            source: Box::new(source),
        })?;
        hasher.update(&chunk);
        bytes_done += chunk.len() as u64;
        if bytes_done > max_bytes {
            return Err(DownloaderError::SizeLimitExceeded {
                url: url.to_string(),
                limit: max_bytes,
            });
        }
        file.write_all(&chunk)
            .await
            .map_err(|source| DownloaderError::Io {
                path: part_path.display().to_string(),
                source,
            })?;
        if bytes_done >= last_emitted + PROGRESS_GRANULARITY {
            last_emitted = bytes_done;
            progress(&ProgressEvent {
                runtime: runtime.to_string(),
                version: version.to_string(),
                phase: Phase::Downloading,
                bytes_done,
                bytes_total: total,
                detail: url.to_string(),
            });
        }
    }
    file.flush().await.map_err(|source| DownloaderError::Io {
        path: part_path.display().to_string(),
        source,
    })?;
    file.sync_all()
        .await
        .map_err(|source| DownloaderError::Io {
            path: part_path.display().to_string(),
            source,
        })?;
    drop(file);

    // Always emit at least one Downloading event, even for tiny payloads
    // (the size-based throttle above would otherwise report nothing).
    progress(&ProgressEvent {
        runtime: runtime.to_string(),
        version: version.to_string(),
        phase: Phase::Downloading,
        bytes_done,
        bytes_total: total,
        detail: url.to_string(),
    });

    Ok(FetchedArchive {
        path: part_path.to_path_buf(),
        sha256: hex::encode(hasher.finalize()),
        bytes: bytes_done,
        resumed,
    })
}

/// SHA-256 of a file already on disk (streamed; used for the final verdict).
pub async fn sha256_of(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|source| DownloaderError::Io {
            path: path.display().to_string(),
            source,
        })?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    use tokio::io::AsyncReadExt;
    loop {
        let n = file
            .read(&mut buf)
            .await
            .map_err(|source| DownloaderError::Io {
                path: path.display().to_string(),
                source,
            })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

async fn read_prefix(path: &Path, len: u64) -> Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|source| DownloaderError::Io {
            path: path.display().to_string(),
            source,
        })?;
    use tokio::io::AsyncReadExt;
    let mut buf = vec![0u8; len as usize];
    file.read_exact(&mut buf)
        .await
        .map_err(|source| DownloaderError::Io {
            path: path.display().to_string(),
            source,
        })?;
    Ok(buf)
}

async fn open_append(path: &Path) -> Result<tokio::fs::File> {
    tokio::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .await
        .map_err(|source| DownloaderError::Io {
            path: path.display().to_string(),
            source,
        })
}

async fn open_truncate(path: &Path) -> Result<tokio::fs::File> {
    tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .await
        .map_err(|source| DownloaderError::Io {
            path: path.display().to_string(),
            source,
        })
}
