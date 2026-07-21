//! 统一错误类型。所有命令错误序列化为 { code, message } 传给前端。

use serde::Serialize;
use thiserror::Error;

use crate::models::ErrorPayload;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("鉴权失败：{0}")]
    AuthFailed(String),
    #[error("内容审核未通过：{0}")]
    ModerationBlocked(String),
    #[error("参数错误：{0}")]
    InvalidParam(String),
    #[error("请求过于频繁：{0}")]
    RateLimited(String),
    #[error("上游服务异常：{0}")]
    Upstream(String),
    #[error("网络错误：{0}")]
    Network(String),
    #[error("文件读写错误：{0}")]
    Io(String),
    #[error("未知错误：{0}")]
    Unknown(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::AuthFailed(_) => "AUTH_FAILED",
            AppError::ModerationBlocked(_) => "MODERATION_BLOCKED",
            AppError::InvalidParam(_) => "INVALID_PARAM",
            AppError::RateLimited(_) => "RATE_LIMITED",
            AppError::Upstream(_) => "UPSTREAM_5XX",
            AppError::Network(_) => "NETWORK",
            AppError::Io(_) => "IO",
            AppError::Unknown(_) => "UNKNOWN",
        }
    }

    /// 转为写入 GenerationRecord 的负载类型
    pub fn body(&self) -> ErrorPayload {
        ErrorPayload {
            code: self.code().to_string(),
            message: self.to_string(),
        }
    }
}

/// Tauri 命令要求错误实现 Serialize；序列化为 { code, message }
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.body().serialize(serializer)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() || e.is_connect() {
            AppError::Network(e.to_string())
        } else {
            AppError::Unknown(e.to_string())
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Unknown(format!("JSON 解析失败: {}", e))
    }
}

/// 按 HTTP 状态码与上游错误体映射为 AppError
pub fn map_api_error(status: u16, code: &str, message: &str) -> AppError {
    let msg = if message.is_empty() {
        format!("HTTP {}", status)
    } else {
        message.to_string()
    };
    let lower = code.to_ascii_lowercase();
    match status {
        401 | 403 => AppError::AuthFailed(msg),
        429 => AppError::RateLimited(msg),
        400 => {
            if lower.contains("sensitive") || lower.contains("moderation") {
                AppError::ModerationBlocked(msg)
            } else {
                AppError::InvalidParam(msg)
            }
        }
        s if (500..=599).contains(&s) => AppError::Upstream(msg),
        _ => {
            if lower.contains("sensitive") {
                AppError::ModerationBlocked(msg)
            } else {
                AppError::Unknown(format!("HTTP {}: {}", status, msg))
            }
        }
    }
}
