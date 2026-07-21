/**
 * 前端核心类型定义，与 Rust 侧 src-tauri/src/models.rs 字段对齐。
 */

// ===== 模型与能力 =====
export type ModelId = "doubao-seedream-5-0-pro" | "doubao-seedream-5-0-lite";

export type SizeTier = "1K" | "2K" | "3K" | "4K";

export type AspectRatio =
  | "auto"
  | "1:1"
  | "3:4"
  | "4:3"
  | "16:9"
  | "9:16"
  | "2:3"
  | "3:2"
  | "21:9";

export interface ModelCaps {
  id: ModelId;
  /** 显示名 */
  label: string;
  /** 可用的分辨率档位 */
  sizeTiers: SizeTier[];
  defaultTier: SizeTier;
  /** 总像素闭区间 */
  pixelRange: [number, number];
  /** 参考图上限 */
  maxRefImages: number;
  /** 组图：仅 lite */
  supportsSequential: boolean;
  /** 流式：仅 lite */
  supportsStream: boolean;
  /** 联网：仅 lite */
  supportsWebSearch: boolean;
}

// ===== 生成参数 =====
export type SequentialMode = "off" | "auto" | "storybook" | "comic";

export type OutputFormat = "jpeg" | "png";

export interface ExplicitSize {
  width: number;
  height: number;
}

export interface GenerateParams {
  model: ModelId;
  prompt: string;
  /** 参考图本地绝对路径数组 */
  refImages: string[];
  /** storybook/comic 在前端拼前缀后按 auto 提交 */
  sequentialMode: SequentialMode;
  /** 档位模式（与 explicitSize 互斥） */
  sizeTier: SizeTier;
  explicitSize: ExplicitSize | null;
  /** 仅用于 UI 与自动映射 */
  aspectRatio: AspectRatio;
  /** 1–15，仅 lite 组图 */
  maxImages: number;
  /** 仅 lite */
  stream: boolean;
  /** 仅 lite */
  webSearch: boolean;
  /** 下载落盘扩展名依据 */
  outputFormat: OutputFormat;
}

// ===== 生成记录（持久化实体）=====
export type ImageStatus = "pending" | "downloading" | "ok" | "failed";

export interface ResultImage {
  /** 记录内唯一 */
  id: string;
  /** 远程 URL（24h 失效） */
  url: string | null;
  /** 落盘绝对路径 */
  localPath: string | null;
  status: ImageStatus;
  favorite: boolean;
  width: number | null;
  height: number | null;
  /** 单图失败原因（partial_failed） */
  error: string | null;
}

export type RecordStatus =
  | "generating"
  | "done"
  | "partial_failed"
  | "failed"
  | "cancelled";

export interface RecordError {
  code: string;
  message: string;
}

export interface GenerationRecord {
  /** UUID */
  id: string;
  /** epoch ms */
  createdAt: number;
  model: ModelId;
  /** 用户原始输入（不含模板前缀） */
  prompt: string;
  /** 实际提交（含故事书/连环画前缀） */
  finalPrompt: string;
  params: GenerateParams;
  /** 参考图本地路径快照 */
  refImages: string[];
  results: ResultImage[];
  /** 全部图下载完成的总耗时 */
  elapsedMs: number | null;
  /** API 返回耗时 */
  apiElapsedMs: number | null;
  /** 下载耗时 */
  downloadElapsedMs: number | null;
  status: RecordStatus;
  error: RecordError | null;
  /** 会话标题 */
  title: string;
  /** 所属会话 ID（同一会话的多条记录共享） */
  sessionId: string;
}

// ===== 设置 =====
export interface AppSettings {
  /** 前端只见标记位，API Key 永不回传 */
  hasApiKey: boolean;
  saveDir: string | null;
  /** lite 流式默认开 */
  defaultStream: boolean;
  defaultFormat: OutputFormat;
  /** 图片生成 API 地址 */
  apiEndpoint: string;
  /** pro 模型 ID */
  modelPro: string;
  /** lite 模型 ID */
  modelLite: string;
}

/** 保存设置的输入（apiKey 为空串表示不修改） */
export interface SaveSettingsInput {
  apiKey: string | null;
  saveDir: string | null;
  defaultStream: boolean;
  defaultFormat: OutputFormat;
  apiEndpoint: string;
  modelPro: string;
  modelLite: string;
}

/** 默认方舟图片生成 API 地址 */
export const DEFAULT_API_ENDPOINT =
  "https://ark.cn-beijing.volces.com/api/v3/images/generations";
/** 默认 pro 模型 ID */
export const DEFAULT_MODEL_PRO = "doubao-seedream-5-0-pro-260628";
/** 默认 lite 模型 ID */
export const DEFAULT_MODEL_LITE = "doubao-seedream-5-0-260128";

// ===== 历史过滤 =====
export interface RecordFilter {
  onlyFavorites: boolean;
  model: ModelId | null;
  /** 日期范围 [起始, 结束] YYYY-MM-DD，null 表示全部 */
  dateRange: [string, string] | null;
  /** 按会话过滤，null 表示全部 */
  sessionId?: string | null;
}

/** 会话聚合摘要（侧边栏列表用） */
export interface SessionSummary {
  sessionId: string;
  title: string;
  prompt: string;
  /** 会话内最新记录时间（epoch ms） */
  latestAt: number;
  /** 会话内记录数 */
  count: number;
  /** 是否有生成中的记录 */
  hasGenerating: boolean;
  /** 最新记录状态 */
  lastStatus: RecordStatus;
}
