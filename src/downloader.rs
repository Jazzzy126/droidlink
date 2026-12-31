use futures_util::StreamExt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio::sync::mpsc::UnboundedSender;
use url::Url;

const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
const PROGRESS_EMIT_INTERVAL_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSource {
    Managed,
    System,
    None,
}

impl ToolSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Managed => "managed",
            Self::System => "system",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStage {
    Downloading,
    Extracting,
    Done,
    Error,
}

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub stage: DownloadStage,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub message: String,
}

pub fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("droidlink/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))
}

pub fn validate_download_url(raw: &str, require_zip_ext: bool) -> Result<Url, String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|e| format!("下载链接格式无效: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        scheme => return Err(format!("不支持的下载协议: {scheme}（仅支持 http/https）")),
    }
    if require_zip_ext && !parsed.path().to_ascii_lowercase().ends_with(".zip") {
        return Err(
            "当前仅支持自动解压 .zip 格式安装包；请提供 .zip 直链或使用系统包管理器安装"
                .to_string(),
        );
    }
    Ok(parsed)
}

pub fn send_progress(
    tx: &UnboundedSender<DownloadProgress>,
    stage: DownloadStage,
    downloaded: u64,
    total: Option<u64>,
    message: impl Into<String>,
) {
    let _ = tx.send(DownloadProgress {
        stage,
        downloaded,
        total,
        message: message.into(),
    });
}

pub async fn download_to_file(
    client: &reqwest::Client,
    url: &Url,
    zip_path: &Path,
    label: &str,
    progress_tx: &UnboundedSender<DownloadProgress>,
) -> Result<(u64, Option<u64>), String> {
    let resp = client
        .get(url.clone())
        .send()
        .await
        .map_err(|e| format!("请求下载源失败: {e}"))?;

    if !resp.status().is_success() {
        let msg = format!("下载失败，HTTP 状态码: {}", resp.status());
        send_progress(progress_tx, DownloadStage::Error, 0, None, &msg);
        return Err(msg);
    }

    let total = resp.content_length();
    let file = tokio::fs::File::create(zip_path)
        .await
        .map_err(|e| format!("创建临时压缩包失败: {e}"))?;
    let mut writer = BufWriter::new(file);

    let mut downloaded: u64 = 0;
    let mut last_emit: u64 = 0;
    let mut stream = resp.bytes_stream();

    let result: Result<(), String> = async {
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| format!("读取下载流失败: {e}"))?;
            writer
                .write_all(&bytes)
                .await
                .map_err(|e| format!("写入压缩包失败: {e}"))?;
            downloaded += bytes.len() as u64;
            if downloaded - last_emit >= PROGRESS_EMIT_INTERVAL_BYTES
                || total.is_some_and(|t| downloaded >= t)
            {
                last_emit = downloaded;
                send_progress(
                    progress_tx,
                    DownloadStage::Downloading,
                    downloaded,
                    total,
                    format!("正在下载 {label}"),
                );
            }
        }
        writer
            .flush()
            .await
            .map_err(|e| format!("刷新临时压缩包失败: {e}"))?;
        Ok(())
    }
    .await;

    if let Err(err) = result {
        drop(writer);
        let _ = tokio::fs::remove_file(zip_path).await;
        send_progress(progress_tx, DownloadStage::Error, downloaded, total, &err);
        return Err(err);
    }

    Ok((downloaded, total))
}

fn sibling_temp_dir(target_dir: &Path, suffix: &str) -> PathBuf {
    let name = target_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tool".to_string());
    target_dir.with_file_name(format!("{name}.{suffix}"))
}

fn detect_common_top_dir<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<String> {
    let mut common: Option<String> = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        if let Some(first) = enclosed.components().next() {
            let name = first.as_os_str().to_string_lossy().into_owned();
            match &common {
                None => common = Some(name),
                Some(existing) if existing != &name => return None,
                Some(_) => {}
            }
        }
    }
    common
}

