/**
 * 比例→尺寸映射、像素与宽高比校验数学函数。
 * 校验规则：pro 总像素 ∈ [921600, 4624220]；lite ∈ [3686400, 16777216]；宽高比 ∈ [1/16, 16]。
 */
import { MODEL_CAPS, SIZE_PRESETS } from "@/constants/models";
import type { AspectRatio, ModelId, SizeTier } from "@/types/models";

export interface SizeResult {
  width: number;
  height: number;
}

/** 档位 + 比例 → W×H。比例 auto 时返回 null（由模型自行决定）。 */
export function mapTierRatioToSize(
  tier: SizeTier,
  ratio: AspectRatio
): SizeResult | null {
  if (ratio === "auto") return null;
  const preset = SIZE_PRESETS[tier]?.[ratio];
  if (!preset) return null;
  return { width: preset[0], height: preset[1] };
}

export interface SizeValidation {
  valid: boolean;
  /** 错误信息（中文），valid 时为空串 */
  message: string;
}

/** 校验显式 W×H 是否满足模型的总像素与宽高比约束 */
export function validateExplicitSize(
  model: ModelId,
  width: number,
  height: number
): SizeValidation {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    return { valid: false, message: "请输入有效的宽与高（正整数）" };
  }
  const caps = MODEL_CAPS[model];
  const pixels = width * height;
  const [minP, maxP] = caps.pixelRange;
  if (pixels < minP || pixels > maxP) {
    return {
      valid: false,
      message: `总像素 ${pixels.toLocaleString()} 超出范围 [${minP.toLocaleString()}, ${maxP.toLocaleString()}]`,
    };
  }
  const ratio = width / height;
  if (ratio < 1 / 16 || ratio > 16) {
    return {
      valid: false,
      message: `宽高比 ${ratio.toFixed(2)} 超出范围 [1/16, 16]`,
    };
  }
  return { valid: true, message: "" };
}

/** 解析 "2048x2048" 形式的尺寸字符串（API 返回），失败返回 null */
export function parseSizeString(size: string | null | undefined): SizeResult | null {
  if (!size) return null;
  // API 文档示例中存在 "2048×2048"（全角乘号），两种都兼容
  const m = size.match(/^(\d+)\s*[x×]\s*(\d+)$/);
  if (!m) return null;
  return { width: parseInt(m[1], 10), height: parseInt(m[2], 10) };
}
