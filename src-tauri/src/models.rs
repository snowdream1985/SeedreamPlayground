//! Rust 侧数据结构，与前端 src/types/models.ts 字段对齐（camelCase 序列化）。

use serde::{Deserialize, Serialize};

// ===== 模型与参数 =====

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelId {
    #[serde(rename = "doubao-seedream-5-0-pro")]
    Pro,
    #[serde(rename = "doubao-seedream-5-0-lite")]
    Lite,
}

impl ModelId {
    /// 默认 API 模型 ID（设置页可覆盖）
    pub fn default_model_name(&self) -> &'static str {
        match self {
            ModelId::Pro => "doubao-seedream-5-0-pro-260628",
            ModelId::Lite => "doubao-seedream-5-0-260128",
        }
    }
    /// 总像素闭区间
    pub fn pixel_range(&self) -> (u64, u64) {
        match self {
            ModelId::Pro => (921_600, 4_624_220),
            ModelId::Lite => (3_686_400, 16_777_216),
        }
    }
    pub fn max_ref_images(&self) -> usize {
        match self {
            ModelId::Pro => 10,
            ModelId::Lite => 14,
        }
    }
    pub fn supports_sequential(&self) -> bool {
        matches!(self, ModelId::Lite)
    }
    pub fn supports_stream(&self) -> bool {
        matches!(self, ModelId::Lite)
    }
    pub fn supports_web_search(&self) -> bool {
        matches!(self, ModelId::Lite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SequentialMode {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "storybook")]
    Storybook,
    #[serde(rename = "comic")]
    Comic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeTier {
    #[serde(rename = "1K")]
    K1,
    #[serde(rename = "2K")]
    K2,
    #[serde(rename = "3K")]
    K3,
    #[serde(rename = "4K")]
    K4,
}

impl SizeTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            SizeTier::K1 => "1K",
            SizeTier::K2 => "2K",
            SizeTier::K3 => "3K",
            SizeTier::K4 => "4K",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OutputFormat {
    #[default]
    #[serde(rename = "jpeg")]
    Jpeg,
    #[serde(rename = "png")]
    Png,
}

impl OutputFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            OutputFormat::Jpeg => "jpeg",
            OutputFormat::Png => "png",
        }
    }
    pub fn extension(&self) -> &'static str {
        match self {
            OutputFormat::Jpeg => "jpg",
            OutputFormat::Png => "png",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplicitSize {
    pub width: u32,
    pub height: u32,
}

/// 前端提交的生成参数（与 TS GenerateParams 对齐；aspectRatio 仅作透传记录）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateParamsDto {
    pub model: ModelId,
    pub prompt: String,
    #[serde(default)]
    pub ref_images: Vec<String>,
    pub sequential_mode: SequentialMode,
    pub size_tier: SizeTier,
    #[serde(default)]
    pub explicit_size: Option<ExplicitSize>,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_max_images")]
    pub max_images: u32,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub web_search: bool,
    pub output_format: OutputFormat,
}

fn default_aspect_ratio() -> String {
    "auto".to_string()
}
fn default_max_images() -> u32 {
    1
}

