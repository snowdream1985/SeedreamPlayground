/**
 * Tauri 事件 payload 类型，与 Rust 侧 src-tauri/src/events.rs 对齐。
 */
import type { AppSettings, GenerationRecord, RecordError, ResultImage } from "./models";

/** generation://started —— 命令受理后、调 API 前（占位记录入库） */
export interface GenerationStartedPayload {
  requestId: string;
  record: GenerationRecord;
}

/** generation://progress —— SSE partial_succeeded：单图拿到 URL，开始下载 */
export interface GenerationProgressPayload {
  requestId: string;
  recordId: string;
  image: ResultImage;
}

/** generation://image_ready —— 单图下载落盘完成 */
export interface ImageReadyPayload {
  requestId: string;
  recordId: string;
  imageId: string;
  localPath: string;
  width: number | null;
  height: number | null;
}

/** generation://image_failed —— SSE partial_failed 或下载重试耗尽 */
export interface ImageFailedPayload {
  requestId: string;
  recordId: string;
  imageId: string;
  error: string;
}

/** generation://completed —— 全部完成，携带完整 Record 为最终事实源 */
export interface GenerationCompletedPayload {
  requestId: string;
  record: GenerationRecord;
}

/** generation://failed —— API 层失败 */
export interface GenerationFailedPayload {
  requestId: string;
  recordId: string;
  error: RecordError;
}

/** generation://cancelled —— 用户取消成功 */
export interface GenerationCancelledPayload {
  requestId: string;
  recordId: string;
}

/** settings://changed —— 设置保存成功后广播 */
export type SettingsChangedPayload = AppSettings;
