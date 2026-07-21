/**
 * prompts.ts 单元测试：故事书/连环画前缀拼接。
 */
import { describe, it, expect } from "vitest";
import {
  buildFinalPrompt,
  STORYBOOK_PREFIX,
  COMIC_PREFIX,
} from "@/constants/prompts";

describe("buildFinalPrompt", () => {
  it("off / auto 模式返回原始提示词（仅 trim）", () => {
    expect(buildFinalPrompt("off", "一只猫")).toBe("一只猫");
    expect(buildFinalPrompt("auto", "一只猫")).toBe("一只猫");
    expect(buildFinalPrompt("off", "  一只猫  ")).toBe("一只猫");
  });

  it("storybook 模式拼接绘本前缀", () => {
    const r = buildFinalPrompt("storybook", "小狐狸找星星");
    expect(r).toBe(STORYBOOK_PREFIX + "小狐狸找星星");
    expect(r.startsWith(STORYBOOK_PREFIX)).toBe(true);
    expect(r.endsWith("小狐狸找星星")).toBe(true);
  });

  it("comic 模式拼接连环画前缀", () => {
    const r = buildFinalPrompt("comic", "竹林决战");
    expect(r).toBe(COMIC_PREFIX + "竹林决战");
  });

  it("前缀模式下用户输入首尾空白被裁剪后再拼接", () => {
    const r = buildFinalPrompt("storybook", "  小狐狸找星星\n");
    expect(r).toBe(STORYBOOK_PREFIX + "小狐狸找星星");
  });

  it("前缀非空且为中文引导语", () => {
    expect(STORYBOOK_PREFIX.length).toBeGreaterThan(0);
    expect(COMIC_PREFIX.length).toBeGreaterThan(0);
    expect(STORYBOOK_PREFIX).toContain("绘本");
    expect(COMIC_PREFIX).toContain("连环画");
  });
});
