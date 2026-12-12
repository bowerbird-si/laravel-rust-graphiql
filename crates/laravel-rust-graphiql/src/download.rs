//! Integrity-verified asset downloader for serving GraphiQL assets locally.
//!
//! Provenance: ported from `src/DownloadAssetsCommand.php` in `mll-lab/laravel-graphiql` v4.2.0
//! (MIT), hardened with HTTPS enforcement (including redirects), response size caps, constant-time
//! SRI verification, and atomic file replacement.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use laravel::http::client;
use laravel::stream::StreamExt as _;
use laravel::time::ToSpan as _;
use laravel_rust_graphiql_core::{Asset, AssetKind, SriHash};

use crate::assets::public_path;
use crate::{Error, GraphiQLConfig};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Metadata for one asset written by [`download_assets`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DownloadedAsset {
    /// Which of the seven GraphiQL assets was downloaded.
    pub kind: AssetKind,
    /// The remote URL downloaded.
    pub source_url: String,
    /// The destination path written under `public/`.
    pub destination: PathBuf,
    /// Exact number of bytes written.
    pub bytes_written: usize,
    /// Verified Subresource Integrity digest, when verification was enabled and configured.
    pub verified_sri: Option<SriHash>,
}

/// Summary returned by [`download_assets`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DownloadReport {
    /// All seven downloaded assets in [`AssetKind::ALL_DOWNLOAD_ORDER`].
    pub files: Vec<DownloadedAsset>,
}

/// Downloads all seven GraphiQL assets into `<base_path>/public/vendor/graphiql/`.
///
/// Follows PHP's download order, 30-second default timeout, and `[1000, 2000, 4000]` ms default
/// retry backoff while enforcing HTTPS (unless `allow_insecure_download_http` is set), a per-file
/// size cap, constant-time SRI digest verification (when `verify_download_integrity` is enabled),
/// and atomic rename into place.
///
/// PHP equivalent: `DownloadAssetsCommand::handle()`.
///
/// # Errors
///
/// Returns [`Error`] when any asset URL is insecure/relative, downloading fails across all
/// attempts, the response exceeds `max_download_bytes`, SRI verification fails, or disk I/O fails.
pub async fn download_assets(config: &GraphiQLConfig, base_path: &Path) -> Result<DownloadReport, Error> {
    config.validate()?;
    let mut files = Vec::with_capacity(AssetKind::ALL_DOWNLOAD_ORDER.len());

    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let asset = config.assets.get(kind);
        let downloaded = download_single_asset(kind, asset, config, base_path).await?;
        files.push(downloaded);
    }

    Ok(DownloadReport { files })
}

async fn download_single_asset(
    kind: AssetKind,
    asset: &Asset,
    config: &GraphiQLConfig,
    base_path: &Path,
) -> Result<DownloadedAsset, Error> {
    let local_path = kind.local_path();
    let source_url = asset.url.as_str();

    if !asset.url.is_absolute() || (!config.allow_insecure_download_http && !asset.url.is_https()) {
        return Err(Error::InsecureDownloadUrl {
            asset: local_path.to_owned(),
            url: source_url.to_owned(),
        });
    }

    let destination = public_path(base_path, local_path)?;
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|err| Error::Io {
            path: parent.to_path_buf(),
            reason: err.to_string(),
        })?;
    }

    let bytes = fetch_with_retries(local_path, source_url, config).await?;

    let verified_sri = if config.verify_download_integrity {
        if let Some(expected) = &asset.integrity {
            expected.verify(local_path, &bytes)?;
            Some(expected.clone())
        } else {
            None
        }
    } else {
        None
    };

    write_atomically(&destination, &bytes).await?;

    Ok(DownloadedAsset {
        kind,
        source_url: source_url.to_owned(),
        destination,
        bytes_written: bytes.len(),
        verified_sri,
    })
}

async fn fetch_with_retries(
    local_path: &str,
    source_url: &str,
    config: &GraphiQLConfig,
) -> Result<Vec<u8>, Error> {
    let total_attempts = 1 + config.download_retry_backoff_ms.len();
    let timeout_secs = Duration::from(config.download_timeout).as_secs().max(1);
    let allow_http = config.allow_insecure_download_http;
    let max_bytes = config.max_download_bytes;

    for attempt in 0..total_attempts {
        match fetch_once(local_path, source_url, timeout_secs, allow_http, max_bytes).await {
            Ok(bytes) => return Ok(bytes),
            // Size limit and HTTPS downgrade violations are permanent — do not retry them.
            Err(err @ (Error::DownloadTooLarge { .. } | Error::InsecureDownloadUrl { .. })) => {
                return Err(err);
            }
            Err(err) => {
                if let Some(&delay_ms) = config.download_retry_backoff_ms.get(attempt) {
                    if delay_ms > 0 {
                        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    }
                } else {
                    return Err(err);
                }
            }
        }
    }

    Err(Error::DownloadFailed {
        asset: local_path.to_owned(),
        url: source_url.to_owned(),
        reason: "exhausted all download attempts".to_owned(),
    })
}

async fn fetch_once(
    local_path: &str,
    source_url: &str,
    timeout_secs: u64,
    allow_http: bool,
    max_bytes: usize,
) -> Result<Vec<u8>, Error> {
    let mut request = client::get(source_url)
        .timeout(i64::try_from(timeout_secs).unwrap_or(30).seconds())
        .ensure_successful();

    if !allow_http {
        request = request.configure_transport(|builder| {
            builder.redirect(client::reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 10 {
                    attempt.error("too many redirects")
                } else if attempt.url().scheme() != "https" {
                    attempt.error("refusing redirect to non-HTTPS URL")
                } else {
                    attempt.follow()
                }
            }))
        });
    }

    let streamed = request.stream().await.map_err(|err| Error::DownloadFailed {
        asset: local_path.to_owned(),
        url: source_url.to_owned(),
        reason: err.to_string(),
    })?;

    if !allow_http && !streamed.url().starts_with("https://") {
        return Err(Error::InsecureDownloadUrl {
            asset: local_path.to_owned(),
            url: streamed.url().to_owned(),
        });
    }

    let mut buffer = Vec::new();
    let mut chunks = streamed.chunks();
    while let Some(chunk_res) = chunks.next().await {
        let chunk = chunk_res.map_err(|err| Error::DownloadFailed {
            asset: local_path.to_owned(),
            url: source_url.to_owned(),
            reason: err.to_string(),
        })?;
        if buffer.len().saturating_add(chunk.len()) > max_bytes {
            return Err(Error::DownloadTooLarge {
                asset: local_path.to_owned(),
                max_bytes,
            });
        }
        buffer.extend_from_slice(&chunk);
    }

    Ok(buffer)
}

async fn write_atomically(destination: &Path, bytes: &[u8]) -> Result<(), Error> {
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = destination
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset");
    let temp_path = destination.with_file_name(format!(".{file_name}.tmp.{pid}.{seq}"));

    if let Err(err) = tokio::fs::write(&temp_path, bytes).await {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(Error::Io {
            path: temp_path,
            reason: err.to_string(),
        });
    }

    if let Err(err) = tokio::fs::rename(&temp_path, destination).await {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(Error::Io {
            path: destination.to_path_buf(),
            reason: err.to_string(),
        });
    }

    Ok(())
}
