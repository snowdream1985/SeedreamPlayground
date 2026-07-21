/**
 * format.ts 单元测试：时间与数字格式化。
 */
import { describe, it, expect } from "vitest";
import { formatTime, formatDateKey, formatElapsed, formatWaitSeconds, formatBytes } from "@/utils/format";

describe("formatTime / formatDateKey", () => {
  it("输出 MM-DD HH:mm 与 YYYY-MM-DD", () => {
    // 固定一个本地时间：2025-03-05 09:07
    const d = new Date(2025, 2, 5, 9, 7, 0);
    expect(formatTime(d.getTime())).toBe("03-05 09:07");
    expect(formatDateKey(d.getTime())).toBe("2025-03-05");
  });

  it("单位数补零", () => {
    const d = new Date(2025, 0, 1, 3, 4, 0); // 2025-01-01 03:04
    expect(formatTime(d.getTime())).toBe("01-01 03:04");
  });
});

describe("formatElapsed", () => {
  it("null 与负数显示占位符", () => {
    expect(formatElapsed(null)).toBe("-");
    expect(formatElapsed(-1)).toBe("-");
  });

  it("ms → xx.x s", () => {
    expect(formatElapsed(0)).toBe("0.0 s");
    expect(formatElapsed(1500)).toBe("1.5 s");
    expect(formatElapsed(12345)).toBe("12.3 s");
  });
});

describe("formatWaitSeconds", () => {
  it("向下取整秒", () => {
    expect(formatWaitSeconds(0)).toBe("0 s");
    expect(formatWaitSeconds(999)).toBe("0 s");
    expect(formatWaitSeconds(1000)).toBe("1 s");
    expect(formatWaitSeconds(61000)).toBe("61 s");
  });
});

describe("formatBytes", () => {
  it("B / KB / MB 分档", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1024)).toBe("1.0 KB");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(1024 * 1024)).toBe("1.0 MB");
    expect(formatBytes(3.5 * 1024 * 1024)).toBe("3.5 MB");
  });
});
