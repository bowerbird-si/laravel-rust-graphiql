//! Integrity-verified asset downloader for serving GraphiQL assets locally.
//!
//! Provenance: ported from `src/DownloadAssetsCommand.php` in `mll-lab/laravel-graphiql` v4.2.0
//! (MIT), hardened with HTTPS enforcement, fail-closed redirect handling, mandatory SRI preflight,
//! whole-attempt deadlines, response size caps, constant-time SRI verification, and
//! capability-anchored atomic file writes.

use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cap_std::fs::{Dir, OpenOptions};
use laravel::http::client;
use laravel::stream::StreamExt as _;
use laravel::time::ToSpan as _;
use laravel_rust_graphiql_core::{Asset, AssetKind, SriHash, validate_local_asset_path};
use url::Url;

use crate::assets::public_path;
use crate::error::sanitize_url_for_diagnostics;
use crate::{Error, GraphiQLConfig};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const MAX_REDIRECT_HOPS: usize = 5;
const MAX_TEMP_ATTEMPTS: usize = 16;

/// Metadata for one asset written by [`download_assets`].
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DownloadedAsset {
    /// Which of the seven GraphiQL assets was downloaded.
    pub kind: AssetKind,
    /// The remote URL downloaded (redacted of userinfo/query/fragment in `Debug`).
    pub source_url: String,
    /// The destination path written under `public/`.
    pub destination: PathBuf,
    /// Exact number of bytes written.
    pub bytes_written: usize,
    /// Verified Subresource Integrity digest, when verification was enabled and configured.
    pub verified_sri: Option<SriHash>,
}

impl fmt::Debug for DownloadedAsset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DownloadedAsset")
            .field("kind", &self.kind)
            .field("source_url", &sanitize_url_for_diagnostics(&self.source_url))
            .field("destination", &self.destination)
            .field("bytes_written", &self.bytes_written)
            .field("verified_sri", &self.verified_sri)
            .finish()
    }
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
/// Follows PHP's download order, 30-second default per-attempt deadline, and `[1000, 2000, 4000]`
/// ms default retry backoff while enforcing:
/// - preflight checks of all seven URLs and SRI digests (when `verify_download_integrity` is
///   `true`, every asset must carry an SRI digest before any network request is made);
/// - HTTPS enforcement (unless `allow_insecure_download_http` is set);
/// - redirect refusal by default, or allowlisted redirect hosts only;
/// - a whole-attempt deadline covering connect, headers, and full body transfer;
/// - a per-file response byte limit (`max_download_bytes`);
/// - constant-time SRI digest verification before writing;
/// - capability-anchored directory writes (`cap-std`) refusing symlink traversal and creating
///   temporary files exclusively before atomic rename.
///
/// PHP equivalent: `DownloadAssetsCommand::handle()`.
///
/// # Errors
///
/// Returns [`Error`] when configuration or preflight checks fail, downloading fails across all
/// attempts, a redirect is refused, the response exceeds `max_download_bytes`, SRI verification
/// fails, or a filesystem / symlink safety check fails.
pub async fn download_assets(config: &GraphiQLConfig, base_path: &Path) -> Result<DownloadReport, Error> {
    config.validate()?;
    preflight_assets(config)?;

    let mut files = Vec::with_capacity(AssetKind::ALL_DOWNLOAD_ORDER.len());
    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let asset = config.assets.get(kind);
        let downloaded = download_single_asset(kind, asset, config, base_path).await?;
        files.push(downloaded);
    }

    Ok(DownloadReport { files })
}

/// Preflights all seven configured assets before making any HTTP request or modifying disk.
fn preflight_assets(config: &GraphiQLConfig) -> Result<(), Error> {
    for kind in AssetKind::ALL_DOWNLOAD_ORDER {
        let local_path = kind.local_path();
        validate_local_asset_path(local_path)?;
        let asset = config.assets.get(kind);
        if !asset.url.is_absolute() || (!config.allow_insecure_download_http && !asset.url.is_https()) {
            return Err(Error::InsecureDownloadUrl {
                asset: local_path.to_owned(),
                url: sanitize_url_for_diagnostics(asset.url.as_str()),
            });
        }
        if config.verify_download_integrity && asset.integrity.is_none() {
            return Err(Error::MissingIntegrityHash {
                asset: local_path.to_owned(),
            });
        }
    }
    Ok(())
}

