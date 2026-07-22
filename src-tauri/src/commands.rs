//! Tauri 命令层（薄）：参数兜底校验 → 服务层 → 事件推送。
//! 生成类命令立即返回 request_id，实际工作在 tokio 后台任务中完成。

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use tauri::{AppHandle, State};
use tokio::task::AbortHandle;

use crate::ark_api::{self, ApiOverrides, ArkStreamEvent};
use crate::downloader;
use crate::error::AppError;
use crate::events;
use crate::history::SharedHistory;
use crate::models::{
    AppSettingsDto, ErrorPayload, GenerateParamsDto, GenerationRecord, ImageStatus,
    RecordFilterDto, RecordStatus, ResultImage, SaveSettingsInput,
};
use crate::settings::SharedSettings;

/// 任务表：request_id → AbortHandle，用于取消生成
pub type SharedTasks = Arc<Mutex<HashMap<String, AbortHandle>>>;

/// 全局应用状态
pub struct AppState {
    pub http: reqwest::Client,
    pub settings: SharedSettings,
    pub history: SharedHistory,
    pub tasks: SharedTasks,
}

impl AppState {
    pub fn new(settings: SharedSettings, history: SharedHistory) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("SeedreamPlayground/0.1")
            .connect_timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client build failed");
        Self {
            http,
            settings,
            history,
            tasks: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

// ===== 参数兜底校验 =====

fn validate_params(params: &GenerateParamsDto) -> Result<(), AppError> {
    if params.prompt.trim().is_empty() {
        return Err(AppError::InvalidParam("提示词不能为空".into()));
    }
    if params.ref_images.len() > params.model.max_ref_images() {
        return Err(AppError::InvalidParam(format!(
            "当前模型最多支持 {} 张参考图",
            params.model.max_ref_images()
        )));
    }
    if !params.model.supports_sequential() && params.sequential_mode != crate::models::SequentialMode::Off {
        return Err(AppError::InvalidParam("当前模型不支持组图模式".into()));
    }
    if !params.model.supports_stream() && params.stream {
        return Err(AppError::InvalidParam("当前模型不支持流式输出".into()));
    }
    if !params.model.supports_web_search() && params.web_search {
        return Err(AppError::InvalidParam("当前模型不支持联网搜索".into()));
    }
    if let Some(es) = &params.explicit_size {
        let pixels = es.width as u64 * es.height as u64;
        let (min_p, max_p) = params.model.pixel_range();
        if pixels < min_p || pixels > max_p {
            return Err(AppError::InvalidParam(format!(
                "总像素 {} 超出范围 [{}, {}]",
                pixels, min_p, max_p
            )));
        }
        let ratio = es.width as f64 / es.height as f64;
        if !(1.0 / 16.0..=16.0).contains(&ratio) {
            return Err(AppError::InvalidParam(format!(
                "宽高比 {:.2} 超出范围 [1/16, 16]",
                ratio
            )));
        }
    }
    Ok(())
}

fn require_config(state: &AppState) -> Result<(String, String), AppError> {
    let settings = state.settings.get();
    let api_key = settings.api_key.trim().to_string();
    if api_key.is_empty() {
        return Err(AppError::InvalidParam(
            "尚未配置 API Key，请先到设置页填写".into(),
        ));
    }
    let save_dir = settings
        .save_dir
        .clone()
        .filter(|d| !d.trim().is_empty())
        .ok_or_else(|| AppError::InvalidParam("尚未选择图片保存目录，请先到设置页选择".into()))?;
    Ok((api_key, save_dir))
}

/// 从当前设置构造 API 覆盖配置（endpoint + 模型 ID）
fn current_overrides(state: &AppState) -> ApiOverrides {
    let s = state.settings.get();
    let ov = ApiOverrides {
        endpoint: Some(s.api_endpoint),
        model_pro: Some(s.model_pro),
        model_lite: Some(s.model_lite),
    };
    log::info!(
        "[config] endpoint={} model_pro={} model_lite={}",
        ov.endpoint(),
        ov.model_name(crate::models::ModelId::Pro),
        ov.model_name(crate::models::ModelId::Lite),
    );
    ov
}

/// 构造占位记录（status=generating）
fn build_placeholder_record(
    request_id: &str,
    params: &GenerateParamsDto,
    session_id: &str,
) -> GenerationRecord {
    // 预估结果占位：pro 固定 1 张；lite 组图按 maxImages、否则 1 张
    let expected: u32 = if params.model.supports_sequential()
        && params.sequential_mode != crate::models::SequentialMode::Off
    {
        params.max_images.clamp(1, 15)
    } else {
        1
    };
    let results = (1..=expected)
        .map(|i| ResultImage::pending(format!("img-{}", i)))
        .collect();
    let title = params.prompt.chars().take(20).collect::<String>();
    GenerationRecord {
        id: request_id.to_string(),
        created_at: chrono::Utc::now().timestamp_millis(),
        model: params.model,
        prompt: params.prompt.clone(),
        final_prompt: params.prompt.clone(),
        params: params.clone(),
        ref_images: params.ref_images.clone(),
        results,
        elapsed_ms: None,
        api_elapsed_ms: None,
        download_elapsed_ms: None,
        status: RecordStatus::Generating,
        error: None,
        title,
        session_id: session_id.to_string(),
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

// ===== 设置命令 =====

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettingsDto, AppError> {
    Ok(state.settings.dto())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SaveSettingsInput,
) -> Result<AppSettingsDto, AppError> {
    let dto = state.settings.apply(input)?;
    events::emit_all(&app, events::EVT_SETTINGS_CHANGED, dto.clone());
    Ok(dto)
}

#[tauri::command]
pub async fn validate_api_key(
    state: State<'_, AppState>,
    api_key: String,
    endpoint: Option<String>,
) -> Result<bool, AppError> {
    let mut overrides = current_overrides(&state);
    if let Some(e) = endpoint.filter(|e| !e.trim().is_empty()) {
        overrides.endpoint = Some(e);
    }
    ark_api::validate_api_key(&state.http, api_key.trim(), &overrides).await
}

#[tauri::command]
pub async fn pick_directory(_app: AppHandle) -> Result<Option<String>, AppError> {
    let dir = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择图片保存目录")
            .pick_folder()
    })
    .await
    .map_err(|e| AppError::Unknown(format!("目录选择器错误: {}", e)))?;
    Ok(dir.map(|p| p.to_string_lossy().to_string()))
}

// ===== 生成命令 =====

/// 非流式生成（pro，或 lite 关闭流式）
#[tauri::command]
pub async fn generate(
    app: AppHandle,
    state: State<'_, AppState>,
    params: GenerateParamsDto,
    session_id: Option<String>,
) -> Result<String, AppError> {
    validate_params(&params)?;
    let (api_key, save_dir) = require_config(&state)?;
    let overrides = current_overrides(&state);

    let request_id = uuid::Uuid::new_v4().to_string();
    // 未指定会话时新建会话（session_id = request_id）
    let session_id = session_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| request_id.clone());
    let record = build_placeholder_record(&request_id, &params, &session_id);
    state.history.upsert(record.clone());
    events::emit_all(
        &app,
        events::EVT_GENERATION_STARTED,
        serde_json::json!({ "requestId": request_id, "record": record }),
    );

    let app2 = app.clone();
    let http = state.http.clone();
    let history = state.history.clone();
    let tasks = state.tasks.clone();
    let rid = request_id.clone();
    let handle = tauri::async_runtime::spawn(async move {
        run_non_stream(app2, http, history, tasks, rid, api_key, save_dir, params, overrides).await;
    });
    // tauri JoinHandle.inner() → tokio JoinHandle.abort_handle()
    state
        .tasks
        .lock()
        .insert(request_id.clone(), handle.inner().abort_handle());
    Ok(request_id)
}

async fn run_non_stream(
    app: AppHandle,
    http: reqwest::Client,
    history: SharedHistory,
    tasks: Arc<Mutex<HashMap<String, AbortHandle>>>,
    request_id: String,
    api_key: String,
    save_dir: String,
    params: GenerateParamsDto,
    overrides: ApiOverrides,
) {
    let started_at = now_ms();
    let result = ark_api::generate(&http, &api_key, &params, &overrides).await;
    let api_elapsed = now_ms() - started_at;

    match result {
        Ok(data_list) => {
            let mut record = history.get(&request_id).unwrap_or_else(|| {
                build_placeholder_record(&request_id, &params, &request_id)
            });
            record.api_elapsed_ms = Some(api_elapsed);
            record.results.clear();

            let download_start = now_ms();
            let mut any_failed = false;
            let mut seq: u32 = 0;
            for item in data_list {
                seq += 1;
                let image_id = format!("img-{}", seq);
                match item {
                    crate::models::ArkImageData {
                        url: Some(url),
                        size,
                        ..
                    } => {
                        let (w, h) = parse_size(&size);
                        let mut img = ResultImage {
                            id: image_id.clone(),
                            url: Some(url.clone()),
                            local_path: None,
                            status: ImageStatus::Downloading,
                            favorite: false,
                            width: w,
                            height: h,
                            error: None,
                        };
                        // 通知前端：拿到 URL，开始下载
                        record.results.push(img.clone());
                        events::emit_all(
                            &app,
                            events::EVT_GENERATION_PROGRESS,
                            serde_json::json!({
                                "requestId": request_id,
                                "recordId": record.id,
                                "image": img,
                            }),
                        );
                        // 立即下载落盘
                        match downloader::download_image(
                            &http,
                            &url,
                            &save_dir,
                            seq,
                            params.output_format,
                        )
                        .await
                        {
                            Ok(dl) => {
                                img.local_path = Some(dl.local_path.clone());
                                img.status = ImageStatus::Ok;
                                if let Some(slot) =
                                    record.results.iter_mut().find(|r| r.id == image_id)
                                {
                                    *slot = img.clone();
                                }
                                events::emit_all(
                                    &app,
                                    events::EVT_GENERATION_IMAGE_READY,
                                    serde_json::json!({
                                        "requestId": request_id,
                                        "recordId": record.id,
                                        "imageId": image_id,
                                        "localPath": dl.local_path,
                                        "width": w,
                                        "height": h,
                                    }),
                                );
                            }
                            Err(e) => {
                                any_failed = true;
                                img.status = ImageStatus::Failed;
                                img.error = Some(e.to_string());
                                if let Some(slot) =
                                    record.results.iter_mut().find(|r| r.id == image_id)
                                {
                                    *slot = img.clone();
                                }
                                events::emit_all(
                                    &app,
                                    events::EVT_GENERATION_IMAGE_FAILED,
                                    serde_json::json!({
                                        "requestId": request_id,
                                        "recordId": record.id,
                                        "imageId": image_id,
                                        "error": e.to_string(),
                                    }),
                                );
                            }
                        }
                    }
                    crate::models::ArkImageData {
                        error: Some(err), ..
                    } => {
                        // 单图失败（审核等），不影响其他图
                        any_failed = true;
                        let mut img = ResultImage::pending(image_id.clone());
                        img.status = ImageStatus::Failed;
                        img.error = Some(if err.message.is_empty() {
                            err.code.clone()
                        } else {
                            err.message.clone()
                        });
                        record.results.push(img);
                        events::emit_all(
                            &app,
                            events::EVT_GENERATION_IMAGE_FAILED,
                            serde_json::json!({
                                "requestId": request_id,
                                "recordId": record.id,
                                "imageId": image_id,
                                "error": format!("{}: {}", err.code, err.message),
                            }),
                        );
                    }
                    _ => {
                        // 无 URL 也无错误 —— 视为失败
                        any_failed = true;
                        let mut img = ResultImage::pending(image_id.clone());
                        img.status = ImageStatus::Failed;
                        img.error = Some("上游未返回图片 URL".to_string());
                        record.results.push(img);
                    }
                }
            }

            let total = now_ms() - started_at;
            record.download_elapsed_ms = Some(now_ms() - download_start);
            record.elapsed_ms = Some(total);
            record.status = if record.results.is_empty()
                || record.results.iter().all(|r| r.status == ImageStatus::Failed)
            {
                RecordStatus::Failed
            } else if any_failed
                || record.results.iter().any(|r| r.status == ImageStatus::Failed)
            {
                RecordStatus::PartialFailed
            } else {
                RecordStatus::Done
            };
            if record.status == RecordStatus::Failed && record.error.is_none() {
                record.error = Some(ErrorPayload {
                    code: "UNKNOWN".into(),
                    message: "未生成任何图片".into(),
                });
            }
            history.upsert(record.clone());
            events::emit_all(
                &app,
                events::EVT_GENERATION_COMPLETED,
                serde_json::json!({ "requestId": request_id, "record": record }),
            );
        }
        Err(e) => {
            emit_failure(&app, &history, &request_id, &params, e, api_elapsed);
        }
    }
    tasks.lock().remove(&request_id);
}

/// 流式生成（仅 lite）
#[tauri::command]
pub async fn generate_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    params: GenerateParamsDto,
    session_id: Option<String>,
) -> Result<String, AppError> {
    validate_params(&params)?;
    if !params.model.supports_stream() {
        return Err(AppError::InvalidParam("当前模型不支持流式输出".into()));
    }
    let (api_key, save_dir) = require_config(&state)?;
    let overrides = current_overrides(&state);

    let request_id = uuid::Uuid::new_v4().to_string();
    // 未指定会话时新建会话（session_id = request_id）
    let session_id = session_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| request_id.clone());
    let record = build_placeholder_record(&request_id, &params, &session_id);
    state.history.upsert(record.clone());
    events::emit_all(
        &app,
        events::EVT_GENERATION_STARTED,
        serde_json::json!({ "requestId": request_id, "record": record }),
    );

    let app2 = app.clone();
    let http = state.http.clone();
    let history = state.history.clone();
    let tasks = state.tasks.clone();
    let rid = request_id.clone();
    let handle = tauri::async_runtime::spawn(async move {
        run_stream(app2, http, history, tasks, rid, api_key, save_dir, params, overrides).await;
    });
    state
        .tasks
        .lock()
        .insert(request_id.clone(), handle.inner().abort_handle());
    Ok(request_id)
}

