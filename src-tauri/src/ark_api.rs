//! 方舟（Volcengine Ark）图片生成 API 客户端。
//! - 非流式：POST /images/generations，一次性 JSON 响应
//! - 流式：stream=true，按行解析 SSE（data: {...}\n\n）
//! 参考图本地路径 → base64 data URI。

use std::time::Duration;

use base64::Engine;
use futures_util::StreamExt;

use crate::error::{map_api_error, AppError};
use crate::models::{
    ArkImageData, ArkImageRequest, ArkImageResponse, ArkTool, GenerateParamsDto,
    ModelId, SequentialMode, SequentialOptions, SseEvent, DEFAULT_API_ENDPOINT,
    SSE_COMPLETED, SSE_PARTIAL_FAILED, SSE_PARTIAL_SUCCEEDED,
};

/// 请求覆盖配置：API 地址与模型 ID 映射（来自设置页，空值回退默认）
#[derive(Debug, Clone, Default)]
pub struct ApiOverrides {
    pub endpoint: Option<String>,
    pub model_pro: Option<String>,
    pub model_lite: Option<String>,
}

impl ApiOverrides {
    pub fn endpoint(&self) -> String {
        self.endpoint
            .as_deref()
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .unwrap_or(DEFAULT_API_ENDPOINT)
            .to_string()
    }
    pub fn model_name(&self, model: ModelId) -> String {
        let raw = match model {
            ModelId::Pro => self.model_pro.as_deref(),
            ModelId::Lite => self.model_lite.as_deref(),
        };
        raw.map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| model.default_model_name())
            .to_string()
    }
}

/// 由前端参数构造方舟请求体
pub fn build_request(
    params: &GenerateParamsDto,
    stream: bool,
    overrides: &ApiOverrides,
) -> Result<ArkImageRequest, AppError> {
    // 参考图：本地路径 → data:image/<fmt>;base64,...
    let image = if params.ref_images.is_empty() {
        None
    } else {
        let mut list = Vec::with_capacity(params.ref_images.len());
        for path in &params.ref_images {
            list.push(path_to_data_uri(path)?);
        }
        Some(list)
    };

    // 尺寸：显式 W×H 优先，其次档位字符串
    let size = if let Some(es) = &params.explicit_size {
        Some(format!("{}x{}", es.width, es.height))
    } else {
        Some(params.size_tier.as_str().to_string())
    };

    // 组图：仅 lite；storybook/comic 已由前端拼前缀并归一为 auto
    let (sequential, sequential_opts) = if params.model.supports_sequential() {
        match params.sequential_mode {
            SequentialMode::Off => (Some("disabled".to_string()), None),
            _ => (
                Some("auto".to_string()),
                Some(SequentialOptions {
                    max_images: params.max_images.clamp(1, 15),
                }),
            ),
        }
    } else {
        (None, None)
    };

    let tools = if params.model.supports_web_search() && params.web_search {
        Some(vec![ArkTool {
            tool_type: "web_search".to_string(),
        }])
    } else {
        None
    };

    let req = ArkImageRequest {
        model: overrides.model_name(params.model),
        prompt: params.prompt.clone(),
        image,
        size,
        response_format: "url".to_string(),
        watermark: false,
        sequential_image_generation: sequential,
        sequential_image_generation_options: sequential_opts,
        stream: if stream { Some(true) } else { None },
        tools,
        output_format: Some(params.output_format.as_str().to_string()),
    };
    log::info!(
        "[ark] 请求摘要: model={} size={:?} stream={} refs={} sequential={:?} max_images={:?} web_search={} output_format={:?} | prompt={}",
        req.model,
        req.size,
        stream,
        req.image.as_ref().map(|v| v.len()).unwrap_or(0),
        req.sequential_image_generation,
        req.sequential_image_generation_options.as_ref().map(|o| o.max_images),
        req.tools.is_some(),
        req.output_format,
        truncate(&req.prompt, 120),
    );
    Ok(req)
}

/// 日志用：截断长文本
fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max_chars).collect::<String>())
    }
}

