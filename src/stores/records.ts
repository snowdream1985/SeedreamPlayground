/**
 * 生成记录 Store：列表、过滤、滚动分页、事件应用。
 */
import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { ElMessage } from "element-plus";
import * as tauri from "@/services/tauri";
import { subscribeGenerationEvents } from "@/services/events";
import { formatDateKey } from "@/utils/format";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type {
  GenerationRecord,
  ModelId,
  RecordFilter,
  ResultImage,
  SessionSummary,
} from "@/types/models";
import type {
  GenerationCancelledPayload,
  GenerationCompletedPayload,
  GenerationFailedPayload,
  GenerationProgressPayload,
  GenerationStartedPayload,
  ImageFailedPayload,
  ImageReadyPayload,
} from "@/types/events";

const PAGE_SIZE = 20;

export const useRecordsStore = defineStore("records", () => {
  /** 全量已加载记录（新→旧），事件更新直接就地修改 */
  const records = ref<GenerationRecord[]>([]);
  const loading = ref(false);
  const hasMore = ref(true);

  // ===== 过滤器 =====
  const onlyFavorites = ref(false);
  const modelFilter = ref<ModelId | null>(null);
  const dateRangeFilter = ref<[string, string] | null>(null);

  let unlisten: UnlistenFn | null = null;
  /** 进行中的 request_id → record_id（事件路由） */
  const activeRequests = new Map<string, string>();

  /** 会话过滤（后端分页时也生效） */
  const sessionFilter = ref<string | null>(null);

  const currentFilter = computed<RecordFilter>(() => ({
    onlyFavorites: onlyFavorites.value,
    model: modelFilter.value,
    dateRange: dateRangeFilter.value,
    sessionId: sessionFilter.value,
  }));

  /** 记录所属会话 ID（兼容旧数据：无 sessionId 时用记录自身 id） */
  function sessionIdOf(r: GenerationRecord): string {
    return r.sessionId || r.id;
  }

  /** 会话聚合列表（后端全量，含记录数；本地事件后同步刷新） */
  const summaries = ref<SessionSummary[]>([]);

  async function loadSummaries(): Promise<void> {
    try {
      summaries.value = await tauri.listSessions();
    } catch {
      // 忽略，保持旧数据
    }
  }

  /** 按会话 ID 过滤记录（null = 全部） */
  function filterBySession(sessionId: string | null): GenerationRecord[] {
    return records.value.filter((r) => {
      if (sessionId && sessionIdOf(r) !== sessionId) return false;
      if (modelFilter.value && r.model !== modelFilter.value) return false;
      if (dateRangeFilter.value) {
        const key = formatDateKey(r.createdAt);
        if (key < dateRangeFilter.value[0] || key > dateRangeFilter.value[1]) return false;
      }
      if (onlyFavorites.value && !r.results.some((i) => i.favorite)) return false;
      return true;
    });
  }

  /** 过滤后的可见记录（generating 记录始终显示，因为它们还没图） */
  const visibleRecords = computed<GenerationRecord[]>(() => {
    return records.value.filter((r) => {
      if (modelFilter.value && r.model !== modelFilter.value) return false;
      if (dateRangeFilter.value) {
        const key = formatDateKey(r.createdAt);
        if (key < dateRangeFilter.value[0] || key > dateRangeFilter.value[1]) return false;
      }
      if (onlyFavorites.value && !r.results.some((i) => i.favorite)) return false;
      return true;
    });
  });

  /** 是否有正在生成的记录 */
  const hasGenerating = computed(() =>
    records.value.some((r) => r.status === "generating")
  );

  // ===== 数据加载 =====

  async function refresh(): Promise<void> {
    loading.value = true;
    try {
      const list = await tauri.listRecords(0, PAGE_SIZE, currentFilter.value);
      records.value = mergeWithLocal(list);
      hasMore.value = list.length >= PAGE_SIZE;
      void loadSummaries();
    } finally {
      loading.value = false;
    }
  }

  async function loadMore(): Promise<void> {
    if (loading.value || !hasMore.value) return;
    loading.value = true;
    try {
      const list = await tauri.listRecords(
        records.value.length,
        PAGE_SIZE,
        currentFilter.value
      );
      const existing = new Set(records.value.map((r) => r.id));
      records.value.push(...list.filter((r) => !existing.has(r.id)));
      hasMore.value = list.length >= PAGE_SIZE;
    } finally {
      loading.value = false;
    }
  }

  /** 后端分页拉取时，保留本地 generating 记录在最前（它们可能尚未在分页范围内） */
  function mergeWithLocal(list: GenerationRecord[]): GenerationRecord[] {
    const remoteIds = new Set(list.map((r) => r.id));
    const localOnly = records.value.filter(
      (r) => !remoteIds.has(r.id) && r.status === "generating"
    );
    return [...localOnly, ...list];
  }

  // ===== 事件订阅 =====

  async function initEvents(): Promise<void> {
    if (unlisten) return;
    unlisten = await subscribeGenerationEvents({
      onStarted: applyStarted,
      onProgress: applyProgress,
      onImageReady: applyImageReady,
      onImageFailed: applyImageFailed,
      onCompleted: applyCompleted,
      onFailed: applyFailed,
      onCancelled: applyCancelled,
    });
  }

  function disposeEvents(): void {
    unlisten?.();
    unlisten = null;
  }

  function upsertLocal(record: GenerationRecord): void {
    const idx = records.value.findIndex((r) => r.id === record.id);
    if (idx >= 0) {
      records.value[idx] = record;
    } else {
      records.value.unshift(record);
    }
    // 保持按 createdAt 倒序
    records.value.sort((a, b) => b.createdAt - a.createdAt);
  }

  function findByRequest(requestId: string): GenerationRecord | undefined {
    const recordId = activeRequests.get(requestId);
    if (recordId) {
      const byId = records.value.find((r) => r.id === recordId);
      if (byId) return byId;
    }
    return undefined;
  }

  function applyStarted(p: GenerationStartedPayload): void {
    activeRequests.set(p.requestId, p.record.id);
    upsertLocal(p.record);
    void loadSummaries();
  }

  function applyProgress(p: GenerationProgressPayload): void {
    const rec = findByRequest(p.requestId);
    if (!rec) return;
    const idx = rec.results.findIndex((i) => i.id === p.image.id);
    if (idx >= 0) rec.results[idx] = { ...p.image };
    else rec.results.push({ ...p.image });
  }

  function applyImageReady(p: ImageReadyPayload): void {
    const rec = findByRequest(p.requestId);
    if (!rec) return;
    const img = rec.results.find((i) => i.id === p.imageId);
    if (img) {
      img.localPath = p.localPath;
      img.status = "ok";
      if (p.width !== null) img.width = p.width;
      if (p.height !== null) img.height = p.height;
    }
  }

  function applyImageFailed(p: ImageFailedPayload): void {
    const rec = findByRequest(p.requestId);
    if (!rec) return;
    const img = rec.results.find((i) => i.id === p.imageId);
    if (img) {
      img.status = "failed";
      img.error = p.error;
    } else {
      const failed: ResultImage = {
        id: p.imageId,
        url: null,
        localPath: null,
        status: "failed",
        favorite: false,
        width: null,
        height: null,
        error: p.error,
      };
      rec.results.push(failed);
    }
  }

  /** 窗口不可见时发送系统通知（生成完成） */
  function notifyDone(rec: GenerationRecord): void {
    if (!document.hidden) return;
    if (!("Notification" in window) || Notification.permission !== "granted") return;
    const okCount = rec.results.filter((i) => i.status === "ok").length;
    new Notification("图片生成完成", {
      body: `${rec.title || rec.prompt.slice(0, 30)} · ${okCount} 张图片`,
    });
  }

  function applyCompleted(p: GenerationCompletedPayload): void {
    activeRequests.delete(p.requestId);
    upsertLocal(p.record);
    notifyDone(p.record);
    void loadSummaries();
  }

  function applyFailed(p: GenerationFailedPayload): void {
    activeRequests.delete(p.requestId);
    const rec = findRecordSafe(p.recordId);
    if (rec) {
      rec.status = "failed";
      rec.error = p.error;
      ElMessage.error(`生成失败：${p.error.message}`);
    }
    void loadSummaries();
  }

  function applyCancelled(p: GenerationCancelledPayload): void {
    activeRequests.delete(p.requestId);
    const rec = findRecordSafe(p.recordId);
    if (rec) {
      rec.status = "cancelled";
      cleanupIfEmpty(rec);
    }
    void loadSummaries();
  }

  /** 空会话清理：失败/取消且无任何成功图的记录自动移除 */
  function cleanupIfEmpty(rec: GenerationRecord): void {
    const hasOk = rec.results.some((i) => i.status === "ok");
    if (hasOk) return;
    records.value = records.value.filter((r) => r.id !== rec.id);
    void tauri.deleteRecord(rec.id).catch(() => {});
    void loadSummaries();
  }

  function findRecordSafe(recordId: string): GenerationRecord | undefined {
    return records.value.find((r) => r.id === recordId);
  }

  // ===== 操作 =====

  async function toggleFavoriteImage(recordId: string, imageId: string): Promise<void> {
    const rec = records.value.find((r) => r.id === recordId);
    const img = rec?.results.find((i) => i.id === imageId);
    if (!rec || !img) return;
    const next = !img.favorite;
    img.favorite = next; // 乐观更新
    try {
      await tauri.toggleFavorite(recordId, imageId, next);
    } catch (e) {
      img.favorite = !next; // 回滚
      throw e;
    }
  }

  async function remove(recordId: string): Promise<void> {
    await tauri.deleteRecord(recordId);
    records.value = records.value.filter((r) => r.id !== recordId);
    void loadSummaries();
  }

  async function rename(recordId: string, title: string): Promise<void> {
    const rec = records.value.find((r) => r.id === recordId);
    if (!rec) return;
    const oldTitle = rec.title;
    rec.title = title; // 乐观更新
    try {
      await tauri.renameRecord(recordId, title);
    } catch (e) {
      rec.title = oldTitle; // 回滚
      throw e;
    }
  }

  /** 删除整个会话（该会话下全部记录） */
  async function removeSession(sessionId: string): Promise<void> {
    await tauri.deleteSession(sessionId);
    records.value = records.value.filter((r) => sessionIdOf(r) !== sessionId);
    void loadSummaries();
  }

  /** 重命名整个会话 */
  async function renameSession(sessionId: string, title: string): Promise<void> {
    const targets = records.value.filter((r) => sessionIdOf(r) === sessionId);
    const oldTitles = targets.map((r) => r.title);
    targets.forEach((r) => (r.title = title)); // 乐观更新
    try {
      await tauri.renameSession(sessionId, title);
      void loadSummaries();
    } catch (e) {
      targets.forEach((r, i) => (r.title = oldTitles[i])); // 回滚
      throw e;
    }
  }

  /** 取消生成 */
  async function cancel(requestId: string): Promise<void> {
    await tauri.cancelGenerate(requestId);
  }

  /** 根据 recordId 找到对应进行中的 requestId */
  function requestIdOf(recordId: string): string | null {
    for (const [reqId, recId] of activeRequests.entries()) {
      if (recId === recordId) return reqId;
    }
    return null;
  }

  return {
    records,
    visibleRecords,
    summaries,
    sessionFilter,
    loading,
    hasMore,
    onlyFavorites,
    modelFilter,
    dateRangeFilter,
    hasGenerating,
    refresh,
    loadMore,
    initEvents,
    disposeEvents,
    filterBySession,
    sessionIdOf,
    toggleFavoriteImage,
    remove,
    rename,
    removeSession,
    renameSession,
    cancel,
    requestIdOf,
  };
});
