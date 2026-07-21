/**
 * 事件名与本地存储常量，与 Rust 侧 src-tauri/src/events.rs 硬对齐。
 * 事件命名格式：domain://action
 */

export const EVT_GENERATION_STARTED = "generation://started";
export const EVT_GENERATION_PROGRESS = "generation://progress";
export const EVT_GENERATION_IMAGE_READY = "generation://image_ready";
export const EVT_GENERATION_IMAGE_FAILED = "generation://image_failed";
export const EVT_GENERATION_COMPLETED = "generation://completed";
export const EVT_GENERATION_FAILED = "generation://failed";
export const EVT_GENERATION_CANCELLED = "generation://cancelled";
export const EVT_SETTINGS_CHANGED = "settings://changed";

/** localStorage keys（仅存 UI 偏好，不含敏感信息） */
export const LS_LAST_MODEL = "am:lastModel";
export const LS_EXAMPLES_COLLAPSED = "am:examplesCollapsed";
export const LS_DRAFTS = "am:drafts";
export const LS_DARK_MODE = "am:darkMode";
export const LS_PROMPT_TEMPLATES = "am:promptTemplates";