/// 本地图片文件 → data URI
fn path_to_data_uri(path: &str) -> Result<String, AppError> {
    let bytes = std::fs::read(path)
        .map_err(|e| AppError::Io(format!("读取参考图失败 {}: {}", path, e)))?;
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpeg")
        .to_ascii_lowercase();
    let fmt = match ext.as_str() {
        "jpg" => "jpeg",
        other => other,
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:image/{};base64,{}", fmt, b64))
}

/// 非流式生成。返回每张图的数据（含 URL 或单图错误）。
pub async fn generate(
    client: &reqwest::Client,
    api_key: &str,
    params: &GenerateParamsDto,
    overrides: &ApiOverrides,
) -> Result<Vec<ArkImageData>, AppError> {
    let body = build_request(params, false, overrides)?;
    let endpoint = overrides.endpoint();
    log::info!("[ark] POST {} (非流式)", endpoint);
    let started = std::time::Instant::now();
    let resp = client
        .post(&endpoint)
        .bearer_auth(api_key)
        .json(&body)
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(AppError::from)?;

    let status = resp.status().as_u16();
    log::info!("[ark] 响应: status={} 耗时={:?}", status, started.elapsed());
    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        let (code, message) = extract_error(&text);
        log::warn!("[ark] 错误响应: status={} code={} message={}", status, code, truncate(&message, 300));
        return Err(map_api_error(status, &code, &message));
    }

    let parsed: ArkImageResponse = resp.json().await.map_err(AppError::from)?;
    if let Some(err) = parsed.error {
        log::warn!("[ark] 业务错误: code={} message={}", err.code, truncate(&err.message, 300));
        return Err(map_api_error(status, &err.code, &err.message));
    }
    log::info!("[ark] 返回图片数: {}", parsed.data.len());
    Ok(parsed.data)
}

/// SSE 事件回调
pub enum ArkStreamEvent {
    /// partial_succeeded：单图拿到 URL
    PartialSucceeded { index: u32, url: String, size: Option<String> },
    /// partial_failed：单图失败
    PartialFailed { index: u32, code: String, message: String },
    /// completed：流结束（最后一个事件）
    Completed,
}

/// 流式生成：按行解析 SSE，逐事件回调。返回时已收到 completed 或连接关闭。
pub async fn generate_stream<F>(
    client: &reqwest::Client,
    api_key: &str,
    params: &GenerateParamsDto,
    overrides: &ApiOverrides,
    mut on_event: F,
) -> Result<(), AppError>
where
    F: FnMut(ArkStreamEvent) + Send,
{
    let body = build_request(params, true, overrides)?;
    let endpoint = overrides.endpoint();
    log::info!("[ark] POST {} (流式 SSE)", endpoint);
    let started = std::time::Instant::now();
    let resp = client
        .post(&endpoint)
        .bearer_auth(api_key)
        .json(&body)
        .timeout(Duration::from_secs(600))
        .send()
        .await
        .map_err(AppError::from)?;

    let status = resp.status().as_u16();
    log::info!("[ark] SSE 连接建立: status={} 耗时={:?}", status, started.elapsed());
    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        let (code, message) = extract_error(&text);
        log::warn!("[ark] 错误响应: status={} code={} message={}", status, code, truncate(&message, 300));
        return Err(map_api_error(status, &code, &message));
    }

    let mut stream = resp.bytes_stream();
    let mut buffer = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(AppError::from)?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));

        // SSE 事件以空行分隔；逐条抽取 "data: {...}" 行
        while let Some(pos) = buffer.find("\n\n") {
            let raw_event = buffer[..pos].to_string();
            buffer = buffer[pos + 2..].to_string();
            for line in raw_event.lines() {
                let line = line.trim();
                if let Some(data) = line.strip_prefix("data:") {
                    let data = data.trim();
                    if data.is_empty() || data == "[DONE]" {
                        continue;
                    }
                    match serde_json::from_str::<SseEvent>(data) {
                        Ok(evt) => dispatch_sse(evt, &mut on_event),
                        Err(e) => log::warn!("SSE 事件解析失败: {} | data: {}", e, data),
                    }
                }
            }
        }
    }

    // 连接结束时处理缓冲区残余
    let tail = buffer.trim().to_string();
    if !tail.is_empty() {
        for line in tail.lines() {
            if let Some(data) = line.trim().strip_prefix("data:") {
                if let Ok(evt) = serde_json::from_str::<SseEvent>(data.trim()) {
                    dispatch_sse(evt, &mut on_event);
                }
            }
        }
    }

    Ok(())
}

fn dispatch_sse<F: FnMut(ArkStreamEvent) + Send>(evt: SseEvent, on_event: &mut F) {
    match evt.event_type.as_str() {
        SSE_PARTIAL_SUCCEEDED => {
            if let Some(url) = evt.url {
                log::info!(
                    "[ark] SSE 图片就绪: index={} size={:?}",
                    evt.image_index.unwrap_or(0),
                    evt.size
                );
                on_event(ArkStreamEvent::PartialSucceeded {
                    index: evt.image_index.unwrap_or(0),
                    url,
                    size: evt.size,
                });
            }
        }
        SSE_PARTIAL_FAILED => {
            let err = evt.error.unwrap_or_default();
            log::warn!(
                "[ark] SSE 单图失败: index={} code={} message={}",
                evt.image_index.unwrap_or(0),
                err.code,
                truncate(&err.message, 300)
            );
            on_event(ArkStreamEvent::PartialFailed {
                index: evt.image_index.unwrap_or(0),
                code: err.code,
                message: err.message,
            });
        }
        SSE_COMPLETED => on_event(ArkStreamEvent::Completed),
        other => log::debug!("忽略 SSE 事件类型: {}", other),
    }
}