async fn run_stream(
    app: AppHandle,
    http: reqwest::Client,
    history: SharedHistory,
    tasks: Arc<Mutex<HashMap<String, AbortHandle>>>,
    request_id: String,
    api_key: String,
    save_dir: String,
    params: GenerateParamsDto,
    overrides: ApiOverrides,
) {
    use tokio::sync::mpsc;

    let started_at = now_ms();
    // SSE 事件经 channel 转发到本任务逐条处理（下载串行 await，事件不积压）
    let (tx, mut rx) = mpsc::unbounded_channel::<ArkStreamEvent>();

    let http_api = http.clone();
    let params_api = params.clone();
    let api_handle = tauri::async_runtime::spawn(async move {
        ark_api::generate_stream(&http_api, &api_key, &params_api, &overrides, move |evt| {
            let _ = tx.send(evt);
        })
        .await
    });

    // 边收边处理：拿到 URL 立即下载（时序约束 §4.3「下载即触发」）
    let mut download_ms: i64 = 0;
    let mut seen_completed = false;
    while let Some(evt) = rx.recv().await {
        process_stream_event(
            &app,
            &http,
            &history,
            &request_id,
            &save_dir,
            &params,
            evt,
            &mut download_ms,
            &mut seen_completed,
        )
        .await;
    }
    let api_elapsed = now_ms() - started_at;

    match api_handle.await {
        Ok(Ok(())) => {
            finalize_stream_record(
                &app,
                &history,
                &request_id,
                started_at,
                api_elapsed,
                download_ms,
            );
        }
        Ok(Err(e)) => {
            emit_failure(&app, &history, &request_id, &params, e, api_elapsed);
        }
        Err(e) => {
            emit_failure(
                &app,
                &history,
                &request_id,
                &params,
                AppError::Unknown(format!("流式任务异常: {}", e)),
                api_elapsed,
            );
        }
    }
    tasks.lock().remove(&request_id);
}

