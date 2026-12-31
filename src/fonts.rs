use crate::downloader::{
    DownloadProgress, DownloadStage, build_http_client, download_to_file, send_progress,
    validate_download_url,
};
use std::io::Read;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

const CJK_FONT_FILENAME: &str = "NotoSansSC-VF.ttf";
const MIN_FONT_BYTES: u64 = 1024 * 1024;

pub const CJK_FONT_URLS: &[&str] = &[
    "https://cdn.jsdelivr.net/gh/google/fonts@main/ofl/notosanssc/NotoSansSC%5Bwght%5D.ttf",
    "https://raw.githubusercontent.com/google/fonts/main/ofl/notosanssc/NotoSansSC%5Bwght%5D.ttf",
];

pub fn managed_cjk_font_path() -> Result<PathBuf, String> {
    Ok(crate::adb::app_data_dir()?
        .join("fonts")
        .join(CJK_FONT_FILENAME))
}

pub fn is_valid_sfnt_header(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    matches!(
        &bytes[..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"ttcf"
    )
}

pub fn is_cjk_font_cached() -> bool {
    let Ok(path) = managed_cjk_font_path() else {
        return false;
    };
    let Ok(meta) = std::fs::metadata(&path) else {
        return false;
    };
    if meta.len() < MIN_FONT_BYTES {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(&path) else {
        return false;
    };
    let mut header = [0u8; 4];
    file.read_exact(&mut header).is_ok() && is_valid_sfnt_header(&header)
}

pub fn load_cached_cjk_font_bytes() -> Option<Vec<u8>> {
    if !is_cjk_font_cached() {
        return None;
    }
    let path = managed_cjk_font_path().ok()?;
    let bytes = std::fs::read(&path).ok()?;
    if (bytes.len() as u64) >= MIN_FONT_BYTES && is_valid_sfnt_header(&bytes) {
        Some(bytes)
    } else {
        None
    }
}

pub async fn download_cjk_font(
    progress_tx: UnboundedSender<DownloadProgress>,
) -> Result<Vec<u8>, String> {
    let target_path = managed_cjk_font_path()?;
    if let Some(parent) = target_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建字体目录失败: {e}"))?;
    }

    let client = build_http_client()?;
    let tmp_path = target_path.with_extension("ttf.downloading");
    let mut last_err = String::from("未找到可用的中文字体下载源");

    for raw_url in CJK_FONT_URLS {
        let url = match validate_download_url(raw_url, false) {
            Ok(u) => u,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        send_progress(
            &progress_tx,
            DownloadStage::Downloading,
            0,
            None,
            "正在连接中文字体下载源",
        );

        let dl_res = download_to_file(
            &client,
            &url,
            &tmp_path,
            "中文字体 (Noto Sans SC)",
            &progress_tx,
        )
        .await;

        let (downloaded, total) = match dl_res {
            Ok(pair) => pair,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        let bytes = match tokio::fs::read(&tmp_path).await {
            Ok(b) => b,
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                last_err = format!("读取字体缓存文件失败: {e}");
                continue;
            }
        };

        if (bytes.len() as u64) < MIN_FONT_BYTES || !is_valid_sfnt_header(&bytes) {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            last_err = "下载的字体文件无效（文件过小或格式错误）".to_string();
            continue;
        }

        if target_path.exists() {
            let _ = tokio::fs::remove_file(&target_path).await;
        }
        if let Err(e) = tokio::fs::rename(&tmp_path, &target_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            last_err = format!("保存字体文件失败: {e}");
            continue;
        }

        send_progress(
            &progress_tx,
            DownloadStage::Done,
            downloaded,
            total,
            "中文字体已就绪",
        );
        return Ok(bytes);
    }

    send_progress(&progress_tx, DownloadStage::Error, 0, None, &last_err);
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_valid_sfnt_header_accepts_known_formats() {
        assert!(is_valid_sfnt_header(&[0x00, 0x01, 0x00, 0x00, 0x00]));
        assert!(is_valid_sfnt_header(b"OTTO\x00"));
        assert!(is_valid_sfnt_header(b"true\x00"));
        assert!(is_valid_sfnt_header(b"ttcf\x00"));
    }

    #[test]
    fn is_valid_sfnt_header_rejects_invalid_data() {
        assert!(!is_valid_sfnt_header(b""));
        assert!(!is_valid_sfnt_header(b"<!D"));
        assert!(!is_valid_sfnt_header(b"<!DOCTYPE html>"));
        assert!(!is_valid_sfnt_header(&[0x50, 0x4b, 0x03, 0x04]));
    }

    #[test]
    fn managed_cjk_font_path_ends_with_expected_filename() {
        let path = managed_cjk_font_path().unwrap();
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(CJK_FONT_FILENAME)
        );
    }
}