async fn download_single_asset(
    kind: AssetKind,
    asset: &Asset,
    config: &GraphiQLConfig,
    base_path: &Path,
) -> Result<DownloadedAsset, Error> {
    let local_path = kind.local_path();
    let source_url = asset.url.as_str();
    let destination = public_path(base_path, local_path)?;

    let bytes = fetch_with_retries(local_path, source_url, config).await?;

    let verified_sri = if config.verify_download_integrity {
        let Some(expected) = &asset.integrity else {
            return Err(Error::MissingIntegrityHash {
                asset: local_path.to_owned(),
            });
        };
        expected.verify(local_path, &bytes)?;
        Some(expected.clone())
    } else {
        None
    };

    let base_owned = base_path.to_path_buf();
    let rel_owned = local_path.to_owned();
    let bytes_len = bytes.len();
    tokio::task::spawn_blocking(move || write_anchored_atomically(&base_owned, &rel_owned, &bytes))
        .await
        .map_err(|err| Error::Io {
            path: destination.clone(),
            reason: format!("asset write task failed: {err}"),
        })??;

    Ok(DownloadedAsset {
        kind,
        source_url: sanitize_url_for_diagnostics(source_url),
        destination,
        bytes_written: bytes_len,
        verified_sri,
    })
}

async fn fetch_with_retries(
    local_path: &str,
    source_url: &str,
    config: &GraphiQLConfig,
) -> Result<Vec<u8>, Error> {
    let total_attempts = 1 + config.download_retry_backoff_ms.len();
    let attempt_deadline = Duration::from(config.download_timeout);
    let allow_http = config.allow_insecure_download_http;
    let max_bytes = config.max_download_bytes;
    let allowed_redirect_hosts: Vec<String> = config
        .allowed_download_redirect_hosts
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let safe_url = sanitize_url_for_diagnostics(source_url);

    for attempt in 0..total_attempts {
        let attempt_result = match tokio::time::timeout(
            attempt_deadline,
            fetch_once(
                local_path,
                source_url,
                attempt_deadline,
                allow_http,
                max_bytes,
                &allowed_redirect_hosts,
            ),
        )
        .await
        {
            Ok(inner) => inner,
            Err(_) => Err(Error::DownloadFailed {
                asset: local_path.to_owned(),
                url: safe_url.clone(),
                reason: format!(
                    "download attempt timed out after {}ms",
                    attempt_deadline.as_millis()
                ),
            }),
        };

        match attempt_result {
            Ok(bytes) => return Ok(bytes),
            // Size limit and HTTPS/redirect policy violations are permanent — do not retry them.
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
        url: safe_url,
        reason: "exhausted all download attempts".to_owned(),
    })
}

