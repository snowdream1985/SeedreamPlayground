<script setup lang="ts">
/**
 * 单条生成记录卡片：时间 / 提示词 / 参数标签 / 参考图 / 结果图 / 操作行 / 耗时。
 * pro 生成中：spinner + 已等待秒数（每秒刷新）。
 */
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import {
  Edit,
  Refresh,
  MoreFilled,
  Download,
  Delete,
  Timer,
} from "@element-plus/icons-vue";
import { MODEL_CAPS, ASPECT_RATIO_LABELS } from "@/constants/models";
import { SEQUENTIAL_MODE_LABELS } from "@/constants/prompts";
import { formatTime, formatElapsed } from "@/utils/format";
import { useRecordsStore } from "@/stores/records";
import { useUiStore } from "@/stores/ui";
import * as tauri from "@/services/tauri";
import RefImageThumbs from "./RefImageThumbs.vue";
import ResultImageGrid from "./ResultImageGrid.vue";
import type { GenerationRecord, ResultImage } from "@/types/models";

const props = defineProps<{ record: GenerationRecord }>();
const emit = defineEmits<{
  (e: "preview", image: ResultImage): void;
  (e: "regenerate", record: GenerationRecord): void;
}>();

const records = useRecordsStore();
const ui = useUiStore();

const caps = computed(() => MODEL_CAPS[props.record.model]);
const generating = computed(() => props.record.status === "generating");

// ===== 已等待秒数（生成中每秒刷新） =====
const waitedMs = ref(0);
let timer: number | null = null;
watch(
  generating,
  (g) => {
    if (g) {
      waitedMs.value = Date.now() - props.record.createdAt;
      timer = window.setInterval(() => {
        waitedMs.value = Date.now() - props.record.createdAt;
      }, 1000);
    } else if (timer !== null) {
      window.clearInterval(timer);
      timer = null;
    }
  },
  { immediate: true }
);
onBeforeUnmount(() => {
  if (timer !== null) window.clearInterval(timer);
});

// ===== 参数标签 =====
const paramTags = computed(() => {
  const p = props.record.params;
  const tags: string[] = [];
  if (p.refImages.length > 0) tags.push("智能参考");
  if (p.explicitSize) tags.push(`${p.explicitSize.width}×${p.explicitSize.height}`);
  else tags.push(p.sizeTier);
  tags.push(ASPECT_RATIO_LABELS[p.aspectRatio] ?? p.aspectRatio);
  if (p.sequentialMode !== "off") {
    tags.push(`组图·${SEQUENTIAL_MODE_LABELS[p.sequentialMode]}`);
    if (p.maxImages > 1) tags.push(`${p.maxImages} 张`);
  }
  if (p.webSearch) tags.push("联网");
  if (p.stream) tags.push("流式");
  return tags;
});

const statusText = computed(() => {
  switch (props.record.status) {
    case "generating":
      return "生成中";
    case "done":
      return "已完成";
    case "partial_failed":
      return "部分失败";
    case "failed":
      return "生成失败";
    case "cancelled":
      return "已取消";
  }
});

const statusClass = computed(() => {
  switch (props.record.status) {
    case "done":
      return "text-emerald-600";
    case "partial_failed":
      return "text-amber-600";
    case "failed":
      return "text-red-500";
    case "cancelled":
      return "text-gray-400";
    default:
      return "text-brand-500";
  }
});

// ===== 操作 =====

async function onFavorite(img: ResultImage): Promise<void> {
  try {
    await records.toggleFavoriteImage(props.record.id, img.id);
  } catch (e) {
    ElMessage.error(`收藏失败：${String(e)}`);
  }
}

async function onDownload(img: ResultImage): Promise<void> {
  try {
    const path = await tauri.downloadImage(props.record.id, img.id);
    img.localPath = path;
    img.status = "ok";
    ElMessage.success("已重新保存到本地目录");
  } catch (e) {
    ElMessage.error(`下载失败：${String(e)}`);
  }
}

function onAddRef(img: ResultImage): void {
  if (!img.localPath) {
    ElMessage.warning("图片尚未落盘，无法作为参考图");
    return;
  }
  const max = ui.caps.maxRefImages;
  if (ui.draftRefImages.length >= max) {
    ElMessage.warning(`当前模型最多支持 ${max} 张参考图`);
    return;
  }
  if (!ui.draftRefImages.includes(img.localPath)) {
    ui.draftRefImages.push(img.localPath);
    ElMessage.success("已添加为参考图");
  }
}

