<script setup lang="ts">
/**
 * 底部输入区容器：文本框、图片按钮、发送、参数胶囊条。
 */
import { computed, ref, watch } from "vue";
import { ElMessage } from "element-plus";
import { extractErrorMessage } from "@/utils/format";
import { useUiStore } from "@/stores/ui";
import { useRecordsStore } from "@/stores/records";
import { useSettingsStore } from "@/stores/settings";
import { validateGenerateParams } from "@/services/validation";
import { buildFinalPrompt } from "@/constants/prompts";
import * as tauri from "@/services/tauri";
import ParamCapsules from "./ParamCapsules.vue";
import RefImageUploader from "./RefImageUploader.vue";
import SendButton from "./SendButton.vue";
import type { GenerateParams, SequentialMode } from "@/types/models";

const emit = defineEmits<{ (e: "sent", requestId: string): void }>();

/** 暴露滚动方法供父组件调用 */
const composerRef = ref<HTMLElement | null>(null);
function scrollIntoView(): void {
  composerRef.value?.scrollIntoView({ behavior: "smooth", block: "end" });
  // 聚焦到文本框
  const textarea = composerRef.value?.querySelector("textarea");
  if (textarea) {
    setTimeout(() => textarea.focus(), 300);
  }
}
defineExpose({ scrollIntoView });

const ui = useUiStore();
const records = useRecordsStore();
const settings = useSettingsStore();

const prompt = computed({
  get: () => ui.draft.prompt,
  set: (v: string) => (ui.draft.prompt = v),
});

/** 已发起但 STARTED 事件尚未到达的请求（requestId 即 recordId） */
interface PendingRequest {
  rid: string;
  /** 发送时的目标会话（null = 新建会话） */
  sessionId: string | null;
}
const pendingRequests = ref<PendingRequest[]>([]);

/** 当前输入区的目标会话（发送将归入的会话；null = 新建会话） */
const targetSessionId = computed(() => ui.activeSessionId ?? ui.refSourceSessionId);

/** 目标会话正在生成中的记录 */
const generatingRecord = computed(() => {
  const sid = targetSessionId.value;
  if (!sid) return null;
  return (
    records.records.find(
      (r) => r.status === "generating" && records.sessionIdOf(r) === sid
    ) ?? null
  );
});

/** 目标会话是否有生成进行中（含发送中未落库的）——按会话独立判断，不阻塞其他会话 */
const generating = computed(
  () =>
    !!generatingRecord.value ||
    pendingRequests.value.some((p) => p.sessionId === targetSessionId.value)
);

const canSend = computed(
  () => prompt.value.trim().length > 0 && !generating.value
);

/** 提交生成（含故事书/连环画前缀归一） */
async function send(): Promise<void> {
  if (!canSend.value) return;

  if (!settings.hasApiKey) {
    ElMessage.warning("请先在设置页填写 API Key");
    ui.openSettings();
    return;
  }
  if (!settings.saveDir) {
    ElMessage.warning("请先在设置页选择图片保存目录");
    ui.openSettings();
    return;
  }

  const d = ui.draft;
  const mode: SequentialMode = d.sequentialMode;
  const params: GenerateParams = {
    ...d,
    prompt: buildFinalPrompt(mode, d.prompt),
    refImages: [...ui.draftRefImages],
    // storybook/comic 归一为 auto（前缀已拼入 prompt）
    sequentialMode: mode === "storybook" || mode === "comic" ? "auto" : mode,
    // pro 固定单图
    maxImages: ui.caps.supportsSequential && mode !== "off" ? d.maxImages : 1,
  };

  const check = validateGenerateParams({
    ...params,
    prompt: d.prompt, // 校验用原始提示词（非空判断一致）
  });
  if (!check.valid) {
    ElMessage.warning(check.message);
    return;
  }

  // 捕获发送时的目标会话（await 期间用户可能切换会话）
  const sidAtSend = targetSessionId.value;
  try {
    // 关联当前会话；新建会话模式（null）时后端会创建新会话；
    // 全部记录视图下添加了参考图时，归入其来源会话
    const rid =
      params.stream && ui.caps.supportsStream
        ? await tauri.generateStream(params, sidAtSend ?? undefined)
        : await tauri.generate(params, sidAtSend ?? undefined);
    // 登记 pending：记录到达前由它维持目标会话的"生成中"状态（30s 兜底自清）
    const entry: PendingRequest = { rid, sessionId: sidAtSend };
    pendingRequests.value.push(entry);
    setTimeout(() => {
      pendingRequests.value = pendingRequests.value.filter((p) => p !== entry);
    }, 30_000);
    emit("sent", rid);
    // 清空输入（保留参数）；仅当用户仍停留在原会话时清空，避免误清其他会话草稿
    if (targetSessionId.value === sidAtSend) {
      ui.draft.prompt = "";
      ui.draftRefImages = [];
    }
  } catch (e) {
    ElMessage.error(`发起生成失败：${extractErrorMessage(e)}`);
  }
}

/** 记录到达后清除对应 pending（requestId 即 recordId） */
watch(
  () => records.records,
  (list) => {
    if (!pendingRequests.value.length) return;
    pendingRequests.value = pendingRequests.value.filter(
      (p) => !list.some((r) => r.id === p.rid)
    );
  },
  { deep: true }
);

async function cancel(): Promise<void> {
  const rid =
    generatingRecord.value?.id ??
    pendingRequests.value.find((p) => p.sessionId === targetSessionId.value)?.rid;
  if (!rid) return;
  try {
    await tauri.cancelGenerate(rid);
  } catch (e) {
    ElMessage.error(`取消失败：${extractErrorMessage(e)}`);
  }
}

function onKeydown(e: Event): void {
  const ke = e as KeyboardEvent;
  if ((ke.ctrlKey || ke.metaKey) && ke.key === "Enter") {
    ke.preventDefault();
    void send();
  }
}
</script>

<template>
  <div ref="composerRef" class="shrink-0 bg-white border-t border-gray-200 px-4 pt-3 pb-2">
    <div class="max-w-4xl mx-auto">
      <!-- 参考图行（有参考图时显示） -->
      <div v-if="ui.draftRefImages.length" class="mb-2">
        <RefImageUploader />
      </div>

      <!-- 输入行 -->
      <div class="flex items-end gap-3">
        <!-- 无参考图时显示添加按钮 -->
        <RefImageUploader v-if="!ui.draftRefImages.length" />

        <!-- 文本框（最小高度 96px，与参考图缩略图同高，内容多时可扩展） -->
        <div class="flex-1">
          <el-input
            v-model="prompt"
            type="textarea"
            class="prompt-input"
            :autosize="{ minRows: 2, maxRows: 6 }"
            :placeholder="ui.draftRefImages.length ? '结合图片，输入创意描述' : '输入创意描述'"
            resize="none"
            @keydown="onKeydown"
          />
        </div>

        <!-- 发送/取消 -->
        <SendButton
          :generating="generating"
          :disabled="!canSend"
          @send="send"
          @cancel="cancel"
        />
      </div>

      <!-- 参数胶囊条 -->
      <div class="mt-2">
        <ParamCapsules />
      </div>
    </div>
  </div>
</template>

<style scoped>
.prompt-input :deep(textarea) {
  min-height: 52px;
}
</style>