// ===== 生成记录 =====

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageStatus {
    Pending,
    Downloading,
    Ok,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultImage {
    pub id: String,
    pub url: Option<String>,
    pub local_path: Option<String>,
    pub status: ImageStatus,
    pub favorite: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub error: Option<String>,
}

impl ResultImage {
    pub fn pending(id: String) -> Self {
        Self {
            id,
            url: None,
            local_path: None,
            status: ImageStatus::Pending,
            favorite: false,
            width: None,
            height: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    Generating,
    Done,
    PartialFailed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationRecord {
    pub id: String,
    pub created_at: i64,
    pub model: ModelId,
    pub prompt: String,
    pub final_prompt: String,
    pub params: GenerateParamsDto,
    pub ref_images: Vec<String>,
    pub results: Vec<ResultImage>,
    pub elapsed_ms: Option<i64>,
    pub api_elapsed_ms: Option<i64>,
    pub download_elapsed_ms: Option<i64>,
    pub status: RecordStatus,
    pub error: Option<ErrorPayload>,
    /// 会话标题，默认取 prompt 前20字
    #[serde(default)]
    pub title: String,
    /// 所属会话 ID（同一会话的多条记录共享；旧数据为空时迁移为记录自身 id）
    #[serde(default)]
    pub session_id: String,
}

// ===== 设置 =====

/// 默认方舟图片生成 API 地址（设置页可覆盖）
pub const DEFAULT_API_ENDPOINT: &str =
    "https://ark.cn-beijing.volces.com/api/v3/images/generations";

/// Rust 内部完整设置（含 apiKey，不直接回传前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub api_key: String,
    pub save_dir: Option<String>,
    #[serde(default = "default_true")]
    pub default_stream: bool,
    #[serde(default = "default_format")]
    pub default_format: OutputFormat,
    /// 图片生成 API 地址
    #[serde(default = "default_api_endpoint")]
    pub api_endpoint: String,
    /// pro 模型 ID
    #[serde(default = "default_model_pro")]
    pub model_pro: String,
    /// lite 模型 ID
    #[serde(default = "default_model_lite")]
    pub model_lite: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            save_dir: None,
            default_stream: true,
            default_format: OutputFormat::Jpeg,
            api_endpoint: default_api_endpoint(),
            model_pro: default_model_pro(),
            model_lite: default_model_lite(),
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_format() -> OutputFormat {
    OutputFormat::Jpeg
}
fn default_api_endpoint() -> String {
    DEFAULT_API_ENDPOINT.to_string()
}
fn default_model_pro() -> String {
    ModelId::Pro.default_model_name().to_string()
}
fn default_model_lite() -> String {
    ModelId::Lite.default_model_name().to_string()
}

/// 回传前端的脱敏设置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsDto {
    pub has_api_key: bool,
    pub save_dir: Option<String>,
    pub default_stream: bool,
    pub default_format: OutputFormat,
    pub api_endpoint: String,
    pub model_pro: String,
    pub model_lite: String,
}

impl From<&Settings> for AppSettingsDto {
    fn from(s: &Settings) -> Self {
        Self {
            has_api_key: !s.api_key.trim().is_empty(),
            save_dir: s.save_dir.clone(),
            default_stream: s.default_stream,
            default_format: s.default_format,
            api_endpoint: s.api_endpoint.clone(),
            model_pro: s.model_pro.clone(),
            model_lite: s.model_lite.clone(),
        }
    }
}

/// 前端保存设置的输入；api_key 为 None/空串 表示不修改
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SaveSettingsInput {
    pub api_key: Option<String>,
    pub save_dir: Option<String>,
    #[serde(default = "default_true")]
    pub default_stream: bool,
    #[serde(default = "default_format")]
    pub default_format: OutputFormat,
    #[serde(default = "default_api_endpoint")]
    pub api_endpoint: String,
    #[serde(default = "default_model_pro")]
    pub model_pro: String,
    #[serde(default = "default_model_lite")]
    pub model_lite: String,
}

impl Default for SaveSettingsInput {
    fn default() -> Self {
        Self {
            api_key: None,
            save_dir: None,
            default_stream: true,
            default_format: OutputFormat::Jpeg,
            api_endpoint: default_api_endpoint(),
            model_pro: default_model_pro(),
            model_lite: default_model_lite(),
        }
    }
}

// ===== 历史过滤 =====

/// 会话聚合摘要（侧边栏列表用）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub session_id: String,
    pub title: String,
    pub prompt: String,
    /// 会话内最新记录时间
    pub latest_at: i64,
    /// 会话内记录数
    pub count: usize,
    /// 是否有生成中的记录
    pub has_generating: bool,
    /// 最新记录状态
    pub last_status: RecordStatus,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RecordFilterDto {
    pub only_favorites: bool,
    pub model: Option<ModelId>,
    /// 日期范围 [起始, 结束] YYYY-MM-DD
    pub date_range: Option<(String, String)>,
    /// 按会话过滤
    pub session_id: Option<String>,
}

// ===== 方舟 API 请求/响应 =====

#[derive(Debug, Clone, Serialize)]
pub struct ArkImageRequest {
    pub model: String,
    pub prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    pub response_format: String,
    pub watermark: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequential_image_generation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequential_image_generation_options: Option<SequentialOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ArkTool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SequentialOptions {
    pub max_images: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArkTool {
    #[serde(rename = "type")]
    pub tool_type: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ArkImageResponse {
    #[serde(default)]
    pub data: Vec<ArkImageData>,
    #[serde(default)]
    pub error: Option<ArkError>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ArkImageData {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub error: Option<ArkError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArkError {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub message: String,
}

// ===== SSE 事件 =====

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SseEvent {
    #[serde(rename = "type", default)]
    pub event_type: String,
    #[serde(default)]
    pub image_index: Option<u32>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub error: Option<ArkError>,
}

pub const SSE_PARTIAL_SUCCEEDED: &str = "image_generation.partial_succeeded";
pub const SSE_PARTIAL_FAILED: &str = "image_generation.partial_failed";
pub const SSE_COMPLETED: &str = "image_generation.completed";
