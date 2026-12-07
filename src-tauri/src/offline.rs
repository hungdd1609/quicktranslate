use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::error::AppError;

pub const DEFAULT_HF_BASE_URL: &str = "https://huggingface.co";
const PROGRESS_THROTTLE: Duration = Duration::from_millis(80);
static DOWNLOAD_SEQ: AtomicU64 = AtomicU64::new(1);

pub const OFFLINE_MODEL_FILES: [&str; 6] = [
    "config.json",
    "generation_config.json",
    "tokenizer.json",
    "tokenizer_config.json",
    "onnx/encoder_model_quantized.onnx",
    "onnx/decoder_model_merged_quantized.onnx",
];

#[derive(Debug, Clone, Copy)]
pub struct OfflinePackSpec {
    pub id: &'static str,
    pub repos: &'static [&'static str],
}

pub const OFFLINE_PACK_SPECS: &[OfflinePackSpec] = &[
    OfflinePackSpec {
        id: "vi",
        repos: &["Xenova/opus-mt-vi-en", "Xenova/opus-mt-en-vi"],
    },
    OfflinePackSpec {
        id: "zh",
        repos: &["Xenova/opus-mt-zh-en", "Xenova/opus-mt-en-zh"],
    },
    OfflinePackSpec {
        id: "ja",
        repos: &["Xenova/opus-mt-ja-en", "Xenova/opus-mt-en-jap"],
    },
    OfflinePackSpec {
        id: "ko",
        repos: &["Xenova/opus-mt-ko-en", "teamwon/opus-mt-en-ko-onnx"],
    },
    OfflinePackSpec {
        id: "es",
        repos: &["Xenova/opus-mt-es-en", "Xenova/opus-mt-en-es"],
    },
    OfflinePackSpec {
        id: "fr",
        repos: &["Xenova/opus-mt-fr-en", "Xenova/opus-mt-en-fr"],
    },
    OfflinePackSpec {
        id: "pt",
        repos: &["Xenova/opus-mt-ROMANCE-en", "Xenova/opus-mt-en-ROMANCE"],
    },
    OfflinePackSpec {
        id: "ru",
        repos: &["Xenova/opus-mt-ru-en", "Xenova/opus-mt-en-ru"],
    },
    OfflinePackSpec {
        id: "id",
        repos: &["Xenova/opus-mt-id-en", "Xenova/opus-mt-en-id"],
    },
    OfflinePackSpec {
        id: "de",
        repos: &["Xenova/opus-mt-de-en", "Xenova/opus-mt-en-de"],
    },
    OfflinePackSpec {
        id: "it",
        repos: &["Xenova/opus-mt-it-en", "Xenova/opus-mt-en-it"],
    },
    OfflinePackSpec {
        id: "nl",
        repos: &["Xenova/opus-mt-nl-en", "Xenova/opus-mt-en-nl"],
    },
    OfflinePackSpec {
        id: "ar",
        repos: &["Xenova/opus-mt-ar-en", "Xenova/opus-mt-en-ar"],
    },
    OfflinePackSpec {
        id: "th",
        repos: &["Xenova/opus-mt-th-en", "Xenova/opus-mt-en-mul"],
    },
    OfflinePackSpec {
        id: "lo",
        repos: &["Xenova/opus-mt-mul-en", "Xenova/opus-mt-en-mul"],
    },
    OfflinePackSpec {
        id: "km",
        repos: &["Xenova/opus-mt-mul-en", "Xenova/opus-mt-en-mul"],
    },
    OfflinePackSpec {
        id: "tr",
        repos: &["Xenova/opus-mt-tr-en", "Xenova/opus-mt-en-mul"],
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflinePackStatus {
    pub id: String,
    pub downloaded: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineDownloadProgress {
    pub pack_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub current_file: String,
    pub percent: u8,
    pub status: String,
    pub error_message: Option<String>,
}

pub fn find_pack_spec(pack_id: &str) -> Option<&'static OfflinePackSpec> {
    OFFLINE_PACK_SPECS.iter().find(|spec| spec.id == pack_id)
}

/// Validates redirect targets for HuggingFace model downloads so redirects can
/// follow LFS/Xet CDN hops without permitting HTTP downgrade or SSRF.
pub fn is_allowed_hf_redirect(url: &reqwest::Url, allow_http_for_tests: bool) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if allow_http_for_tests
        && url.scheme() == "http"
        && matches!(host, "127.0.0.1" | "localhost")
    {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    let lower = host.to_ascii_lowercase();
    lower == "huggingface.co"
        || lower.ends_with(".huggingface.co")
        || lower.ends_with(".hf.co")
}

pub fn build_hf_download_client(allow_http_for_tests: bool) -> Result<reqwest::Client, AppError> {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.stop();
        }
        if is_allowed_hf_redirect(attempt.url(), allow_http_for_tests) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });

    let mut builder = reqwest::Client::builder()
        .redirect(policy)
        .tcp_keepalive(Duration::from_secs(30))
        .https_only(!allow_http_for_tests);

    if allow_http_for_tests || crate::translator::has_ephemeral_ide_proxy() {
        builder = builder.no_proxy();
    }

    #[cfg(unix)]
    if let Ok(pem_bytes) = fs::read("/etc/ssl/cert.pem") {
        if let Ok(certs) = reqwest::Certificate::from_pem_bundle(&pem_bytes) {
            for cert in certs {
                builder = builder.add_root_certificate(cert);
            }
        }
    }

    builder.build().map_err(|e| {
        AppError::ConfigError(format!("Failed to build offline download HTTP client: {e}"))
    })
}