/// Extract a zip archive into a staging directory first and atomically swap it into `target_dir`.
/// If opening, validating, or extracting fails, `target_dir` is left untouched.
pub fn extract_zip_strip_prefix(
    zip_path: &Path,
    target_dir: &Path,
    strip_first_dir: Option<&str>,
) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("打开压缩包失败: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 ZIP 失败: {e}"))?;

    let prefix = match strip_first_dir {
        Some(p) => Some(p.to_string()),
        None => detect_common_top_dir(&mut archive),
    };

    let staging_dir = sibling_temp_dir(target_dir, "staging");
    let backup_dir = sibling_temp_dir(target_dir, "backup");

    if staging_dir.exists() {
        let _ = std::fs::remove_dir_all(&staging_dir);
    }
    std::fs::create_dir_all(&staging_dir).map_err(|e| format!("创建暂存目录失败: {e}"))?;

    let extract_res: Result<(), String> = (|| {
        let mut total_written: u64 = 0;

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("读取 ZIP 条目失败: {e}"))?;
            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };

            let rel_path = match &prefix {
                Some(p) => enclosed.strip_prefix(p).unwrap_or(&enclosed),
                None => enclosed.as_path(),
            };
            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let out_path = staging_dir.join(rel_path);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path)
                    .map_err(|e| format!("创建子目录失败: {e}"))?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("创建父目录失败: {e}"))?;
                }
                let mut out_file =
                    std::fs::File::create(&out_path).map_err(|e| format!("创建文件失败: {e}"))?;
                let written = std::io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("解压文件失败: {e}"))?;
                total_written = total_written.saturating_add(written);
                if total_written > MAX_EXTRACTED_BYTES {
                    return Err("压缩包解压体积超出安全上限".to_string());
                }

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Some(mode) = entry.unix_mode() {
                        let _ = std::fs::set_permissions(
                            &out_path,
                            std::fs::Permissions::from_mode(mode),
                        );
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(err) = extract_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    if backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    let had_existing = target_dir.exists();
    if had_existing {
        std::fs::rename(target_dir, &backup_dir).map_err(|e| {
            let _ = std::fs::remove_dir_all(&staging_dir);
            format!("备份旧目录失败（请确认无程序占用可执行文件）: {e}")
        })?;
    }

    if let Err(e) = std::fs::rename(&staging_dir, target_dir) {
        if had_existing {
            let _ = std::fs::rename(&backup_dir, target_dir);
        }
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(format!("替换目标目录失败: {e}"));
    }

    if had_existing {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_test_dir(name: &str) -> PathBuf {
        let mut bytes = [0u8; 4];
        let _ = getrandom::fill(&mut bytes);
        let id = u32::from_ne_bytes(bytes);
        let dir = std::env::temp_dir().join(format!("adb-ql-test-{name}-{id}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn validate_download_url_accepts_https_zip_with_query() {
        let url = validate_download_url(
            "https://example.com/releases/scrcpy-win64.zip?token=abc123",
            true,
        );
        assert!(url.is_ok());
    }

    #[test]
    fn validate_download_url_rejects_non_http_scheme() {
        let err = validate_download_url("file:///tmp/scrcpy.zip", true).unwrap_err();
        assert!(err.contains("不支持的下载协议"));
    }

    #[test]
    fn validate_download_url_rejects_non_zip_path() {
        let err = validate_download_url("https://example.com/scrcpy.tar.gz", true).unwrap_err();
        assert!(err.contains(".zip"));
    }

    #[test]
    fn extract_zip_strips_explicit_prefix() {
        let base = temp_test_dir("explicit-prefix");
        let zip_path = base.join("pkg.zip");
        let target = base.join("platform-tools");
        create_zip(&zip_path, &[("platform-tools/adb.exe", b"binary")]);

        extract_zip_strip_prefix(&zip_path, &target, Some("platform-tools")).unwrap();
        assert_eq!(std::fs::read(target.join("adb.exe")).unwrap(), b"binary");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn extract_zip_auto_detects_single_top_dir() {
        let base = temp_test_dir("auto-prefix");
        let zip_path = base.join("scrcpy.zip");
        let target = base.join("scrcpy");
        create_zip(
            &zip_path,
            &[
                ("scrcpy-win64-v3.1/scrcpy.exe", b"exe"),
                ("scrcpy-win64-v3.1/sub/file.txt", b"hello"),
            ],
        );

        extract_zip_strip_prefix(&zip_path, &target, None).unwrap();
        assert_eq!(std::fs::read(target.join("scrcpy.exe")).unwrap(), b"exe");
        assert_eq!(
            std::fs::read(target.join("sub").join("file.txt")).unwrap(),
            b"hello"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn extract_zip_corrupted_preserves_existing_target() {
        let base = temp_test_dir("corrupt");
        let zip_path = base.join("bad.zip");
        let target = base.join("platform-tools");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"original").unwrap();
        std::fs::write(&zip_path, b"not a valid zip").unwrap();

        assert!(extract_zip_strip_prefix(&zip_path, &target, Some("platform-tools")).is_err());
        assert_eq!(std::fs::read(target.join("keep.txt")).unwrap(), b"original");
        let _ = std::fs::remove_dir_all(&base);
    }
}