async fn process_stream_event(
    app: &AppHandle,
    http: &reqwest::Client,
    history: &SharedHistory,
    request_id: &str,
    save_dir: &str,
    params: &GenerateParamsDto,
    evt: ArkStreamEvent,
    download_ms: &mut i64,
    _seen_completed: &mut bool,
) {
    match evt {
        ArkStreamEvent::PartialSucceeded { index, url, size } => {
            let seq = index + 1; // API 从 0 开始，落盘序号从 1 开始
            let image_id = format!("img-{}", seq);
            let (w, h) = parse_size(&size);
            let mut img = ResultImage {
                id: image_id.clone(),
                url: Some(url.clone()),
                local_path: None,
                status: ImageStatus::Downloading,
                favorite: false,
                width: w,
                height: h,
                error: None,
            };
            // 更新历史（占位 → downloading）并通知前端
            {
                let mut rec = history
                    .get(request_id)
                    .unwrap_or_else(|| build_placeholder_record(request_id, params, request_id));
                upsert_image(&mut rec, img.clone());
                history.upsert(rec);
            }
            events::emit_all(
                app,
                events::EVT_GENERATION_PROGRESS,
                serde_json::json!({
                    "requestId": request_id,
                    "recordId": request_id,
                    "image": img,
                }),
            );
            // 拿到 URL 立即下载
            let dl_start = now_ms();
            match downloader::download_image(http, &url, save_dir, seq, params.output_format).await {
                Ok(dl) => {
                    *download_ms += now_ms() - dl_start;
                    img.local_path = Some(dl.local_path.clone());
                    img.status = ImageStatus::Ok;
                    {
                        let mut rec = history
                            .get(request_id)
                            .unwrap_or_else(|| build_placeholder_record(request_id, params, request_id));
                        upsert_image(&mut rec, img.clone());
                        history.upsert(rec);
                    }
                    events::emit_all(
                        app,
                        events::EVT_GENERATION_IMAGE_READY,
                        serde_json::json!({
                            "requestId": request_id,
                            "recordId": request_id,
                            "imageId": image_id,
                            "localPath": dl.local_path,
                            "width": w,
                            "height": h,
                        }),
                    );
                }
                Err(e) => {
                    *download_ms += now_ms() - dl_start;
                    img.status = ImageStatus::Failed;
                    img.error = Some(e.to_string());
                    {
                        let mut rec = history
                            .get(request_id)
                            .unwrap_or_else(|| build_placeholder_record(request_id, params, request_id));
                        upsert_image(&mut rec, img.clone());
                        history.upsert(rec);
                    }
                    events::emit_all(
                        app,
                        events::EVT_GENERATION_IMAGE_FAILED,
                        serde_json::json!({
                            "requestId": request_id,
                            "recordId": request_id,
                            "imageId": image_id,
                            "error": e.to_string(),
                        }),
                    );
                }
            }
        }
        ArkStreamEvent::PartialFailed { index, code, message } => {
            let image_id = format!("img-{}", index + 1);
            let err_text = if message.is_empty() { code.clone() } else { message.clone() };
            let mut img = ResultImage::pending(image_id.clone());
            img.status = ImageStatus::Failed;
            img.error = Some(err_text.clone());
            {
                let mut rec = history
                    .get(request_id)
                    .unwrap_or_else(|| build_placeholder_record(request_id, params, request_id));
                upsert_image(&mut rec, img);
                history.upsert(rec);
            }
            events::emit_all(
                app,
                events::EVT_GENERATION_IMAGE_FAILED,
                serde_json::json!({
                    "requestId": request_id,
                    "recordId": request_id,
                    "imageId": image_id,
                    "error": format!("{}: {}", code, message),
                }),
            );
        }
        ArkStreamEvent::Completed => {
            *_seen_completed = true;
        }
    }
}

