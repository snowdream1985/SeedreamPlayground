/**
 * 所有 invoke 封装 —— 组件不直接 invoke，统一走此层。
 */
import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  GenerateParams,
  GenerationRecord,
  RecordFilter,
  SaveSettingsInput,
  SessionSummary,
} from "@/types/models";

// ===== 设置 =====

export async function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

export async function saveSettings(input: SaveSettingsInput): Promise<AppSettings> {
  return invoke<AppSettings>("save_settings", { input });
}

export async function validateApiKey(apiKey: string, endpoint?: string): Promise<boolean> {
  return invoke<boolean>("validate_api_key", { apiKey, endpoint: endpoint ?? null });
}

export async function pickDirectory(): Promise<string | null> {
  return invoke<string | null>("pick_directory");
}

// ===== 生成 =====

/** 非流式生成（pro，或 lite 关闭流式）。返回 request_id，结果通过事件推送。 */
export async function generate(
  params: GenerateParams,
  sessionId?: string
): Promise<string> {
  return invoke<string>("generate", { params, sessionId: sessionId ?? null });
}

/** 流式生成（仅 lite）。返回 request_id，SSE 事件通过 emit 推送。 */
export async function generateStream(
  params: GenerateParams,
  sessionId?: string
): Promise<string> {
  return invoke<string>("generate_stream", { params, sessionId: sessionId ?? null });
}

export async function cancelGenerate(requestId: string): Promise<void> {
  return invoke<void>("cancel_generate", { requestId });
}

// ===== 历史记录 =====

export async function listRecords(
  offset: number,
  limit: number,
  filter: RecordFilter
): Promise<GenerationRecord[]> {
  return invoke<GenerationRecord[]>("list_records", { offset, limit, filter });
}

export async function upsertRecord(record: GenerationRecord): Promise<void> {
  return invoke<void>("upsert_record", { record });
}

export async function deleteRecord(recordId: string): Promise<void> {
  return invoke<void>("delete_record", { recordId });
}

export async function renameRecord(recordId: string, title: string): Promise<void> {
  return invoke<void>("rename_record", { recordId, title });
}

export async function deleteSession(sessionId: string): Promise<void> {
  return invoke<void>("delete_session", { sessionId });
}

export async function listSessions(): Promise<SessionSummary[]> {
  return invoke<SessionSummary[]>("list_sessions");
}

/** 导出会话全部图片到指定目录，返回导出数量 */
export async function exportSessionImages(
  sessionId: string,
  targetDir: string
): Promise<number> {
  return invoke<number>("export_session_images", { sessionId, targetDir });
}

export async function renameSession(sessionId: string, title: string): Promise<void> {
  return invoke<void>("rename_session", { sessionId, title });
}

export async function toggleFavorite(
  recordId: string,
  imageId: string,
  favorite: boolean
): Promise<void> {
  return invoke<void>("toggle_favorite", { recordId, imageId, favorite });
}

// ===== 图片工具 =====

/** 手动重新下载，返回 localPath */
export async function downloadImage(recordId: string, imageId: string): Promise<string> {
  return invoke<string>("download_image", { recordId, imageId });
}

/** 多选参考图（系统文件对话框） */
export async function pickRefImages(): Promise<string[]> {
  return invoke<string[]>("pick_ref_images");
}

/** 打开本地路径（保存目录） */
export async function openPath(path: string): Promise<void> {
  return invoke<void>("open_path", { path });
}

/** 打开外链（提示词指南等） */
export async function openUrl(url: string): Promise<void> {
  return invoke<void>("open_url", { url });
}
