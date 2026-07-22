/**
 * UI Store：当前视图、参数抽屉、输入区草稿、参考图草稿、灯箱状态。
 */
import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { MODEL_CAPS } from "@/constants/models";
import { LS_LAST_MODEL, LS_DRAFTS, LS_DARK_MODE } from "@/constants/storage";
import type {
  GenerateParams,
  GenerationRecord,
  ModelId,
} from "@/types/models";

export interface LightboxState {
  recordId: string;
  imageId: string;
}

function defaultDraft(model: ModelId): GenerateParams {
  const caps = MODEL_CAPS[model];
  return {
    model,
    prompt: "",
    refImages: [],
    sequentialMode: "off",
    sizeTier: caps.defaultTier,
    explicitSize: null,
    aspectRatio: "auto",
    maxImages: 2,
    stream: caps.supportsStream,
    webSearch: false,
    outputFormat: "jpeg",
  };
}

export const useUiStore = defineStore("ui", () => {
  const currentView = ref<"main" | "settings">("main");
  const drawerOpen = ref(false);

  const initialModel = (localStorage.getItem(LS_LAST_MODEL) as ModelId | null) ?? "doubao-seedream-5-0-lite";
  const currentModel = ref<ModelId>(
    initialModel in MODEL_CAPS ? initialModel : "doubao-seedream-5-0-lite"
  );

  /** 输入区草稿 */
  const draft = ref<GenerateParams>(defaultDraft(currentModel.value));
  /** 参考图草稿（本地绝对路径） */
  const draftRefImages = ref<string[]>([]);
  /** 参考图来源会话：全部记录视图添加参考图时记录，发送时归入该会话而非新建会话 */
  const refSourceSessionId = ref<string | null>(null);

  /** 每个会话的独立草稿缓存：sessionId → { draft, draftRefImages } */
  const sessionDrafts = ref<Map<string, { draft: GenerateParams; draftRefImages: string[] }>>(new Map());
  /** 当前激活的会话 ID（null = 新建/全部） */
  const activeSessionId = ref<string | null>(null);

  /** 灯箱 */
  const lightbox = ref<LightboxState | null>(null);

  /** 深色模式 */
  const darkMode = ref(localStorage.getItem(LS_DARK_MODE) === "1");

  function applyDarkClass(): void {
    document.documentElement.classList.toggle("dark", darkMode.value);
  }
  function toggleDark(): void {
    darkMode.value = !darkMode.value;
    localStorage.setItem(LS_DARK_MODE, darkMode.value ? "1" : "0");
    applyDarkClass();
  }
  applyDarkClass();

  const caps = computed(() => MODEL_CAPS[currentModel.value]);

  function switchModel(model: ModelId): void {
    if (model === currentModel.value) return;
    currentModel.value = model;
    localStorage.setItem(LS_LAST_MODEL, model);
    const old = draft.value;
    const c = MODEL_CAPS[model];
    draft.value = {
      ...old,
      model,
      // 能力裁剪：切到不支持的功能时回退
      sequentialMode: c.supportsSequential ? old.sequentialMode : "off",
      stream: c.supportsStream ? old.stream : false,
      webSearch: c.supportsWebSearch ? old.webSearch : false,
      sizeTier: c.sizeTiers.includes(old.sizeTier) ? old.sizeTier : c.defaultTier,
      explicitSize: null,
    };
    // 参考图数量裁剪
    if (draftRefImages.value.length > c.maxRefImages) {
      draftRefImages.value = draftRefImages.value.slice(0, c.maxRefImages);
    }
  }

  function openDrawer(): void {
    drawerOpen.value = true;
  }
  function closeDrawer(): void {
    drawerOpen.value = false;
  }

  function openSettings(): void {
    currentView.value = "settings";
  }
  function openMain(): void {
    currentView.value = "main";
  }

  function openLightbox(recordId: string, imageId: string): void {
    lightbox.value = { recordId, imageId };
  }
  function closeLightbox(): void {
    lightbox.value = null;
  }

  /** 重新编辑：回填记录参数到输入区 */
  function fillFromRecord(record: GenerationRecord): void {
    currentModel.value = record.model;
    localStorage.setItem(LS_LAST_MODEL, record.model);
    draft.value = {
      ...record.params,
      prompt: record.prompt,
      refImages: [],
      stream: MODEL_CAPS[record.model].supportsStream ? record.params.stream : false,
    };
    draftRefImages.value = [...record.refImages];
  }

  function resetDraft(): void {
    draft.value = defaultDraft(currentModel.value);
    draftRefImages.value = [];
  }

  /** 保存当前草稿到会话缓存 */
  function saveSessionDraft(sessionId: string | null): void {
    if (sessionId) {
      sessionDrafts.value.set(sessionId, {
        draft: JSON.parse(JSON.stringify(draft.value)),
        draftRefImages: [...draftRefImages.value],
      });
    }
  }

  /** 切换到指定会话，恢复其草稿参数 */
  function switchSession(sessionId: string | null): void {
    // 保存当前会话草稿
    saveSessionDraft(activeSessionId.value);

    activeSessionId.value = sessionId;

    if (sessionId && sessionDrafts.value.has(sessionId)) {
      // 恢复该会话的草稿
      const saved = sessionDrafts.value.get(sessionId)!;
      draft.value = JSON.parse(JSON.stringify(saved.draft));
      draftRefImages.value = [...saved.draftRefImages];
      currentModel.value = saved.draft.model;
      localStorage.setItem(LS_LAST_MODEL, saved.draft.model);
    } else {
      // 新会话，重置为默认草稿
      draft.value = defaultDraft(currentModel.value);
      draftRefImages.value = [];
    }
  }

  /** 新建会话：清空草稿并聚焦 */
  function newSession(): void {
    saveSessionDraft(activeSessionId.value);
    activeSessionId.value = null;
    draft.value = defaultDraft(currentModel.value);
    draftRefImages.value = [];
  }

  // ===== 草稿持久化（localStorage，防抖写入） =====

  let persistTimer: number | null = null;
  function persistDrafts(): void {
    if (persistTimer !== null) window.clearTimeout(persistTimer);
    persistTimer = window.setTimeout(() => {
      try {
        const data = {
          current: { draft: draft.value, draftRefImages: draftRefImages.value },
          sessions: Object.fromEntries(sessionDrafts.value),
        };
        localStorage.setItem(LS_DRAFTS, JSON.stringify(data));
      } catch {
        // 存储超限等异常忽略
      }
    }, 300);
  }

  function loadDrafts(): void {
    try {
      const raw = localStorage.getItem(LS_DRAFTS);
      if (!raw) return;
      const data = JSON.parse(raw) as {
        current?: { draft?: Partial<GenerateParams>; draftRefImages?: string[] };
        sessions?: Record<string, { draft: GenerateParams; draftRefImages: string[] }>;
      };
      if (data.current?.draft) {
        const d = data.current.draft;
        if (d.model && d.model in MODEL_CAPS) {
          currentModel.value = d.model;
          draft.value = { ...defaultDraft(d.model), ...d, model: d.model };
          draftRefImages.value = data.current.draftRefImages ?? [];
        }
      }
      if (data.sessions) {
        for (const [sid, saved] of Object.entries(data.sessions)) {
          if (saved?.draft?.model && saved.draft.model in MODEL_CAPS) {
            sessionDrafts.value.set(sid, {
              draft: { ...defaultDraft(saved.draft.model), ...saved.draft },
              draftRefImages: saved.draftRefImages ?? [],
            });
          }
        }
      }
    } catch {
      // 数据损坏时忽略，使用默认值
    }
  }

  loadDrafts();
  watch([draft, draftRefImages, sessionDrafts], persistDrafts, { deep: true });
  // 参考图清空（手动移除/发送后）时，来源会话关联一并失效
  watch(draftRefImages, (imgs) => {
    if (imgs.length === 0) refSourceSessionId.value = null;
  });

  return {
    currentView,
    drawerOpen,
    currentModel,
    caps,
    draft,
    draftRefImages,
    refSourceSessionId,
    lightbox,
    switchModel,
    openDrawer,
    closeDrawer,
    openSettings,
    openMain,
    openLightbox,
    closeLightbox,
    fillFromRecord,
    resetDraft,
    activeSessionId,
    switchSession,
    newSession,
    saveSessionDraft,
    darkMode,
    toggleDark,
  };
});