fn finalize_stream_record(
    app: &AppHandle,
    history: &SharedHistory,
    request_id: &str,
    started_at: i64,
    api_elapsed: i64,
    download_ms: i64,
) {
    if let Some(mut rec) = history.get(request_id) {
        rec.api_elapsed_ms = Some(api_elapsed);
        rec.download_elapsed_ms = Some(download_ms);
        rec.elapsed_ms = Some(now_ms() - started_at);
        // 清理未被实际事件填充的占位图（实际生成数可能少于预估值）
        rec.results
            .retain(|r| r.status != ImageStatus::Pending && r.status != ImageStatus::Downloading);
        rec.status = if rec.results.is_empty()
            || rec.results.iter().all(|r| r.status == ImageStatus::Failed)
        {
            RecordStatus::Failed
        } else if rec.results.iter().any(|r| r.status == ImageStatus::Failed) {
            RecordStatus::PartialFailed
        } else {
            RecordStatus::Done
        };
        if rec.status == RecordStatus::Failed && rec.error.is_none() {
            rec.error = Some(ErrorPayload {
                code: "UNKNOWN".into(),
                message: "未生成任何图片".into(),
            });
        }
        history.upsert(rec.clone());
        events::emit_all(
            app,
            events::EVT_GENERATION_COMPLETED,
            serde_json::json!({ "requestId": request_id, "record": rec }),
        );
    }
}