struct ActiveDownloadGuard<'a> {
    manager: &'a OfflineModelManager,
    pack_id: String,
    seq_id: u64,
}

impl Drop for ActiveDownloadGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.manager.active_downloads.lock() {
            if let Some((stored_seq, _)) = guard.get(&self.pack_id) {
                if *stored_seq == self.seq_id {
                    guard.remove(&self.pack_id);
                }
            }
        }
    }
}

pub struct OfflineModelManager {
    models_dir: PathBuf,
    download_client: reqwest::Client,
    base_url: String,
    active_downloads: Mutex<HashMap<String, (u64, CancellationToken)>>,
}

impl OfflineModelManager {
    pub fn new(models_dir: PathBuf) -> Result<Self, AppError> {
        Self::with_base_url(models_dir, DEFAULT_HF_BASE_URL.to_string(), false)
    }

    pub fn with_base_url(
        models_dir: PathBuf,
        base_url: String,
        allow_http_for_tests: bool,
    ) -> Result<Self, AppError> {
        let download_client = build_hf_download_client(allow_http_for_tests)?;
        Ok(Self {
            models_dir,
            download_client,
            base_url: base_url.trim_end_matches('/').to_string(),
            active_downloads: Mutex::new(HashMap::new()),
        })
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    fn ready_marker_path(&self, pack_id: &str) -> PathBuf {
        self.models_dir.join(format!("pack_{pack_id}.ready"))
    }

    fn repo_file_path(&self, repo: &str, file: &str) -> PathBuf {
        self.models_dir.join(repo).join(file)
    }

    fn compute_pack_status(&self, spec: &OfflinePackSpec) -> OfflinePackStatus {
        if !self.ready_marker_path(spec.id).exists() {
            return OfflinePackStatus {
                id: spec.id.to_string(),
                downloaded: false,
                size_bytes: 0,
            };
        }

        let mut total_size: u64 = 0;
        for repo in spec.repos {
            for file in OFFLINE_MODEL_FILES {
                let path = self.repo_file_path(repo, file);
                let Ok(meta) = fs::metadata(&path) else {
                    return OfflinePackStatus {
                        id: spec.id.to_string(),
                        downloaded: false,
                        size_bytes: 0,
                    };
                };
                if !meta.is_file() || meta.len() == 0 {
                    return OfflinePackStatus {
                        id: spec.id.to_string(),
                        downloaded: false,
                        size_bytes: 0,
                    };
                }
                total_size = total_size.saturating_add(meta.len());
            }
        }

        OfflinePackStatus {
            id: spec.id.to_string(),
            downloaded: true,
            size_bytes: total_size,
        }
    }

    pub fn list_packs(&self) -> Vec<OfflinePackStatus> {
        OFFLINE_PACK_SPECS
            .iter()
            .map(|spec| self.compute_pack_status(spec))
            .collect()
    }

    pub fn cancel_download(&self, pack_id: &str) {
        if let Ok(guard) = self.active_downloads.lock() {
            if let Some((_, token)) = guard.get(pack_id) {
                token.cancel();
            }
        }
    }

    pub async fn download_pack<F>(
        &self,
        pack_id: &str,
        on_progress: F,
    ) -> Result<OfflinePackStatus, AppError>
    where
        F: Fn(OfflineDownloadProgress),
    {
        let spec = find_pack_spec(pack_id).ok_or_else(|| {
            AppError::ConfigError(format!("Unknown offline language pack: '{pack_id}'."))
        })?;

        let seq_id = DOWNLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
        let cancel_token = CancellationToken::new();
        {
            let mut guard = self.active_downloads.lock().map_err(|_| {
                AppError::ConfigError("Offline download registry lock poisoned.".into())
            })?;
            if let Some((_, prev_token)) = guard.get(pack_id) {
                prev_token.cancel();
            }
            guard.insert(pack_id.to_string(), (seq_id, cancel_token.clone()));
        }
        let _guard = ActiveDownloadGuard {
            manager: self,
            pack_id: pack_id.to_string(),
            seq_id,
        };

        fs::create_dir_all(&self.models_dir).map_err(|e| {
            AppError::ConfigError(format!("Failed to create offline models directory: {e}"))
        })?;

        // Calculate bytes already present on disk for shared/resumed files.
        let mut downloaded_bytes: u64 = 0;
        let mut tasks: Vec<(&'static str, &'static str, PathBuf)> = Vec::new();
        for &repo in spec.repos {
            for &file in &OFFLINE_MODEL_FILES {
                let target = self.repo_file_path(repo, file);
                if let Ok(meta) = fs::metadata(&target) {
                    if meta.is_file() && meta.len() > 0 {
                        downloaded_bytes = downloaded_bytes.saturating_add(meta.len());
                        continue;
                    }
                }
                tasks.push((repo, file, target));
            }
        }

        let mut known_total_bytes = downloaded_bytes;

        for (repo, file, target_path) in tasks {
            let display_file = format!("{repo}/{file}");

            if cancel_token.is_cancelled() {
                on_progress(OfflineDownloadProgress {
                    pack_id: pack_id.to_string(),
                    downloaded_bytes,
                    total_bytes: known_total_bytes.max(downloaded_bytes),
                    current_file: display_file,
                    percent: compute_percent(downloaded_bytes, known_total_bytes),
                    status: "cancelled".to_string(),
                    error_message: None,
                });
                return Err(AppError::Cancelled);
            }

            if let Some(parent) = target_path.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    let err = AppError::ConfigError(format!(
                        "Failed to create directory for offline model file: {e}"
                    ));
                    emit_error(
                        &on_progress,
                        pack_id,
                        downloaded_bytes,
                        known_total_bytes,
                        &display_file,
                        &err,
                    );
                    return Err(err);
                }
            }

            let url = format!("{}/{}/resolve/main/{}", self.base_url, repo, file);
            let send_fut = self
                .download_client
                .get(&url)
                .header("User-Agent", "QuickTranslate/0.4.0")
                .send();

            let resp = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    on_progress(OfflineDownloadProgress {
                        pack_id: pack_id.to_string(),
                        downloaded_bytes,
                        total_bytes: known_total_bytes.max(downloaded_bytes),
                        current_file: display_file,
                        percent: compute_percent(downloaded_bytes, known_total_bytes),
                        status: "cancelled".to_string(),
                        error_message: None,
                    });
                    return Err(AppError::Cancelled);
                }
                res = send_fut => match res {
                    Ok(r) => r,
                    Err(_) => {
                        let err = AppError::NetworkUnavailable(
                            "Cannot reach HuggingFace to download offline language pack. Check your network connection."
                                .into(),
                        );
                        emit_error(&on_progress, pack_id, downloaded_bytes, known_total_bytes, &display_file, &err);
                        return Err(err);
                    }
                }
            };

            let status = resp.status();
            if status == StatusCode::TOO_MANY_REQUESTS {
                let err = AppError::RateLimited;
                emit_error(
                    &on_progress,
                    pack_id,
                    downloaded_bytes,
                    known_total_bytes,
                    &display_file,
                    &err,
                );
                return Err(err);
            }
            if !status.is_success() {
                let err = AppError::ProviderError(format!(
                    "Failed to download {display_file} (HTTP {}).",
                    status.as_u16()
                ));
                emit_error(
                    &on_progress,
                    pack_id,
                    downloaded_bytes,
                    known_total_bytes,
                    &display_file,
                    &err,
                );
                return Err(err);
            }

            if let Some(len) = resp.content_length() {
                known_total_bytes = known_total_bytes.saturating_add(len);
            }

            on_progress(OfflineDownloadProgress {
                pack_id: pack_id.to_string(),
                downloaded_bytes,
                total_bytes: known_total_bytes.max(downloaded_bytes),
                current_file: display_file.clone(),
                percent: compute_percent(downloaded_bytes, known_total_bytes),
                status: "downloading".to_string(),
                error_message: None,
            });
            let mut last_emit = Instant::now();

            let part_path = part_file_path(&target_path);
            let mut part_file = match File::create(&part_path) {
                Ok(f) => f,
                Err(e) => {
                    let err = AppError::ConfigError(format!(
                        "Failed to create temporary model file: {e}"
                    ));
                    emit_error(
                        &on_progress,
                        pack_id,
                        downloaded_bytes,
                        known_total_bytes,
                        &display_file,
                        &err,
                    );
                    return Err(err);
                }
            };

            let mut resp = resp;
            loop {
                if cancel_token.is_cancelled() {
                    drop(part_file);
                    let _ = fs::remove_file(&part_path);
                    on_progress(OfflineDownloadProgress {
                        pack_id: pack_id.to_string(),
                        downloaded_bytes,
                        total_bytes: known_total_bytes.max(downloaded_bytes),
                        current_file: display_file,
                        percent: compute_percent(downloaded_bytes, known_total_bytes),
                        status: "cancelled".to_string(),
                        error_message: None,
                    });
                    return Err(AppError::Cancelled);
                }

                let next_chunk = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => {
                        drop(part_file);
                        let _ = fs::remove_file(&part_path);
                        on_progress(OfflineDownloadProgress {
                            pack_id: pack_id.to_string(),
                            downloaded_bytes,
                            total_bytes: known_total_bytes.max(downloaded_bytes),
                            current_file: display_file,
                            percent: compute_percent(downloaded_bytes, known_total_bytes),
                            status: "cancelled".to_string(),
                            error_message: None,
                        });
                        return Err(AppError::Cancelled);
                    }
                    chunk_res = resp.chunk() => chunk_res,
                };

                match next_chunk {
                    Ok(Some(bytes)) => {
                        if let Err(e) = part_file.write_all(&bytes) {
                            drop(part_file);
                            let _ = fs::remove_file(&part_path);
                            let err = AppError::ConfigError(format!(
                                "Failed writing offline model file: {e}"
                            ));
                            emit_error(
                                &on_progress,
                                pack_id,
                                downloaded_bytes,
                                known_total_bytes,
                                &display_file,
                                &err,
                            );
                            return Err(err);
                        }
                        downloaded_bytes = downloaded_bytes.saturating_add(bytes.len() as u64);
                        if last_emit.elapsed() >= PROGRESS_THROTTLE {
                            on_progress(OfflineDownloadProgress {
                                pack_id: pack_id.to_string(),
                                downloaded_bytes,
                                total_bytes: known_total_bytes.max(downloaded_bytes),
                                current_file: display_file.clone(),
                                percent: compute_percent(downloaded_bytes, known_total_bytes),
                                status: "downloading".to_string(),
                                error_message: None,
                            });
                            last_emit = Instant::now();
                        }
                    }
                    Ok(None) => break,
                    Err(_) => {
                        drop(part_file);
                        let _ = fs::remove_file(&part_path);
                        let err = AppError::NetworkUnavailable(format!(
                            "Connection interrupted while downloading {display_file}."
                        ));
                        emit_error(
                            &on_progress,
                            pack_id,
                            downloaded_bytes,
                            known_total_bytes,
                            &display_file,
                            &err,
                        );
                        return Err(err);
                    }
                }
            }

            if let Err(e) = part_file.flush().and_then(|_| part_file.sync_all()) {
                drop(part_file);
                let _ = fs::remove_file(&part_path);
                let err = AppError::ConfigError(format!("Failed flushing offline model file: {e}"));
                emit_error(
                    &on_progress,
                    pack_id,
                    downloaded_bytes,
                    known_total_bytes,
                    &display_file,
                    &err,
                );
                return Err(err);
            }
            drop(part_file);

            #[cfg(target_os = "windows")]
            if target_path.exists() {
                let _ = fs::remove_file(&target_path);
            }
            if let Err(e) = fs::rename(&part_path, &target_path) {
                let _ = fs::remove_file(&part_path);
                let err = AppError::ConfigError(format!("Failed finalizing offline model file: {e}"));
                emit_error(
                    &on_progress,
                    pack_id,
                    downloaded_bytes,
                    known_total_bytes,
                    &display_file,
                    &err,
                );
                return Err(err);
            }
        }

        // Write pack_{id}.ready marker so shared repos remain tracked per pack.
        let marker = self.ready_marker_path(pack_id);
        fs::write(&marker, b"ready\n").map_err(|e| {
            AppError::ConfigError(format!("Failed to finalize offline pack marker: {e}"))
        })?;

        let status = self.compute_pack_status(spec);
        on_progress(OfflineDownloadProgress {
            pack_id: pack_id.to_string(),
            downloaded_bytes: status.size_bytes,
            total_bytes: status.size_bytes,
            current_file: String::new(),
            percent: 100,
            status: "completed".to_string(),
            error_message: None,
        });

        Ok(status)
    }

    pub fn delete_pack(&self, pack_id: &str) -> Result<(), AppError> {
        let spec = find_pack_spec(pack_id).ok_or_else(|| {
            AppError::ConfigError(format!("Unknown offline language pack: '{pack_id}'."))
        })?;

        self.cancel_download(pack_id);

        let marker = self.ready_marker_path(pack_id);
        if marker.exists() {
            fs::remove_file(&marker).map_err(|e| {
                AppError::ConfigError(format!("Failed to remove offline pack marker: {e}"))
            })?;
        }

        // Keep any repository still referenced by another downloaded pack.
        let mut still_needed_repos: HashSet<&'static str> = HashSet::new();
        for other in OFFLINE_PACK_SPECS {
            if other.id != pack_id && self.ready_marker_path(other.id).exists() {
                for &repo in other.repos {
                    still_needed_repos.insert(repo);
                }
            }
        }

        for &repo in spec.repos {
            if still_needed_repos.contains(repo) {
                continue;
            }
            let repo_dir = self.models_dir.join(repo);
            if repo_dir.exists() {
                fs::remove_dir_all(&repo_dir).map_err(|e| {
                    AppError::ConfigError(format!("Failed to delete offline model folder: {e}"))
                })?;
            }
            if let Some(org_dir) = repo_dir.parent() {
                if org_dir != self.models_dir && org_dir.exists() {
                    let is_empty = fs::read_dir(org_dir)
                        .map(|mut d| d.next().is_none())
                        .unwrap_or(false);
                    if is_empty {
                        let _ = fs::remove_dir(org_dir);
                    }
                }
            }
        }

        Ok(())
    }

    /// Resolves a `qtmodel://` asset path safely inside `self.models_dir`.
    pub fn resolve_model_asset(&self, uri_path: &str) -> Option<(Vec<u8>, &'static str)> {
        if uri_path.contains("..")
            || uri_path.contains('\\')
            || uri_path.contains(':')
            || uri_path.contains('\0')
        {
            return None;
        }

        let rel = uri_path.trim_start_matches('/');
        if rel.is_empty() {
            return None;
        }

        let rel_path = Path::new(rel);
        let mut has_components = false;
        for component in rel_path.components() {
            match component {
                Component::Normal(_) => has_components = true,
                _ => return None,
            }
        }
        if !has_components {
            return None;
        }

        let content_type = if rel.ends_with(".json") {
            "application/json"
        } else if rel.ends_with(".onnx") {
            "application/octet-stream"
        } else {
            return None;
        };

        let canon_root = fs::canonicalize(&self.models_dir).ok()?;
        let candidate = self.models_dir.join(rel_path);
        let canon_file = fs::canonicalize(&candidate).ok()?;
        if !canon_file.starts_with(&canon_root) {
            return None;
        }
        if !canon_file.is_file() {
            return None;
        }

        let bytes = fs::read(&canon_file).ok()?;
        Some((bytes, content_type))
    }
}

