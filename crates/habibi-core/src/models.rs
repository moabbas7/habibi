//! Model catalogue and manager.
//!
//! Models are never bundled with the app. The first time one is needed it is
//! downloaded into the app's own data folder:
//!
//! - a free-disk check runs before any request,
//! - each file is written to `<name>.part` and resumed with an HTTP `Range`
//!   request if the download was interrupted,
//! - each file's SHA-256 is checked before it is renamed into place.
//!
//! A model counts as installed only when every one of its files is present
//! with the expected size.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// One file of a model.
#[derive(Debug, Clone, Serialize)]
pub struct ModelFile {
    /// File name inside the model's folder.
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex SHA-256.
    pub sha256: String,
}

/// Who converted a model into the format the app runs, when that is not the
/// original authors, and under what licence they publish the conversion.
#[derive(Debug, Clone, Serialize)]
pub struct Conversion {
    pub by: String,
    pub licence: String,
    /// The repository the files are downloaded from, pinned to `commit`.
    pub url: String,
    pub commit: String,
}

/// A downloadable model.
#[derive(Debug, Clone, Serialize)]
pub struct ModelSpec {
    pub id: String,
    pub display_name: String,
    /// The model family, used as the heading in Credits (several specs can share one).
    pub family: String,
    /// The original model's licence.
    pub licence: String,
    /// Attribution shown in the app's credits.
    pub credit: String,
    /// Where the original model is published.
    pub source_url: String,
    pub conversion: Option<Conversion>,
    pub files: Vec<ModelFile>,
}

impl ModelSpec {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// The models this version of the app knows about (in `catalogue.rs`).
pub use crate::catalogue;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error(
        "Not enough free disk space to download {model}: it needs {} and only {} is free.",
        gb(*.needed), gb(*.available)
    )]
    NotEnoughDisk {
        model: String,
        needed: u64,
        available: u64,
    },
    #[error(
        "The downloaded file {file} is damaged (checksum mismatch). It has been deleted; try the download again."
    )]
    Checksum {
        file: String,
        expected: String,
        actual: String,
    },
    #[error("The server returned HTTP {status} for {file}.")]
    HttpStatus { file: String, status: u16 },
    #[error(
        "The download of {file} stopped early ({got} of {expected} bytes). It will resume next time."
    )]
    Incomplete {
        file: String,
        got: u64,
        expected: u64,
    },
    #[error("Download from {host} is not allowed.")]
    HostNotAllowed { host: String },
    #[error("Download cancelled.")]
    Cancelled,
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
}

/// Format a byte count the way the UI shows it.
pub fn gb(bytes: u64) -> String {
    let g = bytes as f64 / 1_000_000_000.0;
    if g >= 0.1 {
        format!("{g:.1} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / 1_000_000.0)
    }
}

/// Free space on the volume holding a path. A trait so tests can fake a full disk.
pub trait DiskSpace: Send + Sync {
    fn available(&self, path: &Path) -> std::io::Result<u64>;
}

/// The real disk.
pub struct RealDisk;

impl DiskSpace for RealDisk {
    fn available(&self, path: &Path) -> std::io::Result<u64> {
        // The models folder may not exist yet: ask about its closest existing ancestor.
        let mut p = path;
        loop {
            if p.exists() {
                return fs4::available_space(p);
            }
            match p.parent() {
                Some(parent) => p = parent,
                None => return fs4::available_space("/"),
            }
        }
    }
}

/// Download progress for one model, across all its files.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Progress {
    pub bytes_done: u64,
    pub bytes_total: u64,
}

/// Set to `true` to stop a download. Partial files are kept for resuming.
#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst)
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Extra free space kept on top of the download itself, so the disk is never filled.
pub const DISK_MARGIN: u64 = 1_000_000_000;

pub struct ModelManager {
    root: PathBuf,
    client: reqwest::Client,
    disk: Arc<dyn DiskSpace>,
    allowed_hosts: Vec<String>,
    attempts: u32,
    retry_wait: Duration,
}