/// 记录内图片 upsert：按 id 替换或追加，并按序号排序保证稳定展示
fn upsert_image(record: &mut GenerationRecord, img: ResultImage) {
    if let Some(slot) = record.results.iter_mut().find(|r| r.id == img.id) {
        *slot = img;
    } else {
        record.results.push(img);
    }
    record.results.sort_by(|a, b| a.id.cmp(&b.id));
}

fn emit_failure(
    app: &AppHandle,
    history: &SharedHistory,
    request_id: &str,
    params: &GenerateParamsDto,
    err: AppError,
    api_elapsed: i64,
) {
    let body = err.body();
    let mut rec = history
        .get(request_id)
        .unwrap_or_else(|| build_placeholder_record(request_id, params, request_id));
    rec.status = RecordStatus::Failed;
    rec.error = Some(body.clone());
    rec.api_elapsed_ms = Some(api_elapsed);
    rec.results.retain(|r| r.status == ImageStatus::Ok);
    history.upsert(rec);
    events::emit_all(
        app,
        events::EVT_GENERATION_FAILED,
        serde_json::json!({
            "requestId": request_id,
            "recordId": request_id,
            "error": body,
        }),
    );
}

/// 解析 "2048x2048" / "2048×2048" 尺寸字符串
fn parse_size(size: &Option<String>) -> (Option<u32>, Option<u32>) {
    if let Some(s) = size {
        let normalized = s.replace('×', "x");
        let mut parts = normalized.split('x');
        if let (Some(w), Some(h)) = (parts.next(), parts.next()) {
            if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                return (Some(w), Some(h));
            }
        }
    }
    (None, None)
}