async fn fetch_once(
    local_path: &str,
    source_url: &str,
    attempt_deadline: Duration,
    allow_http: bool,
    max_bytes: usize,
    allowed_redirect_hosts: &[String],
) -> Result<Vec<u8>, Error> {
    let safe_url = sanitize_url_for_diagnostics(source_url);
    let timeout_secs = attempt_deadline.as_secs().max(1);
    let allowed_hosts_owned = allowed_redirect_hosts.to_vec();

    let request = client::get(source_url)
        .timeout(i64::try_from(timeout_secs).unwrap_or(30).seconds())
        .ensure_successful()
        .configure_transport(move |builder| {
            let allowed = allowed_hosts_owned.clone();
            builder.redirect(client::reqwest::redirect::Policy::custom(move |attempt| {
                if allowed.is_empty() {
                    return attempt.error("HTTP redirects are disabled during GraphiQL asset downloads");
                }
                if attempt.previous().len() >= MAX_REDIRECT_HOPS {
                    return attempt.error("too many redirects");
                }
                if !allow_http && attempt.url().scheme() != "https" {
                    return attempt.error("refusing redirect to non-HTTPS URL");
                }
                let Some(host) = attempt.url().host_str() else {
                    return attempt.error("refusing redirect without host");
                };
                if !allowed.iter().any(|h| h.eq_ignore_ascii_case(host)) {
                    return attempt
                        .error("refusing redirect to host outside allowed_download_redirect_hosts");
                }
                attempt.follow()
            }))
        });

    let streamed = request.stream().await.map_err(|err| Error::DownloadFailed {
        asset: local_path.to_owned(),
        url: safe_url.clone(),
        reason: err.to_string(),
    })?;

    if streamed.redirect() {
        return Err(Error::DownloadFailed {
            asset: local_path.to_owned(),
            url: safe_url,
            reason: format!(
                "refusing HTTP {} redirect during asset download",
                streamed.status().as_u16()
            ),
        });
    }

    let final_url = Url::parse(streamed.url()).map_err(|err| Error::DownloadFailed {
        asset: local_path.to_owned(),
        url: safe_url.clone(),
        reason: format!("invalid final response URL: {err}"),
    })?;
    if !allow_http && final_url.scheme() != "https" {
        return Err(Error::InsecureDownloadUrl {
            asset: local_path.to_owned(),
            url: sanitize_url_for_diagnostics(streamed.url()),
        });
    }

    let mut buffer = Vec::new();
    let mut chunks = streamed.chunks();
    while let Some(chunk_res) = chunks.next().await {
        let chunk = chunk_res.map_err(|err| Error::DownloadFailed {
            asset: local_path.to_owned(),
            url: safe_url.clone(),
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

/// Writes `bytes` to `<base_path>/public/<relative_path>` through capability-anchored directory
/// handles (`cap-std`), refusing symlink traversal at every component, creating the temporary file
/// exclusively (`create_new(true)`), and renaming atomically inside the leaf directory.
fn write_anchored_atomically(base_path: &Path, relative_path: &str, bytes: &[u8]) -> Result<(), Error> {
    let clean = validate_local_asset_path(relative_path)?;
    let public_root = base_path.join("public");

    // Ensure `<base_path>/public` exists and is not itself a symlink.
    match std::fs::symlink_metadata(&public_root) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(Error::Io {
                    path: public_root,
                    reason: "refusing to write into symlink or non-directory public root".to_owned(),
                });
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&public_root).map_err(|io_err| Error::Io {
                path: public_root.clone(),
                reason: io_err.to_string(),
            })?;
        }
        Err(err) => {
            return Err(Error::Io {
                path: public_root,
                reason: err.to_string(),
            });
        }
    }

    let mut current_dir =
        Dir::open_ambient_dir(&public_root, cap_std::ambient_authority()).map_err(|err| Error::Io {
            path: public_root.clone(),
            reason: err.to_string(),
        })?;

    let segments: Vec<&str> = clean.split('/').collect();
    let Some((file_name, parent_segments)) = segments.split_last() else {
        return Err(Error::Io {
            path: public_root,
            reason: "empty relative asset path".to_owned(),
        });
    };

    let mut walked = public_root.clone();
    for segment in parent_segments {
        walked.push(segment);
        match current_dir.symlink_metadata(segment) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(Error::Io {
                        path: walked,
                        reason: "refusing to traverse symlink or non-directory inside public/".to_owned(),
                    });
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                current_dir.create_dir(segment).map_err(|io_err| Error::Io {
                    path: walked.clone(),
                    reason: io_err.to_string(),
                })?;
            }
            Err(err) => {
                return Err(Error::Io {
                    path: walked,
                    reason: err.to_string(),
                });
            }
        }
        current_dir = current_dir.open_dir(segment).map_err(|err| Error::Io {
            path: walked.clone(),
            reason: err.to_string(),
        })?;
    }

    let destination = walked.join(file_name);
    if let Ok(meta) = current_dir.symlink_metadata(file_name)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        return Err(Error::Io {
            path: destination,
            reason: "refusing to overwrite symlink or non-file inside public/".to_owned(),
        });
    }

    let pid = std::process::id();
    let mut created: Option<(String, cap_std::fs::File)> = None;
    for _ in 0..MAX_TEMP_ATTEMPTS {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = format!(".{file_name}.tmp.{pid}.{seq}");
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        match current_dir.open_with(&candidate, &opts) {
            Ok(file) => {
                created = Some((candidate, file));
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(Error::Io {
                    path: walked.join(candidate),
                    reason: err.to_string(),
                });
            }
        }
    }

    let Some((temp_name, mut temp_file)) = created else {
        return Err(Error::Io {
            path: destination,
            reason: "could not allocate unique exclusive temporary file".to_owned(),
        });
    };

    // Only unlink `temp_name` from this point on, because this invocation exclusively created it.
    let write_res = temp_file.write_all(bytes).and_then(|()| temp_file.flush());
    drop(temp_file);
    if let Err(err) = write_res {
        let _ = current_dir.remove_file(&temp_name);
        return Err(Error::Io {
            path: walked.join(&temp_name),
            reason: err.to_string(),
        });
    }

    // Re-check destination is not a symlink right before atomic in-directory rename.
    if let Ok(meta) = current_dir.symlink_metadata(file_name)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        let _ = current_dir.remove_file(&temp_name);
        return Err(Error::Io {
            path: destination,
            reason: "refusing to overwrite symlink or non-file inside public/".to_owned(),
        });
    }

    if let Err(err) = current_dir.rename(&temp_name, &current_dir, file_name) {
        let _ = current_dir.remove_file(&temp_name);
        return Err(Error::Io {
            path: destination,
            reason: err.to_string(),
        });
    }

    Ok(())
}
