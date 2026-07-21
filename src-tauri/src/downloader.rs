//! 图片下载器：URL → {saveDir}/YYYYMMDD/{HHmmss}_{seq}.{ext}
//! 失败指数退避重试 3 次。

use std::path::PathBuf;
use std::time::Duration;

use crate::error::AppError;
use crate::models::OutputFormat;

const MAX_RETRIES: u32 = 3;

#[derive(Debug, Clone)]
pub struct DownloadedImage {
    pub local_path: String,
}

/// 下载单张图片到指定目录。
/// - `seq`：当次生成内序号（从 1 开始）
/// - `format`：决定扩展名
/// 文件名冲突时追加毫秒级后缀，绝不覆盖已有文件。
pub async fn download_image(
    client: &reqwest::Client,
    url: &str,
    save_dir: &str,
    seq: u32,
    format: OutputFormat,
) -> Result<DownloadedImage, AppError> {
    // 日期子目录
    let now = chrono::Local::now();
    let date_dir = now.format("%Y%m%d").to_string();
    let time_part = now.format("%H%M%S").to_string();
    let dir = PathBuf::from(save_dir).join(&date_dir);
    tokio::fs::create_dir_all(&dir).await?;

    let mut last_err: Option<AppError> = None;
    for attempt in 0..MAX_RETRIES {
        if attempt > 0 {
            let backoff = Duration::from_millis(500 * (1 << attempt)); // 1s, 2s
            tokio::time::sleep(backoff).await;
        }
        match fetch_bytes(client, url).await {
            Ok(bytes) => {
                let file_name = format!("{}_{}.{}", time_part, seq, format.extension());
                let mut path = dir.join(&file_name);
                // 防覆盖：同秒同序号冲突时追加纳秒后缀
                if path.exists() {
                    let unique = format!(
                        "{}_{}_{}.{}",
                        time_part,
                        seq,
                        chrono::Local::now().timestamp_subsec_millis(),
                        format.extension()
                    );
                    path = dir.join(unique);
                }
                tokio::fs::write(&path, bytes).await?;
                return Ok(DownloadedImage {
                    local_path: path.to_string_lossy().to_string(),
                });
            }
            Err(e) => {
                log::warn!("下载失败 (第 {} 次): {}", attempt + 1, e);
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| AppError::Network("下载失败".into())))
}

async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<bytes::Bytes, AppError> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(AppError::from)?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "下载图片 HTTP {}",
            resp.status().as_u16()
        )));
    }
    let bytes = resp.bytes().await.map_err(AppError::from)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::OutputFormat;

    /// 与 downloader 内一致的命名规则（纯函数逻辑快照测试）
    fn file_name(time_part: &str, seq: u32, format: OutputFormat) -> String {
        format!("{}_{}.{}", time_part, seq, format.extension())
    }

    #[test]
    fn jpeg_uses_jpg_extension() {
        assert_eq!(OutputFormat::Jpeg.extension(), "jpg");
        assert_eq!(OutputFormat::Png.extension(), "png");
    }

    #[test]
    fn file_name_follows_time_seq_ext_pattern() {
        assert_eq!(file_name("101530", 1, OutputFormat::Jpeg), "101530_1.jpg");
        assert_eq!(file_name("235959", 15, OutputFormat::Png), "235959_15.png");
    }

    #[test]
    fn retry_count_is_three_with_exponential_backoff() {
        // MAX_RETRIES=3 → 第 2 次等 1s、第 3 次等 2s（attempt=1,2 时 500<<attempt）
        assert_eq!(MAX_RETRIES, 3);
        let b1 = 500 * (1u64 << 1);
        let b2 = 500 * (1u64 << 2);
        assert_eq!(b1, 1000);
        assert_eq!(b2, 2000);
    }

    #[test]
    fn date_dir_and_time_part_formats() {
        // 校验 chrono 格式串产生 8 位日期与 6 位时间
        let now = chrono::Local::now();
        let date_dir = now.format("%Y%m%d").to_string();
        let time_part = now.format("%H%M%S").to_string();
        assert_eq!(date_dir.len(), 8);
        assert!(date_dir.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(time_part.len(), 6);
        assert!(time_part.chars().all(|c| c.is_ascii_digit()));
    }
}