/// 取消进行中的生成
#[tauri::command]
pub async fn cancel_generate(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
) -> Result<(), AppError> {
    let handle = state.tasks.lock().remove(&request_id);
    if let Some(h) = handle {
        h.abort();
    }
    // 无论任务是否还存在，都更新记录状态并广播（幂等）
    if let Some(mut rec) = state.history.get(&request_id) {
        if rec.status == RecordStatus::Generating {
            rec.status = RecordStatus::Cancelled;
            rec.results.retain(|r| r.status == ImageStatus::Ok || r.status == ImageStatus::Failed);
            state.history.upsert(rec);
        }
    }
    events::emit_all(
        &app,
        events::EVT_GENERATION_CANCELLED,
        serde_json::json!({ "requestId": request_id, "recordId": request_id }),
    );
    Ok(())
}

// ===== 历史记录命令 =====

#[tauri::command]
pub async fn list_records(
    state: State<'_, AppState>,
    offset: usize,
    limit: usize,
    filter: RecordFilterDto,
) -> Result<Vec<GenerationRecord>, AppError> {
    Ok(state.history.list(offset, limit, &filter))
}

#[tauri::command]
pub async fn upsert_record(
    state: State<'_, AppState>,
    record: GenerationRecord,
) -> Result<(), AppError> {
    state.history.upsert(record);
    Ok(())
}

#[tauri::command]
pub async fn delete_record(
    state: State<'_, AppState>,
    record_id: String,
) -> Result<(), AppError> {
    // 仅移除 JSON 记录，不删除本地图片文件
    state.history.delete(&record_id);
    Ok(())
}

/// 导出会话全部图片到指定目录，返回导出数量
#[tauri::command]
pub async fn export_session_images(
    state: State<'_, AppState>,
    session_id: String,
    target_dir: String,
) -> Result<usize, AppError> {
    let records = state.history.list(0, usize::MAX, &RecordFilterDto::default());
    let dest = std::path::Path::new(&target_dir);
    if !dest.is_dir() {
        return Err(AppError::InvalidParam("目标目录不存在".into()));
    }
    let mut count = 0usize;
    for rec in records.iter().filter(|r| r.session_id == session_id) {
        for (i, img) in rec
            .results
            .iter()
            .filter(|i| i.status == ImageStatus::Ok)
            .enumerate()
        {
            let Some(local) = &img.local_path else { continue };
            let src = std::path::Path::new(local);
            if !src.exists() {
                continue;
            }
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("jpg");
            // 文件名：标题_时间戳_序号.扩展名（清理非法字符）
            let safe_title: String = rec
                .title
                .chars()
                .take(16)
                .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
                .collect();
            let name = format!("{}_{}_{}.{}", safe_title, rec.created_at, i + 1, ext);
            std::fs::copy(src, dest.join(name))
                .map_err(|e| AppError::Io(e.to_string()))?;
            count += 1;
        }
    }
    Ok(count)
}

