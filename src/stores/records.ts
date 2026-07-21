/**
 * 生成记录 Store：列表、过滤、滚动分页、事件应用。
 */
import { defineStore } from "pinia";
import { computed, ref } from "vue";
import * as tauri from "@/services/tauri";
import { subscribeGenerationEvents } from "@/services/events";
import { formatDateKey } from "@/utils/format";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type {
  GenerationRecord,
  ModelId,
  RecordFilter,
  ResultImage,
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

  const currentFilter = computed<RecordFilter>(() => ({
    onlyFavorites: onlyFavorites.value,
    model: modelFilter.value,
    dateRange: dateRangeFilter.value,
  }));

  /** 记录所属会话 ID（兼容旧数据：无 sessionId 时用记录自身 id） */
  function sessionIdOf(r: GenerationRecord): string {
    return r.sessionId || r.id;
  }

  /** 会话列表：按 sessionId 分组，每组取最新一条记录作为会话代表 */
  const sessions = computed<GenerationRecord[]>(() => {
    const map = new Map<string, GenerationRecord>();
    for (const r of records.value) {
      const sid = sessionIdOf(r);
      const existing = map.get(sid);
      if (!existing || r.createdAt > existing.createdAt) {
        map.set(sid, r);
      }
    }
    return Array.from(map.values()).sort((a, b) => b.createdAt - a.createdAt);
  });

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

  function applyCompleted(p: GenerationCompletedPayload): void {
    activeRequests.delete(p.requestId);
    upsertLocal(p.record);
  }

  function applyFailed(p: GenerationFailedPayload): void {
    activeRequests.delete(p.requestId);
    const rec = findRecordSafe(p.recordId);
    if (rec) {
      rec.status = "failed";
      rec.error = p.error;
    }
  }

  function applyCancelled(p: GenerationCancelledPayload): void {
    activeRequests.delete(p.requestId);
    const rec = findRecordSafe(p.recordId);
    if (rec) {
      rec.status = "cancelled";
    }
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
  }

  /** 重命名整个会话 */
  async function renameSession(sessionId: string, title: string): Promise<void> {
    const targets = records.value.filter((r) => sessionIdOf(r) === sessionId);
    const oldTitles = targets.map((r) => r.title);
    targets.forEach((r) => (r.title = title)); // 乐观更新
    try {
      await tauri.renameSession(sessionId, title);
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
    sessions,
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