impl ModelManager {
    /// `root` is the folder that holds one sub-folder per model.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .user_agent(concat!("Habibi/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("HTTP client");
        Self {
            root: root.into(),
            client,
            disk: Arc::new(RealDisk),
            allowed_hosts: vec!["huggingface.co".into(), "github.com".into()],
            attempts: 3,
            retry_wait: Duration::from_secs(2),
        }
    }

    pub fn with_disk(mut self, disk: Arc<dyn DiskSpace>) -> Self {
        self.disk = disk;
        self
    }

    /// Hosts a download URL may point at (redirects from them are followed).
    pub fn with_allowed_hosts(mut self, hosts: &[&str]) -> Self {
        self.allowed_hosts = hosts.iter().map(|h| h.to_string()).collect();
        self
    }

    /// How many times a file is tried (resuming each time) before giving up.
    pub fn with_attempts(mut self, attempts: u32, retry_wait: Duration) -> Self {
        self.attempts = attempts.max(1);
        self.retry_wait = retry_wait;
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn model_dir(&self, spec: &ModelSpec) -> PathBuf {
        self.root.join(&spec.id)
    }

    /// True when every file is in place with the right size. (Checksums are
    /// verified when a file is downloaded, not on every start.)
    pub fn is_installed(&self, spec: &ModelSpec) -> bool {
        let dir = self.model_dir(spec);
        spec.files.iter().all(|f| {
            std::fs::metadata(dir.join(&f.name))
                .map(|m| m.len() == f.size)
                .unwrap_or(false)
        })
    }

    /// Delete a model's folder, including partial downloads. Freeing a loaded
    /// model is the caller's job (see `ModelSlot`).
    pub fn remove(&self, spec: &ModelSpec) -> std::io::Result<()> {
        let dir = self.model_dir(spec);
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Bytes still to download, counting partial files already on disk.
    pub fn remaining_bytes(&self, spec: &ModelSpec) -> u64 {
        let dir = self.model_dir(spec);
        spec.files
            .iter()
            .map(|f| {
                if file_len(&dir.join(&f.name)) == Some(f.size) {
                    0
                } else {
                    let part = file_len(&part_path(&dir, &f.name)).unwrap_or(0);
                    f.size.saturating_sub(part.min(f.size))
                }
            })
            .sum()
    }

    /// Check there is room for the rest of the download plus a margin.
    pub fn check_disk(&self, spec: &ModelSpec) -> Result<(), ModelError> {
        self.check_disk_all(std::slice::from_ref(spec))
    }

    /// The same check for several models downloaded together.
    pub fn check_disk_all(&self, specs: &[ModelSpec]) -> Result<(), ModelError> {
        let remaining: u64 = specs.iter().map(|s| self.remaining_bytes(s)).sum();
        if remaining == 0 {
            return Ok(());
        }
        let needed = remaining + DISK_MARGIN;
        let available = self.disk.available(&self.root)?;
        if available < needed {
            return Err(ModelError::NotEnoughDisk {
                model: specs
                    .iter()
                    .map(|s| s.display_name.as_str())
                    .collect::<Vec<_>>()
                    .join(" and "),
                needed,
                available,
            });
        }
        Ok(())
    }

    /// Download whatever is missing and return the model's folder.
    pub async fn ensure(
        &self,
        spec: &ModelSpec,
        cancel: &CancelFlag,
        mut on_progress: impl FnMut(Progress),
    ) -> Result<PathBuf, ModelError> {
        let dir = self.model_dir(spec);
        if self.is_installed(spec) {
            return Ok(dir);
        }
        self.check_disk(spec)?;
        tokio::fs::create_dir_all(&dir).await?;

        let total = spec.total_size();
        // Bytes of files already complete, so progress covers the whole model.
        let mut done_before: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        for f in &spec.files {
            let dest = dir.join(&f.name);
            if file_len(&dest) == Some(f.size) {
                done_before += f.size;
                continue;
            }
            let mut attempt = 1;
            loop {
                let r = self
                    .download_file(f, &dir, cancel, |file_done| {
                        if last_emit.elapsed() >= Duration::from_millis(100) {
                            last_emit = Instant::now();
                            on_progress(Progress {
                                bytes_done: done_before + file_done,
                                bytes_total: total,
                            });
                        }
                    })
                    .await;
                match r {
                    Ok(()) => break,
                    // Retry only what resuming can fix.
                    Err(e @ (ModelError::Network(_) | ModelError::Incomplete { .. }))
                        if attempt < self.attempts && !cancel.is_cancelled() =>
                    {
                        log::warn!("download attempt {attempt} of {} failed: {e}", f.name);
                        attempt += 1;
                        tokio::time::sleep(self.retry_wait).await;
                    }
                    Err(e) => return Err(e),
                }
            }
            done_before += f.size;
        }
        on_progress(Progress {
            bytes_done: total,
            bytes_total: total,
        });
        Ok(dir)
    }

    /// Download several models as one job (a language pack). Duplicates are
    /// fetched once; the free-disk check covers everything still missing and
    /// runs before any request; progress covers the whole set.
    pub async fn ensure_all(
        &self,
        specs: &[ModelSpec],
        cancel: &CancelFlag,
        mut on_progress: impl FnMut(Progress),
    ) -> Result<(), ModelError> {
        let mut unique: Vec<&ModelSpec> = Vec::new();
        for s in specs {
            if !unique.iter().any(|u| u.id == s.id) {
                unique.push(s);
            }
        }
        let owned: Vec<ModelSpec> = unique.iter().map(|s| (*s).clone()).collect();
        self.check_disk_all(&owned)?;
        let total: u64 = unique.iter().map(|s| s.total_size()).sum();
        let mut done_before = 0;
        for spec in unique {
            let base = done_before;
            self.ensure(spec, cancel, |p| {
                on_progress(Progress {
                    bytes_done: base + p.bytes_done,
                    bytes_total: total,
                })
            })
            .await?;
            done_before += spec.total_size();
        }
        Ok(())
    }

    fn check_host(&self, url: &str) -> Result<(), ModelError> {
        let parsed = reqwest::Url::parse(url).map_err(|_| ModelError::HostNotAllowed {
            host: url.to_string(),
        })?;
        let host = parsed.host_str().unwrap_or_default().to_string();
        if self.allowed_hosts.contains(&host) {
            Ok(())
        } else {
            Err(ModelError::HostNotAllowed { host })
        }
    }

    async fn download_file(
        &self,
        f: &ModelFile,
        dir: &Path,
        cancel: &CancelFlag,
        mut on_bytes: impl FnMut(u64),
    ) -> Result<(), ModelError> {
        self.check_host(&f.url)?;
        let part = part_path(dir, &f.name);
        let mut offset = file_len(&part).unwrap_or(0);
        if offset > f.size {
            // Bigger than the real file: it can't be a prefix of it.
            tokio::fs::remove_file(&part).await?;
            offset = 0;
        }

        if offset < f.size {
            let mut req = self.client.get(&f.url);
            if offset > 0 {
                req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
            }
            let resp = req.send().await?;
            let status = resp.status().as_u16();
            let mut out = match status {
                206 if offset > 0 => {
                    tokio::fs::OpenOptions::new()
                        .append(true)
                        .open(&part)
                        .await?
                }
                // The server ignored the range (or there was none): start again.
                200 | 206 => {
                    offset = 0;
                    tokio::fs::File::create(&part).await?
                }
                // Nothing left to send: the part file is already complete.
                416 => {
                    drop(resp);
                    return self.finish_file(f, &part, dir).await;
                }
                _ => {
                    return Err(ModelError::HttpStatus {
                        file: f.name.clone(),
                        status,
                    });
                }
            };

            let mut got = offset;
            on_bytes(got);
            let mut body = resp.bytes_stream();
            while let Some(chunk) = body.next().await {
                if cancel.is_cancelled() {
                    out.flush().await?;
                    return Err(ModelError::Cancelled);
                }
                let chunk = match chunk {
                    Ok(c) => c,
                    Err(e) => {
                        out.flush().await?;
                        return Err(e.into());
                    }
                };
                out.write_all(&chunk).await?;
                got += chunk.len() as u64;
                on_bytes(got.min(f.size));
            }
            out.flush().await?;
            drop(out);
            if got < f.size {
                return Err(ModelError::Incomplete {
                    file: f.name.clone(),
                    got,
                    expected: f.size,
                });
            }
        }
        self.finish_file(f, &part, dir).await
    }

    /// Verify the size and checksum of a finished part file and move it into place.
    async fn finish_file(&self, f: &ModelFile, part: &Path, dir: &Path) -> Result<(), ModelError> {
        let len = file_len(part).unwrap_or(0);
        if len != f.size {
            // Too long means the data is wrong, not merely short.
            if len > f.size {
                let _ = tokio::fs::remove_file(part).await;
            }
            return Err(ModelError::Incomplete {
                file: f.name.clone(),
                got: len,
                expected: f.size,
            });
        }
        let p = part.to_path_buf();
        let actual = tokio::task::spawn_blocking(move || sha256_file(&p))
            .await
            .map_err(|e| std::io::Error::other(e.to_string()))??;
        if !actual.eq_ignore_ascii_case(&f.sha256) {
            let _ = tokio::fs::remove_file(part).await;
            return Err(ModelError::Checksum {
                file: f.name.clone(),
                expected: f.sha256.clone(),
                actual,
            });
        }
        tokio::fs::rename(part, dir.join(&f.name)).await?;
        Ok(())
    }
}

fn part_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.part"))
}