/// 从错误响应体中提取 { error: { code, message } }
fn extract_error(text: &str) -> (String, String) {
    #[derive(serde::Deserialize)]
    struct ErrWrap {
        error: Option<crate::models::ArkError>,
    }
    match serde_json::from_str::<ErrWrap>(text) {
        Ok(w) => {
            let e = w.error.unwrap_or_default();
            (e.code, e.message)
        }
        Err(_) => (String::new(), text.chars().take(500).collect()),
    }
}

/// 用最小请求校验 API Key 可用性（A1 假设：不引入额外鉴权端点）
pub async fn validate_api_key(
    client: &reqwest::Client,
    api_key: &str,
    overrides: &ApiOverrides,
) -> Result<bool, AppError> {
    let model = overrides.model_name(ModelId::Lite);
    let endpoint = overrides.endpoint();
    log::info!("[ark] 校验 API Key: POST {} model={}", endpoint, model);
    let body = serde_json::json!({
        "model": model,
        "prompt": "test",
        "size": "2K",
        "response_format": "url",
        "watermark": false
    });
    let resp = client
        .post(&endpoint)
        .bearer_auth(api_key)
        .json(&body)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(AppError::from)?;
    let status = resp.status().as_u16();
    log::info!("[ark] 校验响应: status={}", status);
    match status {
        200..=299 => Ok(true),
        401 | 403 => Ok(false),
        _ => {
            // 其他错误（限流/参数等）不代表 Key 无效，按网络/上游错误透出
            let text = resp.text().await.unwrap_or_default();
            let (code, message) = extract_error(&text);
            log::warn!("[ark] 校验异常: status={} code={} message={}", status, code, truncate(&message, 300));
            Err(map_api_error(status, &code, &message))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::map_api_error;
    use crate::models::{
        ExplicitSize, GenerateParamsDto, ModelId, OutputFormat, SequentialMode, SizeTier,
    };
    use std::io::Write;

    fn dto(model: ModelId) -> GenerateParamsDto {
        GenerateParamsDto {
            model,
            prompt: "一只在月光下奔跑的狐狸".to_string(),
            ref_images: vec![],
            sequential_mode: SequentialMode::Off,
            size_tier: SizeTier::K2,
            explicit_size: None,
            aspect_ratio: "auto".to_string(),
            max_images: 1,
            stream: false,
            web_search: false,
            output_format: OutputFormat::Jpeg,
        }
    }

    #[test]
    fn explicit_size_overrides_tier() {
        let mut p = dto(ModelId::Pro);
        p.explicit_size = Some(ExplicitSize { width: 2048, height: 1152 });
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.size.as_deref(), Some("2048x1152"));
    }

    #[test]
    fn tier_used_when_no_explicit_size() {
        let p = dto(ModelId::Lite);
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.size.as_deref(), Some("2K"));
    }

    #[test]
    fn pro_omits_sequential_and_tools() {
        let mut p = dto(ModelId::Pro);
        p.sequential_mode = SequentialMode::Auto; // pro 不支持，后端须兜底忽略
        p.web_search = true; // pro 不支持
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert!(req.sequential_image_generation.is_none());
        assert!(req.sequential_image_generation_options.is_none());
        assert!(req.tools.is_none());
    }

    #[test]
    fn lite_sequential_off_serializes_disabled() {
        let p = dto(ModelId::Lite);
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.sequential_image_generation.as_deref(), Some("disabled"));
        assert!(req.sequential_image_generation_options.is_none());
    }

    #[test]
    fn lite_sequential_auto_sets_options_and_clamps_max_images() {
        let mut p = dto(ModelId::Lite);
        p.sequential_mode = SequentialMode::Auto;
        p.max_images = 99; // 越界，须 clamp 到 15
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.sequential_image_generation.as_deref(), Some("auto"));
        assert_eq!(req.sequential_image_generation_options.unwrap().max_images, 15);

        p.max_images = 0; // 下界 clamp 到 1
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.sequential_image_generation_options.unwrap().max_images, 1);

        p.max_images = 5;
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.sequential_image_generation_options.unwrap().max_images, 5);
    }

    #[test]
    fn lite_web_search_adds_tool() {
        let mut p = dto(ModelId::Lite);
        p.web_search = true;
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        let tools = req.tools.unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].tool_type, "web_search");
    }

    #[test]
    fn stream_flag_only_present_when_streaming() {
        let p = dto(ModelId::Lite);
        assert!(build_request(&p, false, &ApiOverrides::default()).unwrap().stream.is_none());
        assert_eq!(build_request(&p, true, &ApiOverrides::default()).unwrap().stream, Some(true));
    }

    #[test]
    fn fixed_fields_are_set() {
        let p = dto(ModelId::Lite);
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        assert_eq!(req.model, "doubao-seedream-5-0-260128");
        assert_eq!(req.prompt, p.prompt);
        assert_eq!(req.response_format, "url");
        assert!(!req.watermark);
        assert_eq!(req.output_format.as_deref(), Some("jpeg"));
        assert!(req.image.is_none());
    }

    #[test]
    fn request_json_skips_none_fields() {
        let p = dto(ModelId::Pro);
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        let v = serde_json::to_value(&req).unwrap();
        let obj = v.as_object().unwrap();
        assert!(!obj.contains_key("image"));
        assert!(!obj.contains_key("sequential_image_generation"));
        assert!(!obj.contains_key("stream"));
        assert!(!obj.contains_key("tools"));
        assert!(obj.contains_key("size"));
        assert!(obj.contains_key("output_format"));
    }

    #[test]
    fn ref_images_become_data_uris() {
        let dir = std::env::temp_dir().join(format!("am_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let jpg = dir.join("a.jpg");
        let png = dir.join("b.png");
        std::fs::write(&jpg, b"\x01\x02\x03").unwrap();
        std::fs::write(&png, b"\x04\x05").unwrap();

        let mut p = dto(ModelId::Pro);
        p.ref_images = vec![
            jpg.to_string_lossy().to_string(),
            png.to_string_lossy().to_string(),
        ];
        let req = build_request(&p, false, &ApiOverrides::default()).unwrap();
        let imgs = req.image.unwrap();
        assert_eq!(imgs.len(), 2);
        assert!(imgs[0].starts_with("data:image/jpeg;base64,"));
        assert!(imgs[1].starts_with("data:image/png;base64,"));
        assert!(imgs[0].ends_with("AQID")); // base64 of 0x01 0x02 0x03

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_ref_image_returns_io_error() {
        let mut p = dto(ModelId::Pro);
        p.ref_images = vec!["D:/nonexistent/path/xyz.jpg".to_string()];
        let err = build_request(&p, false, &ApiOverrides::default()).unwrap_err();
        assert_eq!(err.code(), "IO");
    }

    #[test]
    fn data_uri_normalizes_jpg_extension() {
        let dir = std::env::temp_dir().join(format!("am_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.JPG");
        let mut fh = std::fs::File::create(&f).unwrap();
        fh.write_all(b"abc").unwrap();
        drop(fh);
        let uri = path_to_data_uri(&f.to_string_lossy()).unwrap();
        assert!(uri.starts_with("data:image/jpeg;base64,"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extract_error_parses_ark_error_body() {
        let (code, msg) =
            extract_error(r#"{"error":{"code":"InvalidParameter","message":"bad size"}}"#);
        assert_eq!(code, "InvalidParameter");
        assert_eq!(msg, "bad size");
    }

    #[test]
    fn extract_error_falls_back_to_raw_text() {
        let (code, msg) = extract_error("<html>gateway error</html>");
        assert!(code.is_empty());
        assert!(msg.contains("gateway error"));
    }

    #[test]
    fn map_error_status_classification() {
        assert_eq!(map_api_error(401, "", "").code(), "AUTH_FAILED");
        assert_eq!(map_api_error(403, "", "").code(), "AUTH_FAILED");
        assert_eq!(map_api_error(429, "", "").code(), "RATE_LIMITED");
        assert_eq!(
            map_api_error(400, "SensitiveContent", "x").code(),
            "MODERATION_BLOCKED"
        );
        assert_eq!(
            map_api_error(400, "InvalidParameter", "x").code(),
            "INVALID_PARAM"
        );
        assert_eq!(map_api_error(500, "", "").code(), "UPSTREAM_5XX");
        assert_eq!(map_api_error(503, "", "").code(), "UPSTREAM_5XX");
    }

    #[test]
    fn sse_event_deserialization() {
        let evt: SseEvent = serde_json::from_str(
            r#"{"type":"image_generation.partial_succeeded","image_index":2,"url":"https://x/y.png","size":"2048x2048"}"#,
        )
        .unwrap();
        assert_eq!(evt.event_type, SSE_PARTIAL_SUCCEEDED);
        assert_eq!(evt.image_index, Some(2));
        assert_eq!(evt.url.as_deref(), Some("https://x/y.png"));
        assert_eq!(evt.size.as_deref(), Some("2048x2048"));

        let evt: SseEvent = serde_json::from_str(
            r#"{"type":"image_generation.partial_failed","image_index":1,"error":{"code":"Moderation","message":"blocked"}}"#,
        )
        .unwrap();
        assert_eq!(evt.event_type, SSE_PARTIAL_FAILED);
        let e = evt.error.unwrap();
        assert_eq!(e.code, "Moderation");
    }
}
