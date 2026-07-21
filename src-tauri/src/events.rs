//! 事件名常量与 emit 辅助函数 —— 与前端 src/constants/storage.ts 硬对齐。

use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub const EVT_GENERATION_STARTED: &str = "generation://started";
pub const EVT_GENERATION_PROGRESS: &str = "generation://progress";
pub const EVT_GENERATION_IMAGE_READY: &str = "generation://image_ready";
pub const EVT_GENERATION_IMAGE_FAILED: &str = "generation://image_failed";
pub const EVT_GENERATION_COMPLETED: &str = "generation://completed";
pub const EVT_GENERATION_FAILED: &str = "generation://failed";
pub const EVT_GENERATION_CANCELLED: &str = "generation://cancelled";
pub const EVT_SETTINGS_CHANGED: &str = "settings://changed";

/// 向所有窗口广播事件；失败仅记录日志（窗口可能尚未就绪）。
pub fn emit_all<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    if let Err(e) = app.emit(event, payload) {
        log::warn!("emit {} failed: {}", event, e);
    }
}