fn file_len(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().map(|m| m.len())
}

/// SHA-256 of a file, as lower-case hex. Reads in 1 MB blocks so memory stays flat.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes() {
        assert_eq!(gb(660_000_000), "0.7 GB");
        assert_eq!(gb(2_500_000_000), "2.5 GB");
        assert_eq!(gb(5_000_000), "5 MB");
    }

    #[test]
    fn catalogue_is_well_formed() {
        let all = catalogue::all();
        assert_eq!(all.len(), 5 + 22 + 2);
        let mut ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "duplicate model ids");
        for spec in &all {
            assert!(!spec.files.is_empty());
            assert!(!spec.credit.is_empty() && !spec.licence.is_empty());
            for f in &spec.files {
                assert_eq!(f.sha256.len(), 64, "{}", f.name);
                assert!(f.url.starts_with("https://"));
                assert!(f.size > 0);
                let host = reqwest::Url::parse(&f.url).unwrap();
                assert!(
                    ["huggingface.co", "github.com"].contains(&host.host_str().unwrap()),
                    "{}",
                    f.url
                );
            }
            // Community conversions are pinned to a commit, and the URLs use it.
            if let Some(c) = &spec.conversion {
                assert_eq!(c.commit.len(), 40);
                assert!(!c.licence.is_empty());
                if spec.id != catalogue::SILERO_VAD_ID {
                    assert!(
                        spec.files.iter().all(|f| f.url.contains(&c.commit)),
                        "{}",
                        spec.id
                    );
                }
            }
        }
    }
}
