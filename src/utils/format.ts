/**
 * 时间与数字格式化工具。
 * UI 约定：时间 MM-DD HH:mm；耗时「xx.x s」。
 */

/** 将 epoch ms 格式化为 MM-DD HH:mm */
export function formatTime(epochMs: number): string {
  const d = new Date(epochMs);
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mi = String(d.getMinutes()).padStart(2, "0");
  return `${mm}-${dd} ${hh}:${mi}`;
}

/** 将 epoch ms 格式化为 YYYY-MM-DD（用于日期过滤比较） */
export function formatDateKey(epochMs: number): string {
  const d = new Date(epochMs);
  const yyyy = d.getFullYear();
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

/** 耗时：ms → 「xx.x s」 */
export function formatElapsed(ms: number | null): string {
  if (ms === null || ms < 0) return "-";
  return `${(ms / 1000).toFixed(1)} s`;
}

/** 已等待秒数（整数秒） */
export function formatWaitSeconds(ms: number): string {
  return `${Math.floor(ms / 1000)} s`;
}

/** 文件大小格式化 */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** 从 Tauri 错误对象中提取用户可读的错误信息（{ code, message } → message） */
export function extractErrorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  if (typeof e === "object" && e !== null && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}
