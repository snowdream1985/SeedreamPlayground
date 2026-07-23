<script setup lang="ts">
/**
 * 根布局：currentView 切换 Main / Settings；无 vue-router。
 * 主界面三段式：顶栏 / 对话列表 / 底部输入区 + 页脚 + 参数抽屉 + 灯箱。
 */
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ElMessage } from "element-plus";
import TopBar from "@/components/layout/TopBar.vue";
import StatusBar from "@/components/layout/StatusBar.vue";
import SessionSidebar from "@/components/layout/SessionSidebar.vue";
import RecordList from "@/components/chat/RecordList.vue";
import PromptComposer from "@/components/composer/PromptComposer.vue";
import ParamsDrawer from "@/components/params/ParamsDrawer.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import ImageLightbox from "@/components/lightbox/ImageLightbox.vue";
import { useUiStore } from "@/stores/ui";
import { useRecordsStore } from "@/stores/records";
import { useSettingsStore } from "@/stores/settings";
import { subscribeSettingsChanged } from "@/services/events";
import { extractErrorMessage } from "@/utils/format";
import { buildFinalPrompt, type ExampleItem } from "@/constants/prompts";
import * as tauri from "@/services/tauri";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type { GenerationRecord, ResultImage } from "@/types/models";

const ui = useUiStore();
const records = useRecordsStore();
const settings = useSettingsStore();

let unlistenSettings: UnlistenFn | null = null;

onMounted(async () => {
  await settings.load();
  await records.refresh();
  await records.initEvents();
  unlistenSettings = await subscribeSettingsChanged((s) => settings.applyChanged(s));
  // 未配置 API Key 时引导进入设置页
  if (!settings.hasApiKey) {
    ui.openSettings();
    ElMessage.info("首次使用请先配置 API Key 与保存目录");
  }
  // 请求系统通知权限（用于生成完成提醒）
  if ("Notification" in window && Notification.permission === "default") {
    void Notification.requestPermission();
  }
});

onBeforeUnmount(() => {
  records.disposeEvents();
  unlistenSettings?.();
});

// ===== 交互事件 =====

function onPreview(record: GenerationRecord, image: ResultImage): void {
  if (image.status !== "ok" || !image.localPath) return;
  ui.openLightbox(record.id, image.id);
}

function onPickExample(ex: ExampleItem): void {
  ui.switchModel(ex.model);
  const d = ui.draft;
  d.prompt = ex.prompt;
  d.sequentialMode = ex.sequentialMode;
  d.sizeTier = ex.sizeTier;
  d.aspectRatio = ex.aspectRatio;
  d.maxImages = ex.maxImages;
  d.stream = ui.caps.supportsStream ? settings.settings.defaultStream : false;
  d.explicitSize = null;
  ElMessage.success("示例已回填到输入区");
}

/** 当前选中的会话过滤（null = 全部，"new" = 新建会话模式） */
const selectedSessionId = ref<string | null>(null);
/** 是否为新建会话模式（右侧空白创作界面） */
const isNewSessionMode = ref(false);
const promptComposerRef = ref<{ scrollIntoView: () => void } | null>(null);

function onSessionSelect(recordId: string | null): void {
  selectedSessionId.value = recordId;
  isNewSessionMode.value = false;
  ui.switchSession(recordId);
  // 后端按会话过滤分页加载，保证会话内记录完整
  records.sessionFilter = recordId;
  void records.refresh();
}

function onNewSession(): void {
  selectedSessionId.value = null;
  isNewSessionMode.value = true;
  ui.newSession();
  records.sessionFilter = null;
  void records.refresh();
  // 滚动到底部输入区，方便用户直接开始创作
  promptComposerRef.value?.scrollIntoView();
}

/** 发送后自动切换到记录所属会话（新建会话 / 全部记录中归入参考图来源会话） */
function onSent(requestId: string): void {
  // STARTED 事件可能尚未到达，重试几次等待记录出现
  let attempts = 0;
  const trySwitch = (): void => {
    const rec = records.records.find((r) => r.id === requestId);
    if (rec) {
      const sid = records.sessionIdOf(rec);
      if (isNewSessionMode.value || selectedSessionId.value !== sid) {
        selectedSessionId.value = sid;
        isNewSessionMode.value = false;
        ui.activeSessionId = sid;
        // 后端按会话过滤分页加载，保证会话内记录完整
        records.sessionFilter = sid;
        void records.refresh();
      }
    } else if (++attempts < 10) {
      setTimeout(trySwitch, 100);
    }
  };
  trySwitch();
}

/** 当前选中会话被删空后自动切回"全部记录" */
watch(
  () => records.summaries,
  (list) => {
    const sid = selectedSessionId.value;
    if (sid && !list.some((s) => s.sessionId === sid)) {
      selectedSessionId.value = null;
      ui.activeSessionId = null;
      records.sessionFilter = null;
      void records.refresh();
    }
  }
);

async function onRegenerate(record: GenerationRecord): Promise<void> {
  if (!settings.hasApiKey || !settings.saveDir) {
    ElMessage.warning("请先在设置页完成 API Key 与保存目录配置");
    ui.openSettings();
    return;
  }
  const p = record.params;
  const params = {
    ...p,
    prompt: buildFinalPrompt(p.sequentialMode, record.prompt),
    sequentialMode:
      p.sequentialMode === "storybook" || p.sequentialMode === "comic"
        ? ("auto" as const)
        : p.sequentialMode,
  };
  try {
    if (params.stream) await tauri.generateStream(params);
    else await tauri.generate(params);
  } catch (e) {
    ElMessage.error(`发起生成失败：${extractErrorMessage(e)}`);
  }
}
</script>

<template>
  <div class="h-full flex flex-col bg-gray-50">
    <!-- 设置页 -->
    <template v-if="ui.currentView === 'settings'">
      <SettingsView />
    </template>

    <!-- 主界面 -->
    <template v-else>
      <TopBar />
      <div class="flex-1 flex overflow-hidden">
        <SessionSidebar
          :selected="selectedSessionId"
          @select="onSessionSelect"
          @new="onNewSession"
        />
        <div class="flex-1 flex flex-col overflow-hidden">
          <RecordList
            :session-id="selectedSessionId"
            :new-session="isNewSessionMode"
            @preview="onPreview"
            @regenerate="onRegenerate"
            @pick-example="onPickExample"
          />
          <PromptComposer ref="promptComposerRef" @sent="onSent" />
          <StatusBar />
        </div>
      </div>
      <ParamsDrawer />
    </template>

    <!-- 灯箱（全局） -->
    <ImageLightbox />
  </div>
</template>