fn part_file_path(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model");
    target.with_file_name(format!("{file_name}.part"))
}

fn compute_percent(downloaded: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((downloaded.saturating_mul(100)) / total).min(99) as u8
}

fn emit_error<F>(
    on_progress: &F,
    pack_id: &str,
    downloaded_bytes: u64,
    total_bytes: u64,
    current_file: &str,
    err: &AppError,
) where
    F: Fn(OfflineDownloadProgress),
{
    on_progress(OfflineDownloadProgress {
        pack_id: pack_id.to_string(),
        downloaded_bytes,
        total_bytes: total_bytes.max(downloaded_bytes),
        current_file: current_file.to_string(),
        percent: compute_percent(downloaded_bytes, total_bytes),
        status: "error".to_string(),
        error_message: Some(err.user_message()),
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use tempfile::tempdir;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    async fn mount_repo_files(server: &MockServer, repo: &str, payload: &[u8]) {
        for file in OFFLINE_MODEL_FILES {
            Mock::given(method("GET"))
                .and(path(format!("/{repo}/resolve/main/{file}")))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(payload.to_vec()))
                .mount(server)
                .await;
        }
    }

    #[tokio::test]
    async fn downloads_pack_reports_progress_and_serves_assets() {
        let server = MockServer::start().await;
        mount_repo_files(&server, "Xenova/opus-mt-vi-en", b"{\"ok\":true}").await;
        mount_repo_files(&server, "Xenova/opus-mt-en-vi", b"onnx-bytes").await;

        let dir = tempdir().expect("tempdir");
        let mgr = OfflineModelManager::with_base_url(
            dir.path().join("offline_models"),
            server.uri(),
            true,
        )
        .expect("manager");

        let before = mgr.list_packs();
        assert_eq!(before.len(), OFFLINE_PACK_SPECS.len());
        assert!(before.iter().any(|p| p.id == "ko"));
        assert!(!before.iter().find(|p| p.id == "vi").unwrap().downloaded);

        let events = StdMutex::new(Vec::<OfflineDownloadProgress>::new());
        let status = mgr
            .download_pack("vi", |p| {
                events.lock().unwrap().push(p);
            })
            .await
            .expect("download vi");

        assert!(status.downloaded);
        assert!(status.size_bytes > 0);
        assert!(mgr.models_dir().join("pack_vi.ready").exists());

        let recorded = events.lock().unwrap();
        assert!(recorded.iter().any(|p| p.status == "downloading"));
        assert_eq!(recorded.last().unwrap().status, "completed");
        assert_eq!(recorded.last().unwrap().percent, 100);

        let after = mgr.list_packs();
        assert!(after.iter().find(|p| p.id == "vi").unwrap().downloaded);

        // Verify qtmodel:// asset resolution & MIME types
        let (json_bytes, json_mime) = mgr
            .resolve_model_asset("/Xenova/opus-mt-vi-en/config.json")
            .expect("resolve json");
        assert_eq!(json_mime, "application/json");
        assert_eq!(json_bytes, b"{\"ok\":true}");

        let (onnx_bytes, onnx_mime) = mgr
            .resolve_model_asset("/Xenova/opus-mt-en-vi/onnx/encoder_model_quantized.onnx")
            .expect("resolve onnx");
        assert_eq!(onnx_mime, "application/octet-stream");
        assert_eq!(onnx_bytes, b"onnx-bytes");
    }

    #[tokio::test]
    async fn cancellation_mid_download_cleans_up_part_files() {
        let server = MockServer::start().await;
        // First 5 files fast, 6th file delayed so cancel triggers mid-download
        for file in &OFFLINE_MODEL_FILES[..5] {
            Mock::given(method("GET"))
                .and(path(format!("/Xenova/opus-mt-vi-en/resolve/main/{file}")))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(b"small".to_vec()))
                .mount(&server)
                .await;
        }
        Mock::given(method("GET"))
            .and(path(
                "/Xenova/opus-mt-vi-en/resolve/main/onnx/decoder_model_merged_quantized.onnx",
            ))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_millis(300))
                    .set_body_bytes(b"delayed-onnx".to_vec()),
            )
            .mount(&server)
            .await;

        let dir = tempdir().expect("tempdir");
        let mgr = std::sync::Arc::new(
            OfflineModelManager::with_base_url(
                dir.path().join("offline_models"),
                server.uri(),
                true,
            )
            .expect("manager"),
        );

        let mgr_cancel = std::sync::Arc::clone(&mgr);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(80)).await;
            mgr_cancel.cancel_download("vi");
        });

        let err = mgr
            .download_pack("vi", |_| {})
            .await
            .expect_err("expected cancelled");
        assert!(matches!(err, AppError::Cancelled));

        let part_path = mgr
            .models_dir()
            .join("Xenova/opus-mt-vi-en/onnx/decoder_model_merged_quantized.onnx.part");
        assert!(!part_path.exists());
        assert!(!mgr
            .list_packs()
            .into_iter()
            .find(|p| p.id == "vi")
            .unwrap()
            .downloaded);
    }

    #[tokio::test]
    async fn delete_pack_preserves_shared_repos_until_last_referencing_pack_is_deleted() {
        let server = MockServer::start().await;
        mount_repo_files(&server, "Xenova/opus-mt-mul-en", b"mul-en").await;
        mount_repo_files(&server, "Xenova/opus-mt-en-mul", b"en-mul").await;

        let dir = tempdir().expect("tempdir");
        let mgr = OfflineModelManager::with_base_url(
            dir.path().join("offline_models"),
            server.uri(),
            true,
        )
        .expect("manager");

        mgr.download_pack("lo", |_| {}).await.expect("download lo");
        mgr.download_pack("km", |_| {}).await.expect("download km");

        // Deleting "lo" removes pack_lo.ready but keeps shared repos for "km"
        mgr.delete_pack("lo").expect("delete lo");
        let packs = mgr.list_packs();
        assert!(!packs.iter().find(|p| p.id == "lo").unwrap().downloaded);
        assert!(packs.iter().find(|p| p.id == "km").unwrap().downloaded);
        assert!(mgr.models_dir().join("Xenova/opus-mt-en-mul").exists());

        // Deleting "km" removes the remaining shared repos
        mgr.delete_pack("km").expect("delete km");
        assert!(!mgr.models_dir().join("Xenova/opus-mt-en-mul").exists());
        assert!(!mgr.models_dir().join("Xenova/opus-mt-mul-en").exists());
    }

    #[test]
    fn resolve_model_asset_rejects_traversal_and_non_model_files() {
        let dir = tempdir().expect("tempdir");
        let models_dir = dir.path().join("offline_models");
        fs::create_dir_all(models_dir.join("Xenova/opus-mt-vi-en")).unwrap();
        fs::write(models_dir.join("pack_vi.ready"), b"ready").unwrap();
        fs::write(
            models_dir.join("Xenova/opus-mt-vi-en/config.json"),
            b"{}",
        )
        .unwrap();

        let mgr = OfflineModelManager::new(models_dir).expect("mgr");
        assert!(mgr.resolve_model_asset("/../../etc/passwd").is_none());
        assert!(mgr.resolve_model_asset("\\..\\secret.json").is_none());
        assert!(mgr.resolve_model_asset("/C:/secret.json").is_none());
        assert!(mgr.resolve_model_asset("/pack_vi.ready").is_none());
        assert!(mgr
            .resolve_model_asset("/Xenova/opus-mt-vi-en/config.json")
            .is_some());
    }

    #[test]
    fn hf_redirect_policy_permits_only_https_hf_domains() {
        let allowed_hf = reqwest::Url::parse("https://huggingface.co/repo/file").unwrap();
        let allowed_cdn = reqwest::Url::parse("https://cdn-lfs.hf.co/blob/123").unwrap();
        let allowed_xet =
            reqwest::Url::parse("https://cas-bridge.xethub.hf.co/obj/abc").unwrap();
        let rejected_http = reqwest::Url::parse("http://cdn-lfs.hf.co/blob/123").unwrap();
        let rejected_evil = reqwest::Url::parse("https://evil.example.com/payload").unwrap();
        let rejected_lookalike =
            reqwest::Url::parse("https://fakehuggingface.co/payload").unwrap();

        assert!(is_allowed_hf_redirect(&allowed_hf, false));
        assert!(is_allowed_hf_redirect(&allowed_cdn, false));
        assert!(is_allowed_hf_redirect(&allowed_xet, false));
        assert!(!is_allowed_hf_redirect(&rejected_http, false));
        assert!(!is_allowed_hf_redirect(&rejected_evil, false));
        assert!(!is_allowed_hf_redirect(&rejected_lookalike, false));
    }
}
