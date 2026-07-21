/**
 * 生成参数即时校验 —— 消费 MODEL_CAPS 单一事实源。
 */
import { MODEL_CAPS, MAX_IMAGES_LIMIT } from "@/constants/models";
import type { GenerateParams } from "@/types/models";
import { validateExplicitSize } from "@/utils/size";

export interface ParamValidation {
  valid: boolean;
  message: string;
}

/**
 * 发送前完整校验。返回首个错误；全部通过时 valid=true。
 */
export function validateGenerateParams(params: GenerateParams): ParamValidation {
  const caps = MODEL_CAPS[params.model];

  // 1. 提示词
  if (!params.prompt.trim()) {
    return { valid: false, message: "请输入提示词" };
  }

  // 2. 参考图张数
  if (params.refImages.length > caps.maxRefImages) {
    return {
      valid: false,
      message: `当前模型最多支持 ${caps.maxRefImages} 张参考图`,
    };
  }

  // 3. 组图能力
  if (params.sequentialMode !== "off" && !caps.supportsSequential) {
    return { valid: false, message: "当前模型不支持组图模式" };
  }

  // 4. 流式能力
  if (params.stream && !caps.supportsStream) {
    return { valid: false, message: "当前模型不支持流式输出" };
  }

  // 5. 联网能力
  if (params.webSearch && !caps.supportsWebSearch) {
    return { valid: false, message: "当前模型不支持联网搜索" };
  }

  // 6. 张数与参考图联动（仅 lite 组图）
  if (params.sequentialMode !== "off") {
    if (params.maxImages < 1 || params.maxImages > MAX_IMAGES_LIMIT) {
      return { valid: false, message: `生成张数需在 1–${MAX_IMAGES_LIMIT} 之间` };
    }
    if (params.refImages.length + params.maxImages > MAX_IMAGES_LIMIT) {
      return {
        valid: false,
        message: `参考图数(${params.refImages.length}) + 生成张数(${params.maxImages}) 不能超过 ${MAX_IMAGES_LIMIT}`,
      };
    }
  }

  // 7. 尺寸：档位与显式尺寸互斥
  if (params.explicitSize) {
    const sizeCheck = validateExplicitSize(
      params.model,
      params.explicitSize.width,
      params.explicitSize.height
    );
    if (!sizeCheck.valid) return sizeCheck;
  }

  return { valid: true, message: "" };
}

/** 新增参考图前的张数校验 */
export function canAddRefImages(
  model: GenerateParams["model"],
  currentCount: number,
  adding: number
): ParamValidation {
  const caps = MODEL_CAPS[model];
  if (currentCount + adding > caps.maxRefImages) {
    return {
      valid: false,
      message: `当前模型最多支持 ${caps.maxRefImages} 张参考图`,
    };
  }
  return { valid: true, message: "" };
}
