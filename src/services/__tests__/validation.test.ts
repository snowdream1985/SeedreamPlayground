/**
 * validation.ts 单元测试：发送前参数校验（PRD 校验规则）。
 */
import { describe, it, expect } from "vitest";
import { validateGenerateParams, canAddRefImages } from "@/services/validation";
import { MAX_IMAGES_LIMIT } from "@/constants/models";
import type { GenerateParams } from "@/types/models";

/** 构造合法基准参数（lite 组图模式） */
function baseParams(overrides: Partial<GenerateParams> = {}): GenerateParams {
  return {
    model: "doubao-seedream-5-0-lite",
    prompt: "一只在月光下奔跑的狐狸",
    refImages: [],
    sequentialMode: "off",
    sizeTier: "2K",
    explicitSize: null,
    aspectRatio: "auto",
    maxImages: 1,
    stream: false,
    webSearch: false,
    outputFormat: "jpeg",
    ...overrides,
  };
}

describe("validateGenerateParams - 提示词", () => {
  it("空提示词 / 纯空白被拒绝", () => {
    expect(validateGenerateParams(baseParams({ prompt: "" })).valid).toBe(false);
    expect(validateGenerateParams(baseParams({ prompt: "   \n\t " })).valid).toBe(false);
  });

  it("正常提示词通过", () => {
    expect(validateGenerateParams(baseParams()).valid).toBe(true);
  });
});

describe("validateGenerateParams - 参考图上限", () => {
  it("pro 最多 10 张", () => {
    const ten = Array.from({ length: 10 }, (_, i) => `/img/${i}.png`);
    const eleven = [...ten, "/img/10.png"];
    expect(
      validateGenerateParams(baseParams({ model: "doubao-seedream-5-0-pro", refImages: ten })).valid
    ).toBe(true);
    const r = validateGenerateParams(
      baseParams({ model: "doubao-seedream-5-0-pro", refImages: eleven })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("10");
  });

  it("lite 最多 14 张", () => {
    const fourteen = Array.from({ length: 14 }, (_, i) => `/img/${i}.png`);
    const fifteen = [...fourteen, "/img/14.png"];
    expect(validateGenerateParams(baseParams({ refImages: fourteen })).valid).toBe(true);
    expect(validateGenerateParams(baseParams({ refImages: fifteen })).valid).toBe(false);
  });
});

describe("validateGenerateParams - 模型能力门控", () => {
  it("pro 不支持组图模式", () => {
    const r = validateGenerateParams(
      baseParams({ model: "doubao-seedream-5-0-pro", sequentialMode: "auto" })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("组图");
  });

  it("pro 不支持流式", () => {
    const r = validateGenerateParams(
      baseParams({ model: "doubao-seedream-5-0-pro", stream: true })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("流式");
  });

  it("pro 不支持联网搜索", () => {
    const r = validateGenerateParams(
      baseParams({ model: "doubao-seedream-5-0-pro", webSearch: true })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("联网");
  });

  it("lite 全开能力通过", () => {
    const r = validateGenerateParams(
      baseParams({ sequentialMode: "auto", stream: true, webSearch: true, maxImages: 3 })
    );
    expect(r.valid).toBe(true);
  });
});

describe("validateGenerateParams - 组图张数与参考图联动", () => {
  it("组图模式下 maxImages 越界被拒绝", () => {
    expect(
      validateGenerateParams(baseParams({ sequentialMode: "auto", maxImages: 0 })).valid
    ).toBe(false);
    expect(
      validateGenerateParams(
        baseParams({ sequentialMode: "auto", maxImages: MAX_IMAGES_LIMIT + 1 })
      ).valid
    ).toBe(false);
    expect(
      validateGenerateParams(
        baseParams({ sequentialMode: "auto", maxImages: MAX_IMAGES_LIMIT })
      ).valid
    ).toBe(true);
  });

  it("参考图数 + maxImages ≤ 15", () => {
    const tenRefs = Array.from({ length: 10 }, (_, i) => `/img/${i}.png`);
    // 10 + 5 = 15 恰好通过
    expect(
      validateGenerateParams(
        baseParams({ sequentialMode: "auto", refImages: tenRefs, maxImages: 5 })
      ).valid
    ).toBe(true);
    // 10 + 6 = 16 超限
    const r = validateGenerateParams(
      baseParams({ sequentialMode: "auto", refImages: tenRefs, maxImages: 6 })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("15");
  });

  it("非组图模式不做张数联动校验", () => {
    const tenRefs = Array.from({ length: 10 }, (_, i) => `/img/${i}.png`);
    // off 模式 maxImages 字段不影响校验
    expect(
      validateGenerateParams(baseParams({ sequentialMode: "off", refImages: tenRefs, maxImages: 99 }))
    ).toEqual({ valid: true, message: "" });
  });
});

describe("validateGenerateParams - 显式尺寸", () => {
  it("合法显式尺寸通过", () => {
    const r = validateGenerateParams(
      baseParams({ explicitSize: { width: 2048, height: 2048 } })
    );
    expect(r.valid).toBe(true);
  });

  it("非法显式尺寸冒泡尺寸校验错误", () => {
    const r = validateGenerateParams(
      baseParams({ model: "doubao-seedream-5-0-pro", explicitSize: { width: 100, height: 100 } })
    );
    expect(r.valid).toBe(false);
    expect(r.message).toContain("超出范围");
  });
});

describe("canAddRefImages", () => {
  it("未超上限允许添加", () => {
    expect(canAddRefImages("doubao-seedream-5-0-pro", 9, 1).valid).toBe(true);
    expect(canAddRefImages("doubao-seedream-5-0-pro", 0, 10).valid).toBe(true);
  });

  it("超上限拒绝并提示模型上限", () => {
    const r = canAddRefImages("doubao-seedream-5-0-pro", 9, 2);
    expect(r.valid).toBe(false);
    expect(r.message).toContain("10");
    expect(canAddRefImages("doubao-seedream-5-0-lite", 14, 1).valid).toBe(false);
  });
});