function onReedit(): void {
  ui.fillFromRecord(props.record);
  ElMessage.success("已回填提示词与参数到输入区");
}

function onRegenerate(): void {
  emit("regenerate", props.record);
}

async function onDelete(): Promise<void> {
  try {
    await ElMessageBox.confirm(
      "删除后仅移除该条记录，不会删除已保存到本地的图片文件。",
      "删除记录",
      { confirmButtonText: "删除", cancelButtonText: "取消", type: "warning" }
    );
  } catch {
    return;
  }
  try {
    await records.remove(props.record.id);
    ElMessage.success("记录已删除");
  } catch (e) {
    ElMessage.error(`删除失败：${String(e)}`);
  }
}

async function onCancel(): Promise<void> {
  const rid = records.requestIdOf(props.record.id);
  if (rid) {
    try {
      await records.cancel(rid);
    } catch (e) {
      ElMessage.error(`取消失败：${String(e)}`);
    }
  }
}

function onMoreCommand(cmd: string): void {
  if (cmd === "delete") void onDelete();
  else if (cmd === "regenerate") onRegenerate();
}
</script>

<template>
  <article class="bg-white rounded-xl border border-gray-200 p-4 shadow-sm">
    <!-- 时间 + 状态 -->
    <div class="flex items-center gap-2 text-xs text-gray-400">
      <span>{{ formatTime(record.createdAt) }}</span>
      <span :class="statusClass">{{ statusText }}</span>
      <template v-if="generating">
        <el-icon class="is-loading text-brand-500"><Timer /></el-icon>
        <span class="text-brand-500">已等待 {{ Math.floor(waitedMs / 1000) }} s</span>
      </template>
      <span v-else-if="record.elapsedMs !== null" class="text-gray-400">
        耗时 {{ formatElapsed(record.elapsedMs) }}
      </span>
      <div class="flex-1"></div>
      <button
        v-if="generating"
        class="text-xs text-red-500 hover:underline"
        @click="onCancel"
      >
        取消生成
      </button>
    </div>

    <!-- 提示词 -->
    <p class="mt-2 text-sm text-gray-800 whitespace-pre-wrap break-words">{{ record.prompt }}</p>

    <!-- 参数标签行 -->
    <div class="mt-2 flex flex-wrap items-center gap-1.5">
      <RefImageThumbs v-if="record.refImages.length" :paths="record.refImages" :size="32" />
      <el-tag
        v-for="t in paramTags"
        :key="t"
        size="small"
        effect="plain"
        class="!text-gray-600"
      >
        {{ t }}
      </el-tag>
      <el-tag size="small" type="primary" effect="light">{{ caps.label }}</el-tag>
    </div>

    <!-- 错误信息 -->
    <div
      v-if="record.error"
      class="mt-2 text-xs text-red-600 bg-red-50 border border-red-100 rounded-md px-2.5 py-1.5"
    >
      {{ record.error.message }}
    </div>

    <!-- 结果图 -->
    <div class="mt-3">
      <ResultImageGrid
        :record="record"
        :generating="generating"
        @preview="emit('preview', $event)"
        @favorite="onFavorite"
        @download="onDownload"
        @add-ref="onAddRef"
      />
    </div>

    <!-- 操作行 -->
    <div class="mt-3 flex items-center gap-1 text-gray-500">
      <el-button text size="small" @click="onReedit">
        <el-icon class="mr-1"><Edit /></el-icon>重新编辑
      </el-button>
      <el-button text size="small" :disabled="generating" @click="onRegenerate">
        <el-icon class="mr-1"><Refresh /></el-icon>重新生成
      </el-button>
      <el-dropdown trigger="click" @command="onMoreCommand">
        <el-button text size="small">
          <el-icon><MoreFilled /></el-icon>
        </el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item command="regenerate">
              <el-icon><Refresh /></el-icon>重新生成
            </el-dropdown-item>
            <el-dropdown-item command="delete">
              <el-icon><Delete /></el-icon>删除记录
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>
  </article>
</template>
