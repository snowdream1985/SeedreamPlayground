//! 设置持久化：{app_data_dir}/settings.json 读写 + API Key 校验。
//! API Key 只存在于 Rust 侧内存与磁盘，永不回传前端（仅 hasApiKey 标记位）。

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::models::{AppSettingsDto, SaveSettingsInput, Settings};

const SETTINGS_FILE: &str = "settings.json";

/// 设置仓库：内存缓存 + 磁盘持久化
pub struct SettingsRepo {
    inner: RwLock<Settings>,
    path: PathBuf,
}

impl SettingsRepo {
    /// 启动时加载；文件不存在则使用默认设置
    pub fn load(app: &AppHandle) -> Result<Self, AppError> {
        let dir = app
            .path()
            .app_data_dir()
            .map_err(|e| AppError::Io(format!("无法解析应用数据目录: {}", e)))?;
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(SETTINGS_FILE);
        let settings = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            serde_json::from_str::<Settings>(&raw).unwrap_or_default()
        } else {
            Settings::default()
        };
        Ok(Self {
            inner: RwLock::new(settings),
            path,
        })
    }

    pub fn get(&self) -> Settings {
        self.inner.read().clone()
    }

    pub fn dto(&self) -> AppSettingsDto {
        AppSettingsDto::from(&*self.inner.read())
    }

    /// 应用保存输入并落盘。apiKey 为 None 或空串 → 保留原值。
    pub fn apply(&self, input: SaveSettingsInput) -> Result<AppSettingsDto, AppError> {
        {
            let mut s = self.inner.write();
            if let Some(key) = &input.api_key {
                let key = key.trim();
                if !key.is_empty() {
                    s.api_key = key.to_string();
                }
            }
            // saveDir 显式传入（允许 None 表示未设置，前端总是传当前值）
            s.save_dir = input.save_dir.clone().filter(|d| !d.trim().is_empty());
            s.default_stream = input.default_stream;
            s.default_format = input.default_format;
            // API 地址与模型 ID：空串回退默认
            s.api_endpoint = if input.api_endpoint.trim().is_empty() {
                crate::models::DEFAULT_API_ENDPOINT.to_string()
            } else {
                input.api_endpoint.trim().to_string()
            };
            s.model_pro = if input.model_pro.trim().is_empty() {
                crate::models::ModelId::Pro.default_model_name().to_string()
            } else {
                input.model_pro.trim().to_string()
            };
            s.model_lite = if input.model_lite.trim().is_empty() {
                crate::models::ModelId::Lite.default_model_name().to_string()
            } else {
                input.model_lite.trim().to_string()
            };
            Self::persist(&self.path, &s)?;
        }
        Ok(self.dto())
    }

    fn persist(path: &PathBuf, settings: &Settings) -> Result<(), AppError> {
        let json = serde_json::to_string_pretty(settings)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

pub type SharedSettings = Arc<SettingsRepo>;
