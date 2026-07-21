/**
 * 双模型能力表与尺寸常量 —— 前端单一事实源。
 * 数据来源：参考文档/图片生成 API.md
 */
import type { AspectRatio, ModelCaps, ModelId, SizeTier } from "@/types/models";

/** 双模型能力表 */
export const MODEL_CAPS: Record<ModelId, ModelCaps> = {
  "doubao-seedream-5-0-pro": {
    id: "doubao-seedream-5-0-pro",
    label: "Doubao-Seedream-5.0-pro",
    sizeTiers: ["1K", "2K"],
    defaultTier: "2K",
    pixelRange: [921600, 4624220],
    maxRefImages: 10,
    supportsSequential: false,
    supportsStream: false,
    supportsWebSearch: false,
  },
  "doubao-seedream-5-0-lite": {
    id: "doubao-seedream-5-0-lite",
    label: "Doubao-Seedream-5.0-lite",
    sizeTiers: ["2K", "3K", "4K"],
    defaultTier: "2K",
    pixelRange: [3686400, 16777216],
    maxRefImages: 14,
    supportsSequential: true,
    supportsStream: true,
    supportsWebSearch: true,
  },
};

/** 比例列表（宫格顺序：智能在前） */
export const ASPECT_RATIOS: AspectRatio[] = [
  "auto",
  "1:1",
  "3:4",
  "4:3",
  "16:9",
  "9:16",
  "2:3",
  "3:2",
  "21:9",
];

/** 比例显示名 */
export const ASPECT_RATIO_LABELS: Record<AspectRatio, string> = {
  auto: "智能",
  "1:1": "1:1",
  "3:4": "3:4",
  "4:3": "4:3",
  "16:9": "16:9",
  "9:16": "9:16",
  "2:3": "2:3",
  "3:2": "3:2",
  "21:9": "21:9",
};

/**
 * 档位 + 比例 → W×H 映射表（官方参考值）。
 * 来源：API 文档「方式 1 映射参考值」表。
 * pro 的 1K/2K 与 lite 的 2K/3K/4K 分别记录。
 */
export const SIZE_PRESETS: Record<SizeTier, Partial<Record<Exclude<AspectRatio, "auto">, [number, number]>>> = {
  // pro 1K
  "1K": {
    "1:1": [1024, 1024],
    "4:3": [1152, 864],
    "3:4": [864, 1152],
    "16:9": [1424, 800],
    "9:16": [800, 1424],
    "3:2": [1248, 832],
    "2:3": [832, 1248],
    "21:9": [1568, 672],
  },
  // lite 2K（pro 2K 走显式尺寸时前端也复用 lite 2K 映射，档位字符串仍为 2K）
  "2K": {
    "1:1": [2048, 2048],
    "4:3": [2304, 1728],
    "3:4": [1728, 2304],
    "16:9": [2848, 1600],
    "9:16": [1600, 2848],
    "3:2": [2496, 1664],
    "2:3": [1664, 2496],
    "21:9": [3136, 1344],
  },
  // lite 3K
  "3K": {
    "1:1": [3072, 3072],
    "4:3": [3456, 2592],
    "3:4": [2592, 3456],
    "16:9": [4096, 2304],
    "9:16": [2304, 4096],
    "3:2": [3744, 2496],
    "2:3": [2496, 3744],
    "21:9": [4704, 2016],
  },
  // lite 4K
  "4K": {
    "1:1": [4096, 4096],
    "4:3": [4704, 3520],
    "3:4": [3520, 4704],
    "16:9": [5504, 3040],
    "9:16": [3040, 5504],
    "3:2": [4992, 3328],
    "2:3": [3328, 4992],
    "21:9": [6240, 2656],
  },
};

/** 参考图允许的扩展名与大小限制 */
export const REF_IMAGE_EXTENSIONS = [
  "jpeg",
  "jpg",
  "png",
  "webp",
  "bmp",
  "tiff",
  "gif",
  "heic",
  "heif",
];
export const REF_IMAGE_MAX_BYTES = 30 * 1024 * 1024; // 30MB

/** 组图最大张数 */
export const MAX_IMAGES_LIMIT = 15;