/// 会话聚合列表（侧边栏用）
#[tauri::command]
pub async fn list_sessions(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::SessionSummary>, AppError> {
    Ok(state.history.list_sessions())
}

#[tauri::command]
pub async fn delete_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), AppError> {
    // 删除会话下全部记录，不删除本地图片文件
    state.history.delete_by_session(&session_id);
    Ok(())
}

#[tauri::command]
pub async fn rename_session(
    state: State<'_, AppState>,
    session_id: String,
    title: String,
) -> Result<(), AppError> {
    let n = state.history.rename_by_session(&session_id, &title);
    if n == 0 {
        return Err(AppError::InvalidParam("会话不存在".into()));
    }
    Ok(())
}

#[tauri::command]
pub async fn rename_record(
    state: State<'_, AppState>,
    record_id: String,
    title: String,
) -> Result<(), AppError> {
    let ok = state.history.rename(&record_id, &title);
    if !ok {
        return Err(AppError::InvalidParam("记录不存在".into()));
    }
    Ok(())
}

#[tauri::command]
pub async fn toggle_favorite(
    state: State<'_, AppState>,
    record_id: String,
    image_id: String,
    favorite: bool,
) -> Result<(), AppError> {
    let ok = state.history.toggle_favorite(&record_id, &image_id, favorite);
    if !ok {
        return Err(AppError::InvalidParam("记录或图片不存在".into()));
    }
    Ok(())
}

// ===== 图片工具命令 =====

/// 手动重新下载单图，返回 localPath
#[tauri::command]
pub async fn download_image(
    state: State<'_, AppState>,
    record_id: String,
    image_id: String,
) -> Result<String, AppError> {
    let settings = state.settings.get();
    let save_dir = settings
        .save_dir
        .clone()
        .filter(|d| !d.trim().is_empty())
        .ok_or_else(|| AppError::InvalidParam("尚未选择图片保存目录".into()))?;

    let rec = state
        .history
        .get(&record_id)
        .ok_or_else(|| AppError::InvalidParam("记录不存在".into()))?;
    let idx = rec
        .results
        .iter()
        .position(|i| i.id == image_id)
        .ok_or_else(|| AppError::InvalidParam("图片不存在".into()))?;
    let img = &rec.results[idx];
    let url = img
        .url
        .clone()
        .ok_or_else(|| AppError::InvalidParam("该图片没有可下载的远程地址".into()))?;

    let seq = (idx + 1) as u32;
    let dl = downloader::download_image(&state.http, &url, &save_dir, seq, rec.params.output_format).await?;

    // 回写记录
    if let Some(mut rec2) = state.history.get(&record_id) {
        if let Some(slot) = rec2.results.iter_mut().find(|i| i.id == image_id) {
            slot.local_path = Some(dl.local_path.clone());
            slot.status = ImageStatus::Ok;
            slot.error = None;
        }
        state.history.upsert(rec2);
    }
    Ok(dl.local_path)
}

/// 多选参考图（系统文件对话框）
#[tauri::command]
pub async fn pick_ref_images(_app: AppHandle) -> Result<Vec<String>, AppError> {
    let files = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择参考图")
            .add_filter(
                "图片",
                &["jpeg", "jpg", "png", "webp", "bmp", "tiff", "gif", "heic", "heif"],
            )
            .pick_files()
    })
    .await
    .map_err(|e| AppError::Unknown(format!("文件选择器错误: {}", e)))?;
    Ok(files
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect())
}

/// 打开保存目录
#[tauri::command]
pub async fn open_path(_state: State<'_, AppState>, path: String) -> Result<(), AppError> {
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| AppError::Io(e.to_string()))
}

/// 打开外链（提示词指南）
#[tauri::command]
pub async fn open_url(url: String) -> Result<(), AppError> {
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| AppError::Unknown(e.to_string()))
}
