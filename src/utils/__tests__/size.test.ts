/**
 * size.ts 单元测试：档位+比例映射、显式尺寸校验、尺寸字符串解析。
 */
import { describe, it, expect } from "vitest";
import {
  mapTierRatioToSize,
  validateExplicitSize,
  parseSizeString,
} from "@/utils/size";
import { SIZE_PRESETS, MODEL_CAPS } from "@/constants/models";

describe("mapTierRatioToSize", () => {
  it("auto 比例返回 null（交由模型自行决定）", () => {
    expect(mapTierRatioToSize("2K", "auto")).toBeNull();
    expect(mapTierRatioToSize("1K", "auto")).toBeNull();
    expect(mapTierRatioToSize("4K", "auto")).toBeNull();
  });

  it("各档位 1:1 映射正确", () => {
    expect(mapTierRatioToSize("1K", "1:1")).toEqual({ width: 1024, height: 1024 });
    expect(mapTierRatioToSize("2K", "1:1")).toEqual({ width: 2048, height: 2048 });
    expect(mapTierRatioToSize("3K", "1:1")).toEqual({ width: 3072, height: 3072 });
    expect(mapTierRatioToSize("4K", "1:1")).toEqual({ width: 4096, height: 4096 });
  });

  it("横竖比例互为镜像（16:9 与 9:16）", () => {
    const landscape = mapTierRatioToSize("2K", "16:9");
    const portrait = mapTierRatioToSize("2K", "9:16");
    expect(landscape).not.toBeNull();
    expect(portrait).not.toBeNull();
    expect(landscape!.width).toBe(portrait!.height);
    expect(landscape!.height).toBe(portrait!.width);
  });

  it("所有预设尺寸均满足宽高比约束；pro 档位（1K/2K）满足 pro 像素范围", () => {
    const [minP, maxP] = MODEL_CAPS["doubao-seedream-5-0-pro"].pixelRange;
    for (const tier of Object.keys(SIZE_PRESETS) as Array<keyof typeof SIZE_PRESETS>) {
      for (const [ratio, wh] of Object.entries(SIZE_PRESETS[tier])) {
        const [w, h] = wh as [number, number];
        expect(w / h, `${tier} ${ratio} 宽高比`).toBeGreaterThanOrEqual(1 / 16);
        expect(w / h, `${tier} ${ratio} 宽高比`).toBeLessThanOrEqual(16);
        // 像素范围按模型档位归属校验：pro 仅 1K/2K；3K/4K 为 lite 专属
        if (tier === "1K" || tier === "2K") {
          const pixels = w * h;
          expect(pixels, `${tier} ${ratio} 像素 ${pixels}`).toBeGreaterThanOrEqual(minP);
          expect(pixels, `${tier} ${ratio} 像素 ${pixels}`).toBeLessThanOrEqual(maxP);
        }
      }
    }
  });

  it("2K/3K/4K 预设同时满足 lite 像素范围", () => {
    const [minP, maxP] = MODEL_CAPS["doubao-seedream-5-0-lite"].pixelRange;
    for (const tier of ["2K", "3K", "4K"] as const) {
      for (const [ratio, wh] of Object.entries(SIZE_PRESETS[tier])) {
        const [w, h] = wh as [number, number];
        const pixels = w * h;
        expect(pixels, `${tier} ${ratio}`).toBeGreaterThanOrEqual(minP);
        expect(pixels, `${tier} ${ratio}`).toBeLessThanOrEqual(maxP);
      }
    }
  });
});

describe("validateExplicitSize", () => {
  const PRO = "doubao-seedream-5-0-pro" as const;
  const LITE = "doubao-seedream-5-0-lite" as const;

  it("合法尺寸通过（pro 2K 方形）", () => {
    const r = validateExplicitSize(PRO, 2048, 2048);
    expect(r.valid).toBe(true);
    expect(r.message).toBe("");
  });

  it("非有限数/非正数被拒绝", () => {
    expect(validateExplicitSize(PRO, NaN, 1024).valid).toBe(false);
    expect(validateExplicitSize(PRO, 1024, Infinity).valid).toBe(false);
    expect(validateExplicitSize(PRO, 0, 1024).valid).toBe(false);
    expect(validateExplicitSize(PRO, -100, 1024).valid).toBe(false);
  });

  it("总像素低于下限被拒绝（pro < 921600）", () => {
    // 960*960 = 921600 恰好是下限；959*960 低于下限
    expect(validateExplicitSize(PRO, 960, 960).valid).toBe(true);
    const r = validateExplicitSize(PRO, 959, 960);
    expect(r.valid).toBe(false);
    expect(r.message).toContain("超出范围");
  });

  it("总像素高于上限被拒绝（pro > 4624220）", () => {
    // 2150*2150 = 4622500 在上限内；2200*2200 = 4840000 超出
    expect(validateExplicitSize(PRO, 2150, 2150).valid).toBe(true);
    expect(validateExplicitSize(PRO, 2200, 2200).valid).toBe(false);
  });

  it("lite 范围边界（3686400 - 16777216）", () => {
    expect(validateExplicitSize(LITE, 1920, 1920).valid).toBe(true); // 3686400 恰好下限
    expect(validateExplicitSize(LITE, 1900, 1900).valid).toBe(false); // 3610000 低于下限
    expect(validateExplicitSize(LITE, 4096, 4096).valid).toBe(true); // 16777216 恰好上限
    expect(validateExplicitSize(LITE, 4100, 4100).valid).toBe(false); // 超出上限
  });

  it("宽高比超出 [1/16, 16] 被拒绝", () => {
    // pro 范围内找一个极端比例：100*1048576 像素太高不行，用像素区间内构造
    // 921600 像素，比例 17:1 → w = sqrt(921600*17) ≈ 3958, h ≈ 232
    const r = validateExplicitSize(PRO, 4000, 232);
    expect(r.valid).toBe(false);
    expect(r.message).toContain("宽高比");
  });

  it("宽高比恰好 16:1 边界通过", () => {
    // 比例 16:1，像素 = 16*h*h，取 h=240 → w=3840，像素 921600 恰好下限
    const r = validateExplicitSize(PRO, 3840, 240);
    expect(r.valid).toBe(true);
  });

  it("宽高比恰好 1:16 边界通过", () => {
    const r = validateExplicitSize(PRO, 240, 3840);
    expect(r.valid).toBe(true);
  });
});

describe("parseSizeString", () => {
  it("解析半角 x", () => {
    expect(parseSizeString("2048x2048")).toEqual({ width: 2048, height: 2048 });
  });

  it("解析全角乘号", () => {
    expect(parseSizeString("2048×2048")).toEqual({ width: 2048, height: 2048 });
  });

  it("容忍空白", () => {
    expect(parseSizeString("2048 x 1024")).toEqual({ width: 2048, height: 1024 });
  });

  it("非法输入返回 null", () => {
    expect(parseSizeString(null)).toBeNull();
    expect(parseSizeString(undefined)).toBeNull();
    expect(parseSizeString("")).toBeNull();
    expect(parseSizeString("2048*2048")).toBeNull();
    expect(parseSizeString("abc")).toBeNull();
    expect(parseSizeString("2048x")).toBeNull();
  });
});
